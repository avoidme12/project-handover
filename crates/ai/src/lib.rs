//! Интеграция Handover AI с популярными AI-провайдерами.
//!
//! Поддерживаются DeepSeek, OpenAI, Anthropic (Claude), Google Gemini,
//! OpenRouter, Groq, Mistral AI и xAI (Grok). Большинство из них используют
//! OpenAI-совместимый `/chat/completions` (клиент `OpenAiCompatClient`),
//! Anthropic — собственный Messages API (`AnthropicClient`).
//!
//! Крейт отвечает за выбор активного провайдера, формирование запросов и
//! системных промптов, обработку ошибок, тайм-ауты, повторные попытки при
//! временных сбоях и первичный разбор JSON-ответа. Семантическая проверка
//! оценок по чек-листу выполняется в `handover-core`.
//!
//! Модель ключей — BYOK (bring your own key): ключ провайдера берётся из его
//! переменной окружения (`DEEPSEEK_API_KEY`, `OPENAI_API_KEY`, …), а если её
//! нет — из локального хранилища `credentials.json`, которое заполняется в
//! настройках Desktop. Ключи не сериализуются в отчёты, не выводятся в `Debug`
//! и не попадают в сообщения об ошибках.

pub mod anthropic;
pub mod deepseek;
pub mod prompt;
pub mod provider;

pub use anthropic::{AnthropicClient, AnthropicConfig};
pub use deepseek::{DeepSeekClient, DeepSeekConfig, OpenAiCompatClient, OpenAiCompatConfig};
pub use handover_core::ai::{AiError, AiProvider};
pub use prompt::{build_chat_messages, build_user_prompt, parse_ai_payload, SYSTEM_PROMPT};
pub use provider::{ApiStyle, ProviderKind};

use std::collections::BTreeMap;

/// Источник API-ключа выбранного провайдера.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiKeySource {
    /// Переменная окружения провайдера (например, `OPENAI_API_KEY`).
    Environment,
    /// Ключ, сохранённый локально из настроек приложения.
    Stored,
}

impl ApiKeySource {
    /// Общая подпись источника.
    pub fn label(self) -> &'static str {
        match self {
            ApiKeySource::Environment => "переменная окружения",
            ApiKeySource::Stored => "сохранённый локальный ключ",
        }
    }

    /// Подпись с именем переменной окружения конкретного провайдера.
    pub fn label_for(self, provider: ProviderKind) -> String {
        match self {
            ApiKeySource::Environment => format!("переменная окружения {}", provider.env_var()),
            ApiKeySource::Stored => "сохранённый локальный ключ".to_string(),
        }
    }
}

fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

/// Непустой ключ провайдера из переменной окружения (внутреннее использование).
pub(crate) fn env_api_key_for(provider: ProviderKind) -> Option<String> {
    let primary = non_empty(std::env::var(provider.env_var()).ok());
    primary.or_else(|| match provider {
        ProviderKind::Gemini => non_empty(std::env::var("GOOGLE_API_KEY").ok()),
        _ => None,
    })
}

fn stored_key_for(provider: ProviderKind) -> Option<String> {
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
}

/// Загрузить `.env` из текущего каталога (или его родителей). Ошибки игнорируются:
/// отсутствие `.env` — нормальная ситуация.
pub fn load_dotenv() {
    let _ = dotenvy::dotenv();
}

/// Проверить, есть ли сохранённый локально ключ для провайдера.
pub fn stored_key_present_for(provider: ProviderKind) -> bool {
    stored_key_for(provider).is_some()
}

/// Определить источник ключа для конкретного провайдера. Переменная
/// окружения имеет приоритет над сохранённым локальным ключом.
pub fn api_key_source_for(provider: ProviderKind) -> Option<ApiKeySource> {
    if env_api_key_for(provider).is_some() {
        return Some(ApiKeySource::Environment);
    }
    if stored_key_for(provider).is_some() {
        return Some(ApiKeySource::Stored);
    }
    None
}

/// Доступен ли ключ для конкретного провайдера.
pub fn api_key_present_for(provider: ProviderKind) -> bool {
    api_key_source_for(provider).is_some()
}

