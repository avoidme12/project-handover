//! Клиент DeepSeek API (OpenAI-совместимый `/chat/completions`).
//!
//! Особенности:
//! * API-ключ хранится только в памяти клиента, не сериализуется и
//!   маскируется в `Debug`;
//! * тайм-аут запроса и соединительный тайм-аут настраиваются;
//! * временные ошибки (сеть, тайм-аут, HTTP 408/429/5xx) повторяются с
//!   экспоненциальной задержкой, количество попыток ограничено;
//! * ошибки клиента (400/401/403/404) и некорректный JSON не повторяются;
//! * ответ модели разбирается в строгий JSON-контракт
//!   [`handover_core::models::AiResponsePayload`].

use crate::prompt::{build_chat_messages, parse_ai_payload, ChatMessage};
use async_trait::async_trait;
use handover_core::ai::{AiError, AiProvider};
use handover_core::models::{AiAnalysisInput, AiProviderResponse};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::Duration;

/// Базовый URL DeepSeek API по умолчанию.
pub const DEFAULT_BASE_URL: &str = "https://api.deepseek.com";
/// Модель DeepSeek по умолчанию.
pub const DEFAULT_MODEL: &str = "deepseek-chat";
/// Тайм-аут запроса по умолчанию (секунды).
pub const DEFAULT_TIMEOUT_SECS: u64 = 60;
/// Количество повторных попыток по умолчанию.
pub const DEFAULT_MAX_RETRIES: u32 = 2;
/// Базовая задержка перед повтором (миллисекунды).
pub const DEFAULT_RETRY_BASE_MS: u64 = 500;

const MAX_ERROR_BODY_CHARS: usize = 300;
const MAX_ERROR_BODY_BYTES: usize = 8 * 1024;
const MAX_RESPONSE_BODY_BYTES: usize = 512 * 1024;
const MAX_MODEL_NAME_CHARS: usize = 100;
const MAX_RETRIES_LIMIT: u32 = 5;
const MAX_TIMEOUT_SECS: u64 = 600;
const MAX_RETRY_AFTER_SECS: u64 = 30;

/// Конфигурация DeepSeek. API-ключ не выводится в `Debug` и не имеет
/// публичного геттера.
#[derive(Clone)]
pub struct DeepSeekConfig {
    api_key: String,
    /// Базовый URL (например, `https://api.deepseek.com`).
    pub base_url: String,
    /// Модель (например, `deepseek-chat`).
    pub model: String,
    /// Тайм-аут одного HTTP-запроса.
    pub timeout: Duration,
    /// Количество повторных попыток при временных ошибках.
    pub max_retries: u32,
    /// Базовая задержка перед повтором (удваивается с каждой попыткой).
    pub retry_base_delay: Duration,
    /// Температура генерации.
    pub temperature: f32,
    /// Максимальное количество токенов ответа.
    pub max_tokens: u32,
}

impl fmt::Debug for DeepSeekConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeepSeekConfig")
            .field("api_key", &"<redacted>")
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("timeout", &self.timeout)
            .field("max_retries", &self.max_retries)
            .field("retry_base_delay", &self.retry_base_delay)
            .field("temperature", &self.temperature)
            .field("max_tokens", &self.max_tokens)
            .finish()
    }
}

