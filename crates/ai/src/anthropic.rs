//! Клиент Anthropic Messages API (`POST /v1/messages`).
//!
//! Anthropic (Claude) не использует OpenAI-совместимый `/chat/completions`,
//! поэтому вызов отличается: ключ передаётся в заголовке `x-api-key`,
//! обязателен `anthropic-version`, системный промпт — отдельное поле
//! `system`, ответ приходит в виде массива блоков `content[].text`.
//! Вся сетевая защита (https/loopback, запрет редиректов, потоковое чтение с
//! лимитом, повторы с `Retry-After`) переиспользуется из `deepseek.rs`.

use crate::deepseek::{
    env_max_retries, env_non_empty, env_timeout, is_retryable_status, map_transport_error,
    read_body_limited, retry_after_delay, sanitize_model_name, validate_base_url, AttemptError,
    MAX_ERROR_BODY_BYTES, MAX_ERROR_BODY_CHARS, MAX_RESPONSE_BODY_BYTES,
};
use crate::prompt::{build_user_prompt, parse_ai_payload, SYSTEM_PROMPT};
use crate::provider::ProviderKind;
use async_trait::async_trait;
use handover_core::ai::{AiError, AiProvider};
use handover_core::models::{AiAnalysisInput, AiProviderResponse};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::Duration;

/// Версия Anthropic Messages API.
pub const ANTHROPIC_VERSION: &str = "2023-06-01";
/// Базовый URL Anthropic API по умолчанию.
pub const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
/// Тайм-аут запроса по умолчанию (секунды).
pub const DEFAULT_TIMEOUT_SECS: u64 = 60;
/// Количество повторных попыток по умолчанию.
pub const DEFAULT_MAX_RETRIES: u32 = 2;
/// Базовая задержка перед повтором (миллисекунды).
pub const DEFAULT_RETRY_BASE_MS: u64 = 500;

/// Конфигурация клиента Anthropic. Ключ не выводится в `Debug`.
#[derive(Clone)]
pub struct AnthropicConfig {
    api_key: String,
    /// Базовый URL (например, `https://api.anthropic.com`).
    pub base_url: String,
    /// Модель (например, `claude-sonnet-4-5`).
    pub model: String,
    /// Тайм-аут одного HTTP-запроса.
    pub timeout: Duration,
    /// Количество повторных попыток при временных ошибках.
    pub max_retries: u32,
    /// Базовая задержка перед повтором.
    pub retry_base_delay: Duration,
    /// Температура генерации.
    pub temperature: f32,
    /// Максимальное количество токенов ответа.
    pub max_tokens: u32,
}

impl fmt::Debug for AnthropicConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnthropicConfig")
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

