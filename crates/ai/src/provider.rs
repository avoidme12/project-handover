//! Поддерживаемые AI-провайдеры и их параметры по умолчанию.
//!
//! Большинство популярных провайдеров предоставляют OpenAI-совместимый
//! эндпоинт `/chat/completions` (DeepSeek, OpenAI, Google Gemini, OpenRouter,
//! Groq, Mistral, xAI). Anthropic (Claude) использует собственный Messages
//! API и вынесен в отдельный клиент.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// Способ общения с API провайдера.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiStyle {
    /// OpenAI-совместимый `POST /chat/completions`.
    OpenAiCompatible,
    /// Anthropic Messages API `POST /v1/messages`.
    AnthropicMessages,
}

/// Популярные AI-провайдеры, поддерживаемые Handover AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProviderKind {
    DeepSeek,
    OpenAi,
    Anthropic,
    Gemini,
    OpenRouter,
    Groq,
    Mistral,
    Xai,
}

impl ProviderKind {
    /// Все поддерживаемые провайдеры в порядке отображения в интерфейсе.
    pub const ALL: [ProviderKind; 8] = [
        ProviderKind::DeepSeek,
        ProviderKind::OpenAi,
        ProviderKind::Anthropic,
        ProviderKind::Gemini,
        ProviderKind::OpenRouter,
        ProviderKind::Groq,
        ProviderKind::Mistral,
        ProviderKind::Xai,
    ];

    /// Стабильный идентификатор (используется в настройках, credentials.json,
    /// переменных окружения и поле `provider` отчёта).
    pub fn id(self) -> &'static str {
        match self {
            ProviderKind::DeepSeek => "deepseek",
            ProviderKind::OpenAi => "openai",
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::Gemini => "gemini",
            ProviderKind::OpenRouter => "openrouter",
            ProviderKind::Groq => "groq",
            ProviderKind::Mistral => "mistral",
            ProviderKind::Xai => "xai",
        }
    }

    /// Название для интерфейса.
    pub fn label(self) -> &'static str {
        match self {
            ProviderKind::DeepSeek => "DeepSeek",
            ProviderKind::OpenAi => "OpenAI (ChatGPT)",
            ProviderKind::Anthropic => "Anthropic (Claude)",
            ProviderKind::Gemini => "Google Gemini",
            ProviderKind::OpenRouter => "OpenRouter",
            ProviderKind::Groq => "Groq",
            ProviderKind::Mistral => "Mistral AI",
            ProviderKind::Xai => "xAI (Grok)",
        }
    }

    /// Имя переменной окружения с API-ключом провайдера.
    pub fn env_var(self) -> &'static str {
        match self {
            ProviderKind::DeepSeek => "DEEPSEEK_API_KEY",
            ProviderKind::OpenAi => "OPENAI_API_KEY",
            ProviderKind::Anthropic => "ANTHROPIC_API_KEY",
            ProviderKind::Gemini => "GEMINI_API_KEY",
            ProviderKind::OpenRouter => "OPENROUTER_API_KEY",
            ProviderKind::Groq => "GROQ_API_KEY",
            ProviderKind::Mistral => "MISTRAL_API_KEY",
            ProviderKind::Xai => "XAI_API_KEY",
        }
    }

    /// Базовый URL API по умолчанию.
    pub fn default_base_url(self) -> &'static str {
        match self {
            ProviderKind::DeepSeek => "https://api.deepseek.com",
            ProviderKind::OpenAi => "https://api.openai.com/v1",
            ProviderKind::Anthropic => "https://api.anthropic.com",
            ProviderKind::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            ProviderKind::OpenRouter => "https://openrouter.ai/api/v1",
            ProviderKind::Groq => "https://api.groq.com/openai/v1",
            ProviderKind::Mistral => "https://api.mistral.ai/v1",
            ProviderKind::Xai => "https://api.x.ai/v1",
        }
    }

    /// Модель по умолчанию.
    pub fn default_model(self) -> &'static str {
        match self {
            ProviderKind::DeepSeek => "deepseek-chat",
            ProviderKind::OpenAi => "gpt-4o-mini",
            ProviderKind::Anthropic => "claude-sonnet-4-5",
            ProviderKind::Gemini => "gemini-2.5-flash",
            ProviderKind::OpenRouter => "openai/gpt-4o-mini",
            ProviderKind::Groq => "llama-3.3-70b-versatile",
            ProviderKind::Mistral => "mistral-small-latest",
            ProviderKind::Xai => "grok-3-mini",
        }
    }

    /// Способ общения с API.
    pub fn api_style(self) -> ApiStyle {
        match self {
            ProviderKind::Anthropic => ApiStyle::AnthropicMessages,
            _ => ApiStyle::OpenAiCompatible,
        }
    }

    /// Где получить API-ключ (подсказка для интерфейса).
    pub fn console_hint(self) -> &'static str {
        match self {
            ProviderKind::DeepSeek => "platform.deepseek.com -> API keys",
            ProviderKind::OpenAi => "platform.openai.com -> API keys",
            ProviderKind::Anthropic => "console.anthropic.com -> API keys",
            ProviderKind::Gemini => "aistudio.google.com -> API keys",
            ProviderKind::OpenRouter => "openrouter.ai -> Keys",
            ProviderKind::Groq => "console.groq.com -> API keys",
            ProviderKind::Mistral => "console.mistral.ai -> API keys",
            ProviderKind::Xai => "console.x.ai -> API keys",
        }
    }

    /// Разобрать идентификатор (с поддержкой распространённых синонимов).
    pub fn from_id(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "deepseek" | "deep-seek" => Some(ProviderKind::DeepSeek),
            "openai" | "open-ai" | "chatgpt" | "gpt" => Some(ProviderKind::OpenAi),
            "anthropic" | "claude" => Some(ProviderKind::Anthropic),
            "gemini" | "google" | "google-gemini" => Some(ProviderKind::Gemini),
            "openrouter" | "open-router" => Some(ProviderKind::OpenRouter),
            "groq" => Some(ProviderKind::Groq),
            "mistral" | "mistralai" => Some(ProviderKind::Mistral),
            "xai" | "x-ai" | "grok" => Some(ProviderKind::Xai),
            _ => None,
        }
    }
}

impl fmt::Display for ProviderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl FromStr for ProviderKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        ProviderKind::from_id(value).ok_or_else(|| {
            format!(
                "неизвестный AI-провайдер «{value}» (доступны: {})",
                ProviderKind::ALL
                    .iter()
                    .map(|provider| provider.id())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
    }
}

impl Serialize for ProviderKind {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.id())
    }
}

impl<'de> Deserialize<'de> for ProviderKind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        ProviderKind::from_id(&value)
            .ok_or_else(|| serde::de::Error::custom(format!("неизвестный AI-провайдер: {value}")))
    }
}