impl DeepSeekConfig {
    /// Создать конфигурацию с параметрами по умолчанию.
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into().trim().to_string(),
            base_url: DEFAULT_BASE_URL.to_string(),
            model: DEFAULT_MODEL.to_string(),
            timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECS),
            max_retries: DEFAULT_MAX_RETRIES,
            retry_base_delay: Duration::from_millis(DEFAULT_RETRY_BASE_MS),
            temperature: 0.0,
            max_tokens: 4096,
        }
    }

    /// Прочитать конфигурацию только из переменных окружения:
    /// `DEEPSEEK_API_KEY` (обязательно), `DEEPSEEK_BASE_URL`, `DEEPSEEK_MODEL`,
    /// `DEEPSEEK_TIMEOUT_SECS`, `DEEPSEEK_MAX_RETRIES`.
    pub fn from_env() -> Result<Self, AiError> {
        Self::from_sources(crate::env_api_key(), None)
    }

    /// Прочитать конфигурацию с использованием локального хранилища ключа:
    /// ключ берётся из `DEEPSEEK_API_KEY`, а если переменной нет — из
    /// `credentials.json` (сохранённого через настройки Desktop).
    /// Переменная окружения имеет приоритет. Остальные параметры читаются
    /// из переменных окружения.
    pub fn from_env_or_store() -> Result<Self, AiError> {
        let env_key = crate::env_api_key();
        let stored_key = if env_key.is_none() {
            match handover_platform::load_stored_api_key() {
                Ok(key) => key,
                Err(error) => {
                    tracing::warn!(
                        error = %error,
                        "не удалось прочитать сохранённый локальный API-ключ DeepSeek"
                    );
                    None
                }
            }
        } else {
            None
        };
        Self::from_sources(env_key, stored_key)
    }

    /// Собрать конфигурацию из ключа окружения или сохранённого ключа
    /// с применением остальных переменных окружения.
    fn from_sources(env_key: Option<String>, stored_key: Option<String>) -> Result<Self, AiError> {
        let key = env_key
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .or_else(|| {
                stored_key
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty())
            })
            .ok_or(AiError::NotConfigured)?;
        let mut config = Self::new(key);

        if let Ok(value) = std::env::var("DEEPSEEK_BASE_URL") {
            let value = value.trim();
            if !value.is_empty() {
                config.base_url = value.trim_end_matches('/').to_string();
            }
        }
        if let Ok(value) = std::env::var("DEEPSEEK_MODEL") {
            let value = value.trim();
            if !value.is_empty() {
                config.model = value.to_string();
            }
        }
        if let Ok(value) = std::env::var("DEEPSEEK_TIMEOUT_SECS") {
            let value = value.trim();
            if !value.is_empty() {
                let seconds: u64 = value.parse().map_err(|_| {
                    AiError::Config(
                        "DEEPSEEK_TIMEOUT_SECS должен быть целым числом секунд".to_string(),
                    )
                })?;
                if seconds == 0 || seconds > MAX_TIMEOUT_SECS {
                    return Err(AiError::Config(format!(
                        "DEEPSEEK_TIMEOUT_SECS должен быть в диапазоне 1..={MAX_TIMEOUT_SECS}"
                    )));
                }
                config.timeout = Duration::from_secs(seconds);
            }
        }
        if let Ok(value) = std::env::var("DEEPSEEK_MAX_RETRIES") {
            let value = value.trim();
            if !value.is_empty() {
                let retries: u32 = value.parse().map_err(|_| {
                    AiError::Config("DEEPSEEK_MAX_RETRIES должен быть целым числом".to_string())
                })?;
                if retries > MAX_RETRIES_LIMIT {
                    return Err(AiError::Config(format!(
                        "DEEPSEEK_MAX_RETRIES должен быть в диапазоне 0..={MAX_RETRIES_LIMIT}"
                    )));
                }
                config.max_retries = retries;
            }
        }
        Ok(config)
    }

    /// Задать базовый URL.
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// Задать модель.
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = model.into();
        self
    }

    /// Задать тайм-аут запроса.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Задать количество повторных попыток.
    pub fn with_max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// Задать базовую задержку перед повтором.
    pub fn with_retry_base_delay(mut self, delay: Duration) -> Self {
        self.retry_base_delay = delay;
        self
    }

    #[cfg(test)]
    fn api_key_for_test(&self) -> &str {
        &self.api_key
    }
}

/// Клиент DeepSeek, реализующий [`AiProvider`].
#[derive(Clone)]
pub struct DeepSeekClient {
    config: DeepSeekConfig,
    http: reqwest::Client,
}

