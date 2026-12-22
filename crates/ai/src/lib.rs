//! Интеграция Handover AI с DeepSeek API.
//!
//! Крейт отвечает за формирование запросов и системных промптов, вызов
//! OpenAI-совместимого эндпоинта `/chat/completions`, обработку ошибок,
//! тайм-ауты, повторные попытки при временных сбоях и первичный разбор
//! JSON-ответа. Семантическая проверка оценок по чек-листу выполняется
//! в `handover-core`.
//!
//! API-ключ читается только из переменной окружения `DEEPSEEK_API_KEY`
//! (или `.env`), не сериализуется, не выводится в `Debug` и не попадает
//! в сообщения об ошибках.

pub mod deepseek;
pub mod prompt;

pub use deepseek::{DeepSeekClient, DeepSeekConfig};
pub use handover_core::ai::AiError;
pub use prompt::{build_chat_messages, build_user_prompt, parse_ai_payload, SYSTEM_PROMPT};

/// Загрузить `.env` из текущего каталога (или его родителей). Ошибки игнорируются:
/// отсутствие `.env` — нормальная ситуация.
pub fn load_dotenv() {
    let _ = dotenvy::dotenv();
}

/// Проверить, задан ли непустой `DEEPSEEK_API_KEY`. Сам ключ наружу не возвращается.
pub fn api_key_present() -> bool {
    std::env::var("DEEPSEEK_API_KEY")
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false)
}

/// Создать клиент DeepSeek по переменным окружения.
pub fn client_from_env() -> Result<DeepSeekClient, AiError> {
    DeepSeekClient::from_env()
}
