//! Интеграция Handover AI с DeepSeek API.
//!
//! Крейт отвечает за формирование запросов и системных промптов, вызов
//! OpenAI-совместимого эндпоинта `/chat/completions`, обработку ошибок,
//! тайм-ауты, повторные попытки при временных сбоях и первичный разбор
//! JSON-ответа. Семантическая проверка оценок по чек-листу выполняется
//! в `handover-core`.
//!
//! API-ключ берётся из переменной окружения `DEEPSEEK_API_KEY` (или `.env`),
//! а если её нет — из локального хранилища `credentials.json`, которое
//! заполняется в настройках Desktop (`handover-platform`). Ключ не
//! сериализуется, не выводится в `Debug` и не попадает в сообщения об ошибках.

pub mod deepseek;
pub mod prompt;

pub use deepseek::{DeepSeekClient, DeepSeekConfig};
pub use handover_core::ai::AiError;
pub use prompt::{build_chat_messages, build_user_prompt, parse_ai_payload, SYSTEM_PROMPT};

/// Источник API-ключа DeepSeek.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiKeySource {
    /// Переменная окружения `DEEPSEEK_API_KEY` (или `.env`).
    Environment,
    /// Ключ, сохранённый локально из настроек приложения.
    Stored,
}

impl ApiKeySource {
    /// Подпись источника для интерфейса.
    pub fn label(self) -> &'static str {
        match self {
            ApiKeySource::Environment => "переменная окружения DEEPSEEK_API_KEY",
            ApiKeySource::Stored => "сохранённый локальный ключ",
        }
    }
}

/// Непустой ключ из переменной окружения (внутреннее использование).
pub(crate) fn env_api_key() -> Option<String> {
    std::env::var("DEEPSEEK_API_KEY")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Загрузить `.env` из текущего каталога (или его родителей). Ошибки игнорируются:
/// отсутствие `.env` — нормальная ситуация.
pub fn load_dotenv() {
    let _ = dotenvy::dotenv();
}

/// Проверить, доступен ли ключ DeepSeek (переменная окружения или сохранённый
/// локальный ключ). Сам ключ наружу не возвращается.
pub fn api_key_present() -> bool {
    api_key_source().is_some()
}

/// Определить источник ключа. Переменная окружения имеет приоритет над
/// сохранённым локальным ключом.
pub fn api_key_source() -> Option<ApiKeySource> {
    if env_api_key().is_some() {
        return Some(ApiKeySource::Environment);
    }
    match handover_platform::load_stored_api_key() {
        Ok(Some(_)) => Some(ApiKeySource::Stored),
        Ok(None) => None,
        Err(error) => {
            tracing::warn!(
                error = %error,
                "не удалось прочитать сохранённый локальный API-ключ"
            );
            None
        }
    }
}

/// Создать клиент DeepSeek: ключ из окружения или локального хранилища.
pub fn client_from_env() -> Result<DeepSeekClient, AiError> {
    DeepSeekClient::from_env_or_store()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_key_source_labels_are_human_readable() {
        assert!(ApiKeySource::Environment
            .label()
            .contains("DEEPSEEK_API_KEY"));
        assert!(!ApiKeySource::Stored.label().is_empty());
    }
}