impl AnthropicConfig {
    /// Создать конфигурацию с параметрами Anthropic по умолчанию.
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into().trim().to_string(),
            base_url: DEFAULT_BASE_URL.to_string(),
            model: ProviderKind::Anthropic.default_model().to_string(),
            timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECS),
            max_retries: DEFAULT_MAX_RETRIES,
            retry_base_delay: Duration::from_millis(DEFAULT_RETRY_BASE_MS),
            temperature: 0.0,
            max_tokens: 4096,
        }
    }

    /// Собрать конфигурацию из окружения, локального хранилища ключей и
    /// настроек пользователя (ключ `ANTHROPIC_API_KEY` или `credentials.json`).
    pub fn from_provider(model_override: Option<String>) -> Result<Self, AiError> {
        let provider = ProviderKind::Anthropic;
        let env_key = crate::env_api_key_for(provider);
        let stored_key = if env_key.is_none() {
            match handover_platform::load_stored_api_key_for(provider.id()) {
                Ok(key) => key,
                Err(error) => {
                    tracing::warn!(
                        provider = provider.id(),
                        error = %error,
                        "не удалось прочитать сохранённый локальный API-ключ"
                    );
                    None
                }
            }
        } else {
            None
        };
        let clean = |value: Option<String>| {
            value
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
        };
        let key = clean(env_key)
            .or_else(|| clean(stored_key))
            .ok_or(AiError::NotConfigured)?;
        let mut config = Self::new(key);

        let explicit_model = clean(model_override).or_else(|| env_non_empty("HANDOVER_AI_MODEL"));
        if let Some(model) = explicit_model {
            config.model = model;
        } else if let Ok(settings) = handover_platform::load_settings() {
            if let Some(model) = settings
                .ai_models
                .get(provider.id())
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
            {
                config.model = model;
            }
        }
        if let Some(value) = env_non_empty("HANDOVER_AI_BASE_URL") {
            config.base_url = value.trim_end_matches('/').to_string();
        }
        if let Some(timeout) = env_timeout("HANDOVER_AI_TIMEOUT_SECS")? {
            config.timeout = timeout;
        }
        if let Some(retries) = env_max_retries("HANDOVER_AI_MAX_RETRIES")? {
            config.max_retries = retries;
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
}

/// Клиент Anthropic Messages API, реализующий [`AiProvider`].
#[derive(Clone)]
pub struct AnthropicClient {
    config: AnthropicConfig,
    http: reqwest::Client,
}

impl fmt::Debug for AnthropicClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnthropicClient")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl AnthropicClient {
    /// Создать клиент и проверить конфигурацию. Сетевые запросы не выполняются.
    pub fn new(config: AnthropicConfig) -> Result<Self, AiError> {
        let key = config.api_key.trim();
        if key.is_empty() {
            return Err(AiError::NotConfigured);
        }
        if key
            .chars()
            .any(|ch| ch.is_whitespace() || !ch.is_ascii_graphic())
        {
            return Err(AiError::Config(
                "API-ключ ANTHROPIC_API_KEY содержит недопустимые символы".to_string(),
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
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("handover-ai/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| AiError::Config(format!("не удалось создать HTTP-клиент: {error}")))?;
        Ok(Self { config, http })
    }

    /// Конфигурация клиента (без доступа к API-ключу).
    pub fn config(&self) -> &AnthropicConfig {
        &self.config
    }

    fn endpoint(&self) -> String {
        format!("{}/v1/messages", self.config.base_url.trim_end_matches('/'))
    }

    async fn attempt(
        &self,
        body: &MessagesRequest<'_>,
    ) -> Result<AiProviderResponse, AttemptError> {
        let mut response = self
            .http
            .post(self.endpoint())
            .header("x-api-key", &self.config.api_key)
            .header("anthropic-version", ANTHROPIC_VERSION)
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
            let (raw, _) = read_body_limited(&mut response, MAX_ERROR_BODY_BYTES)
                .await
                .unwrap_or_default();
            let raw = String::from_utf8_lossy(&raw);
            let normalized = raw.split_whitespace().collect::<Vec<_>>().join(" ");
            let message = super::deepseek::truncate_chars(&normalized, MAX_ERROR_BODY_CHARS);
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

        let completion: MessagesResponse = serde_json::from_slice(&raw).map_err(|error| {
            AttemptError::Fatal(AiError::InvalidResponse(format!(
                "не удалось разобрать ответ API: {error}"
            )))
        })?;
        let model = sanitize_model_name(completion.model, &self.config.model);
        let text = completion
            .content
            .into_iter()
            .filter(|block| block.kind == "text")
            .filter_map(|block| block.text)
            .collect::<Vec<_>>()
            .join("\n");
        if text.trim().is_empty() {
            return Err(AttemptError::Fatal(AiError::InvalidResponse(
                "ответ API не содержит текстовых блоков".to_string(),
            )));
        }
        let payload = parse_ai_payload(&text).map_err(AttemptError::Fatal)?;
        Ok(AiProviderResponse {
            provider: ProviderKind::Anthropic.id().to_string(),
            model,
            payload,
        })
    }

    async fn send_with_retries(
        &self,
        body: &MessagesRequest<'_>,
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
                    let delay = retry_after.unwrap_or(exponential);
                    tracing::warn!(
                        attempt = attempt + 1,
                        max_retries = self.config.max_retries,
                        error = %error,
                        "повтор запроса к Anthropic после временной ошибки"
                    );
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                }
            }
        }
    }
}

#[async_trait]
impl AiProvider for AnthropicClient {
    fn provider_name(&self) -> &str {
        ProviderKind::Anthropic.id()
    }

    fn model_name(&self) -> &str {
        &self.config.model
    }

    async fn assess(&self, input: &AiAnalysisInput) -> Result<AiProviderResponse, AiError> {
        let user_prompt = build_user_prompt(input)?;
        let body = MessagesRequest {
            model: &self.config.model,
            max_tokens: self.config.max_tokens,
            temperature: self.config.temperature,
            system: SYSTEM_PROMPT,
            messages: vec![AnthropicMessage {
                role: "user",
                content: user_prompt,
            }],
        };
        self.send_with_retries(&body).await
    }
}

#[derive(Serialize)]
struct MessagesRequest<'a> {
    model: &'a str,
    max_tokens: u32,
    temperature: f32,
    system: &'static str,
    messages: Vec<AnthropicMessage>,
}