impl fmt::Debug for DeepSeekClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeepSeekClient")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl DeepSeekClient {
    /// Создать клиент и проверить конфигурацию. Сетевые запросы не выполняются.
    pub fn new(config: DeepSeekConfig) -> Result<Self, AiError> {
        let key = config.api_key.trim();
        if key.is_empty() {
            return Err(AiError::NotConfigured);
        }
        if key
            .chars()
            .any(|ch| ch.is_whitespace() || !ch.is_ascii_graphic())
        {
            return Err(AiError::Config(
                "DEEPSEEK_API_KEY содержит недопустимые символы".to_string(),
            ));
        }
        if config.timeout.is_zero() {
            return Err(AiError::Config(
                "тайм-аут запроса должен быть больше нуля".to_string(),
            ));
        }
        let validated_base_url = validate_base_url(&config.base_url)?;
        let mut config = config;
        config.base_url = validated_base_url;

        let connect_timeout = Duration::from_secs(10).min(config.timeout);
        let http = reqwest::Client::builder()
            .timeout(config.timeout)
            .connect_timeout(connect_timeout)
            // Запрос содержит Authorization: Bearer с API-ключом, поэтому
            // редиректы не выполняются: ключ не уйдёт на другой адрес.
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("handover-ai/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| AiError::Config(format!("не удалось создать HTTP-клиент: {error}")))?;
        Ok(Self { config, http })
    }

    /// Создать клиент по переменным окружения (без локального хранилища ключа).
    pub fn from_env() -> Result<Self, AiError> {
        Self::new(DeepSeekConfig::from_env()?)
    }

    /// Создать клиент: ключ из окружения или локального хранилища.
    pub fn from_env_or_store() -> Result<Self, AiError> {
        Self::new(DeepSeekConfig::from_env_or_store()?)
    }

    /// Конфигурация клиента (без доступа к API-ключу).
    pub fn config(&self) -> &DeepSeekConfig {
        &self.config
    }

    fn endpoint(&self) -> String {
        format!(
            "{}/chat/completions",
            self.config.base_url.trim_end_matches('/')
        )
    }

    async fn attempt(&self, body: &ChatRequest<'_>) -> Result<AiProviderResponse, AttemptError> {
        let mut response = self
            .http
            .post(self.endpoint())
            .bearer_auth(&self.config.api_key)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .json(body)
            .send()
            .await
            .map_err(|error| AttemptError::Retryable {
                error: map_transport_error(&error),
                retry_after: None,
            })?;

        let status = response.status();
        if !status.is_success() {
            let retryable_status = is_retryable_status(status);
            let retry_after = retry_after_delay(response.headers());
            // Тело ошибки читается с жёстким лимитом (8 КиБ), чтобы
            // некорректный или вредоносный сервер не мог исчерпать память.
            // Ошибка чтения тела ошибки не должна маскировать исходный
            // HTTP-статус: в этом случае используем пустое тело.
            let (raw, _) = read_body_limited(&mut response, MAX_ERROR_BODY_BYTES)
                .await
                .unwrap_or_default();
            let raw = String::from_utf8_lossy(&raw);
            let normalized = raw.split_whitespace().collect::<Vec<_>>().join(" ");
            let message = truncate_chars(&normalized, MAX_ERROR_BODY_CHARS);
            let message = if message.is_empty() {
                status
                    .canonical_reason()
                    .unwrap_or("ошибка API")
                    .to_string()
            } else {
                message
            };
            let error = AiError::Http {
                status: status.as_u16(),
                message,
            };
            return Err(if retryable_status {
                AttemptError::Retryable { error, retry_after }
            } else {
                AttemptError::Fatal(error)
            });
        }

        if let Some(length) = response.content_length() {
            if length > MAX_RESPONSE_BODY_BYTES as u64 {
                return Err(AttemptError::Fatal(AiError::InvalidResponse(format!(
                    "ответ API слишком большой: превышен лимит {} КиБ",
                    MAX_RESPONSE_BODY_BYTES / 1024
                ))));
            }
        }
        // Тело успешного ответа читается по частям и прерывается сразу при
        // превышении лимита (512 КиБ), не дожидаясь конца потока.
        let (raw, truncated) = read_body_limited(&mut response, MAX_RESPONSE_BODY_BYTES)
            .await
            .map_err(|error| AttemptError::Retryable {
                error: map_transport_error(&error),
                retry_after: None,
            })?;
        if truncated {
            return Err(AttemptError::Fatal(AiError::InvalidResponse(format!(
                "ответ API слишком большой: превышен лимит {} КиБ",
                MAX_RESPONSE_BODY_BYTES / 1024
            ))));
        }

        let completion: ChatCompletion = serde_json::from_slice(&raw).map_err(|error| {
            AttemptError::Fatal(AiError::InvalidResponse(format!(
                "не удалось разобрать ответ API: {error}"
            )))
        })?;
        let model = sanitize_model_name(completion.model, &self.config.model);
        let choice = completion.choices.into_iter().next().ok_or_else(|| {
            AttemptError::Fatal(AiError::InvalidResponse(
                "ответ API не содержит choices".to_string(),
            ))
        })?;
        let content = choice.message.content.ok_or_else(|| {
            AttemptError::Fatal(AiError::InvalidResponse(
                "ответ API не содержит содержимого сообщения".to_string(),
            ))
        })?;
        let payload = parse_ai_payload(&content).map_err(AttemptError::Fatal)?;
        Ok(AiProviderResponse {
            provider: "deepseek".to_string(),
            model,
            payload,
        })
    }

    async fn send_with_retries(
        &self,
        body: &ChatRequest<'_>,
    ) -> Result<AiProviderResponse, AiError> {
        let mut attempt = 0u32;
        loop {
            match self.attempt(body).await {
                Ok(response) => return Ok(response),
                Err(AttemptError::Fatal(error)) => return Err(error),
                Err(AttemptError::Retryable { error, retry_after }) => {
                    if attempt >= self.config.max_retries {
                        return Err(error);
                    }
                    let multiplier = 1u32.checked_shl(attempt.min(10)).unwrap_or(u32::MAX);
                    let exponential = self.config.retry_base_delay.saturating_mul(multiplier);
                    // Retry-After (в секундах) учитывается для 429/503, но
                    // ограничен сверху, чтобы сервер не мог затянуть ожидание.
                    let delay = retry_after.unwrap_or(exponential);
                    tracing::warn!(
                        attempt = attempt + 1,
                        max_retries = self.config.max_retries,
                        error = %error,
                        "повтор запроса к AI после временной ошибки"
                    );
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                }
            }
        }
    }
}

