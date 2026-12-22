//! Контракт между Core Engine и AI-провайдером.
//!
//! Core не зависит от конкретного AI-провайдера или HTTP-библиотек: он
//! работает с трейтом [`AiProvider`], а реализации живут в крейте `handover-ai`.

use crate::models::{AiAnalysisInput, AiProviderResponse};
use async_trait::async_trait;

/// Ошибка AI-анализа. Сообщения не должны содержать секретов.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AiError {
    /// Провайдер не настроен (например, отсутствует API-ключ).
    #[error("AI-провайдер не настроен: не найден API-ключ (проверьте переменную окружения провайдера или Настройки → AI-провайдер)")]
    NotConfigured,
    /// Некорректная конфигурация.
    #[error("ошибка конфигурации AI: {0}")]
    Config(String),
    /// Сетевая ошибка.
    #[error("сетевая ошибка при обращении к AI: {0}")]
    Network(String),
    /// Превышен тайм-аут запроса.
    #[error("превышен тайм-аут запроса к AI")]
    Timeout,
    /// AI вернул ошибочный HTTP-статус.
    #[error("AI вернул HTTP {status}: {message}")]
    Http { status: u16, message: String },
    /// Ответ не соответствует ожидаемому JSON-контракту.
    #[error("некорректный ответ AI: {0}")]
    InvalidResponse(String),
}

/// Асинхронный AI-провайдер, возвращающий структурированные оценки.
#[async_trait]
pub trait AiProvider: Send + Sync {
    /// Имя провайдера (например, `deepseek`).
    fn provider_name(&self) -> &str;

    /// Имя используемой модели.
    fn model_name(&self) -> &str;

    /// Оценить материалы проекта по чек-листу.
    async fn assess(&self, input: &AiAnalysisInput) -> Result<AiProviderResponse, AiError>;
}