#[derive(Serialize)]
struct AnthropicMessage {
    role: &'static str,
    content: String,
}

#[derive(Deserialize)]
struct MessagesResponse {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    content: Vec<ContentBlock>,
}

#[derive(Deserialize)]
struct ContentBlock {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use handover_core::models::{
        AiChecklistRequirement, AiMaterial, MaterialKind, MaterialStatus, Priority,
    };
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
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

    fn inner_payload() -> String {
        let payload = handover_core::models::AiResponsePayload {
            items: vec![handover_core::models::AiItemAssessment {
                id: "project_goal".to_string(),
                status: MaterialStatus::Present,
                reason: "Цель описана в README.".to_string(),
                issue: None,
                impact: "Рисков не обнаружено.".to_string(),
                recommendation: "Поддерживать описание.".to_string(),
                priority: Priority::Low,
                evidence: vec!["README.md: Цель проекта — демонстрация.".to_string()],
            }],
        };
        serde_json::to_string(&payload).expect("payload")
    }

    fn anthropic_response(text: &str) -> String {
        serde_json::json!({
            "id": "msg_test",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-4-5",
            "content": [
                {"type": "text", "text": text}
            ]
        })
        .to_string()
    }

    fn read_request(stream: &mut TcpStream) -> String {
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

    #[tokio::test]
    async fn anthropic_client_sends_messages_request_and_parses_response() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let body = anthropic_response(&inner_payload());
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let request = read_request(&mut stream);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
            request
        });

        let config = AnthropicConfig::new("sk-ant-test-key")
            .with_base_url(format!("http://{addr}"))
            .with_model("claude-sonnet-4-5")
            .with_timeout(Duration::from_secs(5))
            .with_max_retries(0);
        let client = AnthropicClient::new(config).expect("client");
        let response = client.assess(&sample_input()).await.expect("response");
        assert_eq!(response.provider, "anthropic");
        assert_eq!(response.model, "claude-sonnet-4-5");
        assert_eq!(response.payload.items.len(), 1);
        assert_eq!(response.payload.items[0].id, "project_goal");

        let request = handle.join().expect("server thread");
        assert!(
            request.starts_with("POST /v1/messages HTTP/1.1"),
            "{request}"
        );
        let lower = request.to_lowercase();
        assert!(lower.contains("x-api-key: sk-ant-test-key"));
        assert!(lower.contains("anthropic-version: 2023-06-01"));
        assert!(request.contains("\"system\":"));
        assert!(request.contains("\"messages\":[{\"role\":\"user\""));
        assert!(request.contains("Цель проекта — демонстрация."));
    }

    #[tokio::test]
    async fn anthropic_client_handles_text_blocks_and_error_status() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = read_request(&mut stream);
            let body = "{\"error\":{\"message\":\"invalid x-api-key\"}}";
            let response = format!(
                "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        });
        let config = AnthropicConfig::new("sk-ant-test-key")
            .with_base_url(format!("http://{addr}"))
            .with_timeout(Duration::from_secs(5))
            .with_max_retries(3);
        let client = AnthropicClient::new(config).expect("client");
        let started = Instant::now();
        let error = client
            .assess(&sample_input())
            .await
            .expect_err("401 должен вернуть ошибку");
        match error {
            AiError::Http { status, .. } => assert_eq!(status, 401),
            other => panic!("ожидалась Http 401, получено: {other:?}"),
        }
        assert!(started.elapsed() < Duration::from_secs(2));
        let _ = handle.join();
    }

    #[test]
    fn anthropic_config_rejects_insecure_base_url_and_redacts_key() {
        let error = AnthropicClient::new(
            AnthropicConfig::new("sk-ant-secret").with_base_url("http://api.anthropic.com"),
        )
        .expect_err("http к внешнему хосту запрещён");
        assert!(matches!(error, AiError::Config(_)));
        assert!(!error.to_string().contains("sk-ant-secret"));

        let config = AnthropicConfig::new("sk-ant-secret");
        let debug = format!("{config:?}");
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains("sk-ant-secret"));
    }
}