#[async_trait]
impl AiProvider for DeepSeekClient {
    fn provider_name(&self) -> &str {
        "deepseek"
    }

    fn model_name(&self) -> &str {
        &self.config.model
    }

    async fn assess(&self, input: &AiAnalysisInput) -> Result<AiProviderResponse, AiError> {
        let messages = build_chat_messages(input)?;
        let body = ChatRequest {
            model: &self.config.model,
            messages,
            temperature: self.config.temperature,
            max_tokens: self.config.max_tokens,
            response_format: ResponseFormat {
                kind: "json_object",
            },
            stream: false,
        };
        self.send_with_retries(&body).await
    }
}

#[derive(Debug)]
enum AttemptError {
    Retryable {
        error: AiError,
        retry_after: Option<Duration>,
    },
    Fatal(AiError),
}

/// Прочитать тело HTTP-ответа по частям, не превышая `limit` байт.
///
/// Возвращает `(данные, truncated)`: если поток больше лимита, чтение
/// немедленно прекращается, а `truncated` равно `true`. Память ограничена
/// `limit` независимо от заголовка `Content-Length` и длины потока.
async fn read_body_limited(
    response: &mut reqwest::Response,
    limit: usize,
) -> Result<(Vec<u8>, bool), reqwest::Error> {
    let mut body: Vec<u8> = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        let remaining = limit.saturating_sub(body.len());
        if chunk.len() > remaining {
            body.extend_from_slice(&chunk[..remaining]);
            return Ok((body, true));
        }
        body.extend_from_slice(&chunk);
    }
    Ok((body, false))
}

/// Разобрать `Retry-After` (только целые секунды; HTTP-дата игнорируется).
/// Значение ограничено сверху `MAX_RETRY_AFTER_SECS`.
fn retry_after_delay(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let value = headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim();
    let seconds: u64 = value.parse().ok()?;
    Some(Duration::from_secs(seconds.min(MAX_RETRY_AFTER_SECS)))
}