/// Выбрать активного провайдера.
///
/// Порядок: явный аргумент → переменная окружения `HANDOVER_AI_PROVIDER` →
/// настройка `ai_provider` в `settings.json` → первый провайдер с доступным
/// ключом (DeepSeek, OpenAI, Anthropic, Gemini, OpenRouter, Groq, Mistral,
/// xAI) → DeepSeek по умолчанию (для детерминированного режима без ключей).
pub fn resolve_provider(explicit: Option<ProviderKind>) -> ProviderKind {
    if let Some(provider) = explicit {
        return provider;
    }
    if let Some(provider) = std::env::var("HANDOVER_AI_PROVIDER")
        .ok()
        .and_then(|value| ProviderKind::from_id(&value))
    {
        return provider;
    }
    if let Ok(settings) = handover_platform::load_settings() {
        if let Some(provider) = settings
            .ai_provider
            .as_deref()
            .and_then(ProviderKind::from_id)
        {
            return provider;
        }
    }
    ProviderKind::ALL
        .into_iter()
        .find(|provider| api_key_source_for(*provider).is_some())
        .unwrap_or(ProviderKind::DeepSeek)
}

/// Активный AI-провайдер (с учётом настроек и доступных ключей).
pub fn active_provider() -> ProviderKind {
    resolve_provider(None)
}

/// Проверить, доступен ли ключ активного провайдера.
pub fn api_key_present() -> bool {
    api_key_source().is_some()
}

/// Источник ключа активного провайдера.
pub fn api_key_source() -> Option<ApiKeySource> {
    api_key_source_for(active_provider())
}

/// Модель по умолчанию для провайдера с учётом настроек пользователя
/// (без обращения к сети). Используется интерфейсом для предзаполнения поля.
pub fn configured_model(provider: ProviderKind) -> String {
    models_from_settings()
        .get(provider.id())
        .map(|model| model.trim().to_string())
        .filter(|model| !model.is_empty())
        .unwrap_or_else(|| provider.default_model().to_string())
}

fn models_from_settings() -> BTreeMap<String, String> {
    handover_platform::load_settings()
        .map(|settings| settings.ai_models)
        .unwrap_or_default()
}

/// Создать клиент выбранного AI-провайдера.
///
/// * `provider == None` — активный провайдер ([`resolve_provider`]);
/// * `model_override` — явная модель (например, из CLI `--model`), иначе
///   модель из окружения/настроек/по умолчанию.
///
/// Ключ берётся из переменной окружения провайдера или из локального
/// хранилища. Если ключа нет, возвращается [`AiError::NotConfigured`].
pub fn create_client(
    provider: Option<ProviderKind>,
    model_override: Option<&str>,
) -> Result<Box<dyn AiProvider>, AiError> {
    let provider = resolve_provider(provider);
    let model = model_override
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .map(str::to_string);
    match provider.api_style() {
        ApiStyle::OpenAiCompatible => {
            let config = OpenAiCompatConfig::from_provider(provider, model)?;
            Ok(Box::new(OpenAiCompatClient::new(config)?))
        }
        ApiStyle::AnthropicMessages => {
            let config = AnthropicConfig::from_provider(model)?;
            Ok(Box::new(AnthropicClient::new(config)?))
        }
    }
}

/// Устаревшее имя: создать клиент DeepSeek (ключ из окружения или хранилища).
pub fn client_from_env() -> Result<DeepSeekClient, AiError> {
    DeepSeekClient::from_env_or_store()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_key_source_labels_are_human_readable() {
        assert!(ApiKeySource::Environment
            .label_for(ProviderKind::OpenAi)
            .contains("OPENAI_API_KEY"));
        assert!(ApiKeySource::Environment
            .label_for(ProviderKind::DeepSeek)
            .contains("DEEPSEEK_API_KEY"));
        assert!(!ApiKeySource::Stored.label().is_empty());
        assert!(ApiKeySource::Stored
            .label_for(ProviderKind::Anthropic)
            .contains("локальный"));
    }

    #[test]
    fn provider_metadata_is_complete_and_unique() {
        let mut ids: Vec<&str> = ProviderKind::ALL.iter().map(|p| p.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ProviderKind::ALL.len());
        for provider in ProviderKind::ALL {
            assert_eq!(ProviderKind::from_id(provider.id()), Some(provider));
            assert!(!provider.label().is_empty());
            assert!(provider.env_var().ends_with("_API_KEY"));
            assert!(!provider.default_model().is_empty());
            assert!(!provider.console_hint().is_empty());
            assert!(
                provider.default_base_url().starts_with("https://"),
                "{} должен использовать https",
                provider.id()
            );
            let json = serde_json::to_string(&provider).expect("serialize");
            assert_eq!(json, format!("\"{}\"", provider.id()));
            let parsed: ProviderKind = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(parsed, provider);
        }
        assert_eq!(
            ProviderKind::from_id("claude"),
            Some(ProviderKind::Anthropic)
        );
        assert_eq!(ProviderKind::from_id("chatgpt"), Some(ProviderKind::OpenAi));
        assert_eq!(ProviderKind::from_id("unknown"), None);
        assert!("bad".parse::<ProviderKind>().is_err());
    }
}