/// Проверить базовый URL API: только `https`, либо `http` строго к
/// `localhost`/loopback-адресу (для локальных тестов и прокси). Логин,
/// пароль, query и fragment в URL запрещены.
fn validate_base_url(base_url: &str) -> Result<String, AiError> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(AiError::Config("не задан базовый URL DeepSeek".to_string()));
    }
    let url = reqwest::Url::parse(trimmed)
        .map_err(|error| AiError::Config(format!("некорректный базовый URL DeepSeek: {error}")))?;
    match url.scheme() {
        "https" => {}
        "http" => {
            let host = url.host_str().ok_or_else(|| {
                AiError::Config("в базовом URL DeepSeek не указан хост".to_string())
            })?;
            let host_without_brackets = host.trim_start_matches('[').trim_end_matches(']');
            let loopback = host.eq_ignore_ascii_case("localhost")
                || host_without_brackets
                    .parse::<std::net::IpAddr>()
                    .map(|address| address.is_loopback())
                    .unwrap_or(false);
            if !loopback {
                return Err(AiError::Config(
                    "DEEPSEEK_BASE_URL должен использовать https (http допускается только для localhost или loopback-адреса)"
                        .to_string(),
                ));
            }
        }
        other => {
            return Err(AiError::Config(format!(
                "DEEPSEEK_BASE_URL использует неподдерживаемую схему «{other}»: нужен https"
            )));
        }
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AiError::Config(
            "DEEPSEEK_BASE_URL не должен содержать логин или пароль".to_string(),
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(AiError::Config(
            "DEEPSEEK_BASE_URL не должен содержать query-параметры или fragment".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

/// Нормализовать имя модели из ответа API: обрезать пробелы, пустое значение
/// заменить на модель из конфигурации, длину ограничить 100 символами.
fn sanitize_model_name(model: Option<String>, fallback: &str) -> String {
    let value = model
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| fallback.to_string());
    if value.chars().count() > MAX_MODEL_NAME_CHARS {
        let mut truncated: String = value.chars().take(MAX_MODEL_NAME_CHARS - 1).collect();
        truncated.push('…');
        truncated
    } else {
        value
    }
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<ChatMessage>,
    temperature: f32,
    max_tokens: u32,
    response_format: ResponseFormat,
    stream: bool,
}

#[derive(Serialize)]
struct ResponseFormat {
    #[serde(rename = "type")]
    kind: &'static str,
}

#[derive(Deserialize)]
struct ChatCompletion {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatChoiceMessage,
}

#[derive(Deserialize)]
struct ChatChoiceMessage {
    #[serde(default)]
    content: Option<String>,
}

fn is_retryable_status(status: StatusCode) -> bool {
    status == StatusCode::REQUEST_TIMEOUT
        || status == StatusCode::TOO_MANY_REQUESTS
        || status.is_server_error()
}

fn map_transport_error(error: &reqwest::Error) -> AiError {
    if error.is_timeout() {
        AiError::Timeout
    } else if error.is_connect() {
        AiError::Network(format!("не удалось подключиться: {error}"))
    } else {
        AiError::Network(error.to_string())
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let mut out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use handover_core::models::{
        AiChecklistRequirement, AiMaterial, MaterialKind, MaterialStatus, Priority,
    };
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread::JoinHandle;
    use std::time::Instant;

    fn sample_input() -> AiAnalysisInput {
        AiAnalysisInput {
            project_name: "Demo".to_string(),
            project_description: "Описание".to_string(),
            materials: vec![AiMaterial {
                name: "README.md".to_string(),
                kind: MaterialKind::Markdown,
                content: "Цель проекта — демонстрация.".to_string(),
                truncated: false,
            }],
            checklist: vec![AiChecklistRequirement {
                id: "project_goal".to_string(),
                title: "Цель проекта".to_string(),
                category: "Контекст".to_string(),
                requirement: "Описание цели".to_string(),
                required: true,
            }],
        }
    }

    fn payload_json() -> String {
        let payload = handover_core::models::AiResponsePayload {
            items: vec![handover_core::models::AiItemAssessment {
                id: "project_goal".to_string(),
                status: MaterialStatus::Present,
                reason: "Цель описана в README.".to_string(),
                issue: None,
                impact: "Рисков не обнаружено.".to_string(),
                recommendation: "Поддерживать описание в актуальном состоянии.".to_string(),
                priority: Priority::Low,
                evidence: vec!["README.md: Цель проекта — демонстрация.".to_string()],
            }],
        };
        serde_json::to_string(&payload).expect("serialize payload")
    }

    fn chat_response(content: &str) -> String {
        serde_json::json!({
            "id": "chatcmpl-test",
            "object": "chat.completion",
            "model": "deepseek-chat",
            "choices": [{
                "index": 0,
                "message": {"role": "assistant", "content": content},
                "finish_reason": "stop"
            }],
            "usage": {"prompt_tokens": 10, "completion_tokens": 10, "total_tokens": 20}
        })
        .to_string()
    }

    fn test_config(url: &str, max_retries: u32) -> DeepSeekConfig {
        DeepSeekConfig::new("sk-test-key-123")
            .with_base_url(url)
            .with_model("deepseek-chat")
            .with_timeout(Duration::from_secs(5))
            .with_max_retries(max_retries)
            .with_retry_base_delay(Duration::from_millis(5))
    }

    struct MockServer {
        addr: SocketAddr,
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<Vec<String>>>,
    }

    impl MockServer {
        fn spawn(responses: Vec<(u16, String)>) -> Self {
            let raw_responses: Vec<String> = responses
                .into_iter()
                .map(|(status, body)| {
                    let reason = if status == 200 { "OK" } else { "Error" };
                    format!(
                        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                })
                .collect();
            Self::spawn_raw(raw_responses)
        }

        /// Сервер, отдающий заранее подготовленные сырые HTTP-ответы
        /// (например, с `Transfer-Encoding: chunked` или редиректом).
        fn spawn_raw(raw_responses: Vec<String>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
            let addr = listener.local_addr().expect("mock server addr");
            listener
                .set_nonblocking(true)
                .expect("nonblocking listener");
            let stop = Arc::new(AtomicBool::new(false));
            let stop_flag = Arc::clone(&stop);
            let handle = std::thread::spawn(move || {
                let mut requests: Vec<String> = Vec::new();
                let mut index = 0usize;
                let started = Instant::now();
                while index < raw_responses.len() && started.elapsed() < Duration::from_secs(10) {
                    if stop_flag.load(Ordering::SeqCst) {
                        break;
                    }
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                            let request = read_http_request(&mut stream);
                            let _ = stream.write_all(raw_responses[index].as_bytes());
                            let _ = stream.flush();
                            requests.push(request);
                            index += 1;
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => break,
                    }
                }
                requests
            });
            Self {
                addr,
                stop,
                handle: Some(handle),
            }
        }

        fn url(&self) -> String {
            format!("http://{}", self.addr)
        }

        fn finish(mut self) -> Vec<String> {
            self.stop.store(true, Ordering::SeqCst);
            match self.handle.take() {
                Some(handle) => handle.join().unwrap_or_default(),
                None => Vec::new(),
            }
        }
    }

    fn read_http_request(stream: &mut TcpStream) -> String {
        let mut data: Vec<u8> = Vec::new();
        let mut buffer = [0u8; 4096];
        let mut header_end: Option<usize> = None;
        let mut content_length = 0usize;

        loop {
            match stream.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    data.extend_from_slice(&buffer[..read]);
                    if header_end.is_none() {
                        if let Some(position) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = Some(position + 4);
                            let headers = String::from_utf8_lossy(&data[..position]);
                            for line in headers.lines() {
                                if let Some((key, value)) = line.split_once(':') {
                                    if key.eq_ignore_ascii_case("content-length") {
                                        content_length = value.trim().parse().unwrap_or(0);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(end) = header_end {
                        if data.len() >= end + content_length {
                            break;
                        }
                    }
                }
                Err(_) => break,
            }
        }
        String::from_utf8_lossy(&data).to_string()
    }

    #[test]
    fn debug_output_redacts_api_key() {
        let config = DeepSeekConfig::new("sk-super-secret-key");
        let debug = format!("{config:?}");
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains("sk-super-secret-key"));

        let client = DeepSeekClient::new(config).expect("client");
        let debug = format!("{client:?}");
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains("sk-super-secret-key"));
    }

    #[test]
    fn from_sources_prefers_environment_key_and_falls_back_to_stored() {
        let env_config =
            DeepSeekConfig::from_sources(Some("sk-env-key".into()), Some("sk-stored-key".into()))
                .expect("ключ из окружения");
        assert_eq!(env_config.api_key_for_test(), "sk-env-key");

        let stored_config =
            DeepSeekConfig::from_sources(Some("   ".into()), Some("sk-stored-key".into()))
                .expect("сохранённый ключ");
        assert_eq!(stored_config.api_key_for_test(), "sk-stored-key");

        let missing = DeepSeekConfig::from_sources(None, None).expect_err("ключа нет");
        assert_eq!(missing, AiError::NotConfigured);

        let debug = format!("{stored_config:?}");
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains("sk-stored-key"));
        assert!(!debug.contains("sk-env-key"));
    }

    #[test]
    fn empty_key_is_rejected_without_configuration() {
        let result = DeepSeekClient::new(DeepSeekConfig::new("   "));
        assert!(matches!(result, Err(AiError::NotConfigured)));
    }

    #[test]
    fn invalid_key_characters_are_rejected() {
        let result = DeepSeekClient::new(DeepSeekConfig::new("sk-key\nwith-newline"));
        assert!(matches!(result, Err(AiError::Config(_))));
    }

    #[tokio::test]
    async fn retries_transient_http_error_and_sends_expected_request() {
        let server = MockServer::spawn(vec![
            (500, "{\"error\":\"temporary\"}".to_string()),
            (200, chat_response(&payload_json())),
        ]);
        let client = DeepSeekClient::new(test_config(&server.url(), 2)).expect("client");
        let response = client.assess(&sample_input()).await.expect("response");

        assert_eq!(response.provider, "deepseek");
        assert_eq!(response.model, "deepseek-chat");
        assert_eq!(response.payload.items.len(), 1);
        assert_eq!(response.payload.items[0].id, "project_goal");
        assert_eq!(response.payload.items[0].status, MaterialStatus::Present);

        let requests = server.finish();
        assert_eq!(requests.len(), 2);
        let first = &requests[0];
        assert!(
            first.starts_with("POST /chat/completions HTTP/1.1"),
            "{first}"
        );
        let lower = first.to_lowercase();
        assert!(lower.contains("authorization: bearer sk-test-key-123"));
        assert!(lower.contains("content-type: application/json"));
        assert!(first.contains("\"response_format\":{\"type\":\"json_object\"}"));
        assert!(first.contains("\"stream\":false"));
        assert!(first.contains("НЕДОВЕРЕННЫЕ ДАННЫЕ"));
        // Пользовательский промпт сериализован как JSON-строка внутри messages[].content.
        assert!(first.contains("materials"));
        assert!(first.contains("checklist"));
        assert!(first.contains("Цель проекта — демонстрация."));
    }

    #[tokio::test]
    async fn does_not_retry_client_error_and_does_not_leak_key() {
        let server = MockServer::spawn(vec![(
            401,
            "{\"error\":{\"message\":\"invalid api key\"}}".to_string(),
        )]);
        let client = DeepSeekClient::new(test_config(&server.url(), 3)).expect("client");
        let error = client.assess(&sample_input()).await.expect_err("error");
        match &error {
            AiError::Http { status, message } => {
                assert_eq!(*status, 401);
                assert!(message.contains("invalid api key"));
            }
            other => panic!("ожидалась Http-ошибка, получено: {other:?}"),
        }
        assert!(!error.to_string().contains("sk-test-key-123"));
        let requests = server.finish();
        assert_eq!(requests.len(), 1);
    }

    #[tokio::test]
    async fn exhausts_retries_on_server_error() {
        let server = MockServer::spawn(vec![
            (503, "unavailable".to_string()),
            (503, "still unavailable".to_string()),
        ]);
        let client = DeepSeekClient::new(test_config(&server.url(), 1)).expect("client");
        let error = client.assess(&sample_input()).await.expect_err("error");
        assert!(matches!(error, AiError::Http { status: 503, .. }));
        let requests = server.finish();
        assert_eq!(requests.len(), 2);
    }

    #[tokio::test]
    async fn invalid_json_content_is_not_retried() {
        let server = MockServer::spawn(vec![(200, chat_response("это не JSON"))]);
        let client = DeepSeekClient::new(test_config(&server.url(), 2)).expect("client");
        let error = client.assess(&sample_input()).await.expect_err("error");
        assert!(matches!(error, AiError::InvalidResponse(_)));
        let requests = server.finish();
        assert_eq!(requests.len(), 1);
    }

    #[tokio::test]
    async fn fenced_json_content_is_accepted() {
        let fenced = format!("```json\n{}\n```", payload_json());
        let server = MockServer::spawn(vec![(200, chat_response(&fenced))]);
        let client = DeepSeekClient::new(test_config(&server.url(), 0)).expect("client");
        let response = client.assess(&sample_input()).await.expect("response");
        assert_eq!(response.payload.items.len(), 1);
        let requests = server.finish();
        assert_eq!(requests.len(), 1);
    }

    #[tokio::test]
    async fn timeout_is_reported() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind slow server");
        let addr = listener.local_addr().expect("addr");
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buffer = [0u8; 8192];
                let _ = stream.read(&mut buffer);
                std::thread::sleep(Duration::from_millis(600));
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
            }
        });
        let config = DeepSeekConfig::new("sk-test-key-123")
            .with_base_url(format!("http://{addr}"))
            .with_timeout(Duration::from_millis(150))
            .with_max_retries(0);
        let client = DeepSeekClient::new(config).expect("client");
        let error = client.assess(&sample_input()).await.expect_err("timeout");
        assert_eq!(error, AiError::Timeout);
        assert!(!error.to_string().contains("sk-test-key-123"));
        let _ = handle.join();
    }

    #[tokio::test]
    async fn connection_error_is_reported_without_leaking_key() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind temporary port");
        let addr = listener.local_addr().expect("addr");
        drop(listener);
        let config = DeepSeekConfig::new("sk-test-key-123")
            .with_base_url(format!("http://{addr}"))
            .with_timeout(Duration::from_secs(2))
            .with_max_retries(0);
        let client = DeepSeekClient::new(config).expect("client");
        let error = client
            .assess(&sample_input())
            .await
            .expect_err("network error");
        assert!(matches!(error, AiError::Network(_) | AiError::Timeout));
        assert!(!error.to_string().contains("sk-test-key-123"));
    }

    #[test]
    fn base_url_must_be_https_or_loopback_http() {
        for valid in [
            "https://api.deepseek.com",
            "https://api.deepseek.com/v1/",
            "http://127.0.0.1:8080",
            "http://localhost:8080",
            "http://[::1]:8080",
        ] {
            let result =
                DeepSeekClient::new(DeepSeekConfig::new("sk-test-key-123").with_base_url(valid));
            assert!(result.is_ok(), "URL {valid} должен быть допустим");
        }

        for invalid in [
            "http://api.deepseek.com",
            "http://example.com:8080",
            "ftp://api.deepseek.com",
            "https://api.deepseek.com?x=1",
            "https://api.deepseek.com#frag",
            "https://user:pass@api.deepseek.com",
            "not a url",
            "",
        ] {
            let result =
                DeepSeekClient::new(DeepSeekConfig::new("sk-test-key-123").with_base_url(invalid));
            assert!(
                matches!(result, Err(AiError::Config(_))),
                "URL {invalid:?} должен быть отклонён"
            );
        }
        let error = DeepSeekClient::new(
            DeepSeekConfig::new("sk-test-key-123").with_base_url("http://api.deepseek.com"),
        )
        .expect_err("http к внешнему хосту запрещён");
        assert!(!error.to_string().contains("sk-test-key-123"));
    }

    #[tokio::test]
    async fn redirect_is_not_followed_with_api_key() {
        let target = MockServer::spawn(vec![(200, chat_response(&payload_json()))]);
        let redirect = format!(
            "HTTP/1.1 302 Found\r\nLocation: {}/steal\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            target.url()
        );
        let server = MockServer::spawn_raw(vec![redirect]);
        let client = DeepSeekClient::new(test_config(&server.url(), 2)).expect("client");
        let error = client
            .assess(&sample_input())
            .await
            .expect_err("редирект не должен выполняться");
        match error {
            AiError::Http { status, .. } => assert_eq!(status, 302),
            other => panic!("ожидалась Http 302, получено: {other:?}"),
        }
        assert_eq!(server.finish().len(), 1);
        assert!(
            target.finish().is_empty(),
            "запрос с Authorization не должен уйти на цель редиректа"
        );
    }

    #[tokio::test]
    async fn oversized_chunked_response_is_rejected_without_unbounded_read() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind chunked server");
        let addr = listener.local_addr().expect("addr");
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let _ = read_http_request(&mut stream);
                let headers = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
                if stream.write_all(headers.as_bytes()).is_err() {
                    return;
                }
                // Первый chunk сразу превышает лимит в 512 КиБ.
                let payload = vec![b'a'; MAX_RESPONSE_BODY_BYTES + 64 * 1024];
                let prefix = format!("{:x}\r\n", payload.len());
                let _ = stream.write_all(prefix.as_bytes());
                let _ = stream.write_all(&payload);
                let _ = stream.write_all(b"\r\n");
                let _ = stream.flush();
                // Если клиент продолжает читать поток, он будет ждать этот
                // хвост; корректный клиент обязан вернуть ошибку сразу.
                std::thread::sleep(Duration::from_millis(400));
                let _ = stream.write_all(b"0\r\n\r\n");
                let _ = stream.flush();
            }
        });

        let config = DeepSeekConfig::new("sk-test-key-123")
            .with_base_url(format!("http://{addr}"))
            .with_timeout(Duration::from_secs(5))
            .with_max_retries(0);
        let client = DeepSeekClient::new(config).expect("client");
        let started = Instant::now();
        let error = client
            .assess(&sample_input())
            .await
            .expect_err("слишком большой ответ должен отклоняться");
        let elapsed = started.elapsed();
        assert!(matches!(error, AiError::InvalidResponse(_)), "{error:?}");
        assert!(error.to_string().contains("слишком большой"), "{error}");
        assert!(
            elapsed < Duration::from_millis(250),
            "чтение должно прерываться при превышении лимита, прошло {elapsed:?}"
        );
        let _ = handle.join();
    }

    #[tokio::test]
    async fn error_response_body_is_read_with_limit() {
        let server = MockServer::spawn(vec![(500, "e".repeat(64 * 1024))]);
        let client = DeepSeekClient::new(test_config(&server.url(), 0)).expect("client");
        let error = client.assess(&sample_input()).await.expect_err("error");
        match error {
            AiError::Http { status, message } => {
                assert_eq!(status, 500);
                assert!(message.chars().count() <= MAX_ERROR_BODY_CHARS + 1);
                assert!(message.trim_end_matches('…').chars().all(|ch| ch == 'e'));
            }
            other => panic!("ожидалась Http-ошибка, получено: {other:?}"),
        }
        let _ = server.finish();
    }

    #[test]
    fn retry_after_header_is_parsed_and_capped() {
        use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};
        let mut headers = HeaderMap::new();
        assert_eq!(retry_after_delay(&headers), None);
        headers.insert(RETRY_AFTER, HeaderValue::from_static("2"));
        assert_eq!(retry_after_delay(&headers), Some(Duration::from_secs(2)));
        headers.insert(RETRY_AFTER, HeaderValue::from_static("999"));
        assert_eq!(
            retry_after_delay(&headers),
            Some(Duration::from_secs(MAX_RETRY_AFTER_SECS))
        );
        headers.insert(
            RETRY_AFTER,
            HeaderValue::from_static("Wed, 21 Oct 2015 07:28:00 GMT"),
        );
        assert_eq!(retry_after_delay(&headers), None);
    }

    #[test]
    fn response_model_name_is_trimmed_and_limited() {
        assert_eq!(
            sanitize_model_name(Some(" deepseek-chat ".into()), "fallback"),
            "deepseek-chat"
        );
        assert_eq!(
            sanitize_model_name(Some("   ".into()), "fallback"),
            "fallback"
        );
        assert_eq!(sanitize_model_name(None, "fallback"), "fallback");
        let long = "m".repeat(500);
        let sanitized = sanitize_model_name(Some(long), "fallback");
        assert!(sanitized.chars().count() <= MAX_MODEL_NAME_CHARS);
        assert!(sanitized.ends_with('…'));
    }
}
