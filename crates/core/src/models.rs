//! Модели данных Handover AI.
//!
//! Все публичные структуры сериализуются через Serde и образуют
//! стабильный JSON-контракт между Core, AI, CLI и Desktop.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Версия схемы JSON-отчёта.
pub const REPORT_SCHEMA_VERSION: &str = "1.0";

/// Дисклеймер оценки готовности.
pub const READINESS_DISCLAIMER: &str =
    "Оценка отражает комплектность переданных материалов и не гарантирует качество проекта.";

/// Статус проверки материала.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MaterialStatus {
    /// Материал достаточен.
    Present,
    /// Материал отсутствует.
    Missing,
    /// Материал требует уточнения.
    Unclear,
}

impl MaterialStatus {
    /// Все статусы в порядке отображения.
    pub const ALL: [MaterialStatus; 3] = [
        MaterialStatus::Present,
        MaterialStatus::Missing,
        MaterialStatus::Unclear,
    ];

    /// Подпись для интерфейса (в стиле дизайнерского прототипа).
    pub fn label(self) -> &'static str {
        match self {
            MaterialStatus::Present => "✔ Присутствует",
            MaterialStatus::Missing => "✖ Отсутствует",
            MaterialStatus::Unclear => "? Требует уточнения",
        }
    }

    /// Короткая подпись без символов.
    pub fn short_label(self) -> &'static str {
        match self {
            MaterialStatus::Present => "Присутствует",
            MaterialStatus::Missing => "Отсутствует",
            MaterialStatus::Unclear => "Требует уточнения",
        }
    }

    /// Значение для JSON и CLI.
    pub fn as_str(self) -> &'static str {
        match self {
            MaterialStatus::Present => "present",
            MaterialStatus::Missing => "missing",
            MaterialStatus::Unclear => "unclear",
        }
    }

    /// Выполнен ли пункт.
    pub fn is_present(self) -> bool {
        matches!(self, MaterialStatus::Present)
    }
}

impl fmt::Display for MaterialStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for MaterialStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "present" => Ok(MaterialStatus::Present),
            "missing" => Ok(MaterialStatus::Missing),
            "unclear" => Ok(MaterialStatus::Unclear),
            other => Err(format!(
                "неизвестный статус «{other}» (ожидается present, missing или unclear)"
            )),
        }
    }
}

/// Приоритет исправления. Порядок объявления задаёт сортировку:
/// Critical → High → Medium → Low.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Critical,
    High,
    Medium,
    #[default]
    Low,
}

impl Priority {
    /// Все приоритеты от самого важного к наименее важному.
    pub const ALL: [Priority; 4] = [
        Priority::Critical,
        Priority::High,
        Priority::Medium,
        Priority::Low,
    ];

    /// Подпись для интерфейса.
    pub fn label(self) -> &'static str {
        match self {
            Priority::Critical => "Критический",
            Priority::High => "Высокий",
            Priority::Medium => "Средний",
            Priority::Low => "Низкий",
        }
    }

    /// Значение для JSON и CLI.
    pub fn as_str(self) -> &'static str {
        match self {
            Priority::Critical => "critical",
            Priority::High => "high",
            Priority::Medium => "medium",
            Priority::Low => "low",
        }
    }

    /// Числовой ранг (0 — самый высокий приоритет).
    pub fn rank(self) -> u8 {
        match self {
            Priority::Critical => 0,
            Priority::High => 1,
            Priority::Medium => 2,
            Priority::Low => 3,
        }
    }
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Priority {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "critical" => Ok(Priority::Critical),
            "high" => Ok(Priority::High),
            "medium" => Ok(Priority::Medium),
            "low" => Ok(Priority::Low),
            other => Err(format!(
                "неизвестный приоритет «{other}» (ожидается critical, high, medium или low)"
            )),
        }
    }
}

/// Источник результата проверки конкретного пункта.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultSource {
    /// Детерминированная проверка (AI не использовался).
    Deterministic,
    /// Оценка получена от AI и прошла валидацию.
    Ai,
    /// AI вызывался, но его ответ не прошёл проверку — использован резерв.
    DeterministicFallback,
}

impl ResultSource {
    /// Подпись для интерфейса и отчётов.
    pub fn label(self) -> &'static str {
        match self {
            ResultSource::Deterministic => "детерминированная проверка",
            ResultSource::Ai => "AI-анализ (выбранный провайдер)",
            ResultSource::DeterministicFallback => "резервная детерминированная проверка",
        }
    }
}

/// Фактический режим, в котором получен отчёт.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisMode {
    /// Детерминированная проверка без обращения к AI.
    #[default]
    Deterministic,
    /// Анализ выполнен с помощью выбранного AI-провайдера.
    Ai,
    /// AI был запрошен, но недоступен или вернул некорректный ответ —
    /// использован детерминированный резервный режим.
    AiFallback,
}

impl AnalysisMode {
    /// Подпись режима для интерфейса и отчётов.
    /// Конкретный провайдер и модель хранятся в `mode_details`.
    pub fn label(self) -> &'static str {
        match self {
            AnalysisMode::Deterministic => "Детерминированный режим (без AI)",
            AnalysisMode::Ai => "AI-анализ",
            AnalysisMode::AiFallback => "Резервный детерминированный режим",
        }
    }

    /// Использован ли резервный режим.
    pub fn is_fallback(self) -> bool {
        matches!(self, AnalysisMode::AiFallback)
    }
}

/// Предпочтение пользователя/CLI по выбору режима анализа.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModePreference {
    /// Выбранный AI-провайдер, если настроен его ключ; иначе детерминированный режим.
    #[default]
    Auto,
    /// Всегда детерминированная проверка.
    Deterministic,
    /// Выбранный AI-провайдер; при недоступности — детерминированный резервный режим.
    Ai,
}

impl ModePreference {
    /// Все варианты в порядке отображения.
    pub const ALL: [ModePreference; 3] = [
        ModePreference::Auto,
        ModePreference::Deterministic,
        ModePreference::Ai,
    ];

    /// Подпись для интерфейса.
    pub fn label(self) -> &'static str {
        match self {
            ModePreference::Auto => "Авто (AI при наличии ключа)",
            ModePreference::Deterministic => "Только детерминированный",
            ModePreference::Ai => "AI-провайдер (с резервным режимом)",
        }
    }

    /// Краткое пояснение.
    pub fn description(self) -> &'static str {
        match self {
            ModePreference::Auto => {
                "Если API-ключ выбранного AI-провайдера задан, используется он; иначе — детерминированная проверка."
            }
            ModePreference::Deterministic => {
                "Без сетевых запросов: проверка по правилам и подтверждениям из материалов."
            }
            ModePreference::Ai => {
                "Выбранный AI-провайдер оценивает содержимое материалов; при ошибке или отсутствии ключа формируется отчёт в резервном режиме."
            }
        }
    }

    /// Значение для CLI.
    pub fn as_str(self) -> &'static str {
        match self {
            ModePreference::Auto => "auto",
            ModePreference::Deterministic => "deterministic",
            ModePreference::Ai => "ai",
        }
    }
}

impl fmt::Display for ModePreference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ModePreference {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(ModePreference::Auto),
            "deterministic" | "offline" => Ok(ModePreference::Deterministic),
            "ai" | "deepseek" => Ok(ModePreference::Ai),
            other => Err(format!(
                "неизвестный режим «{other}» (ожидается auto, deterministic или ai)"
            )),
        }
    }
}

/// Анализируемый проект: название, описание и материалы.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Название проекта.
    pub name: String,
    /// Необязательное краткое описание.
    #[serde(default)]
    pub description: String,
    /// Предоставленные материалы (документы).
    #[serde(default)]
    pub materials: Vec<ProjectMaterial>,
}

/// Материал проекта: имя (обычно имя файла) и текстовое содержимое.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMaterial {
    /// Имя материала, например `README.md`.
    pub name: String,
    /// Содержимое в UTF-8.
    pub content: String,
}

impl ProjectMaterial {
    /// Создать материал.
    pub fn new(name: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            content: content.into(),
        }
    }

    /// Тип материала, определённый по расширению имени.
    pub fn kind(&self) -> MaterialKind {
        MaterialKind::from_name(&self.name)
    }

    /// Количество символов содержимого.
    pub fn char_count(&self) -> usize {
        self.content.chars().count()
    }
}

/// Поддерживаемый вид материала (определяется по расширению).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MaterialKind {
    Markdown,
    Text,
    Json,
    Other,
}

impl MaterialKind {
    /// Определить вид материала по имени файла.
    pub fn from_name(name: &str) -> Self {
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let ext = base
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "md" | "markdown" => MaterialKind::Markdown,
            "txt" | "text" => MaterialKind::Text,
            "json" => MaterialKind::Json,
            _ => MaterialKind::Other,
        }
    }

    /// Значение для JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            MaterialKind::Markdown => "markdown",
            MaterialKind::Text => "text",
            MaterialKind::Json => "json",
            MaterialKind::Other => "other",
        }
    }
}

impl fmt::Display for MaterialKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Пункт чек-листа (определение требования).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChecklistItem {
    /// Уникальный идентификатор, например `project_goal`.
    pub id: String,
    /// Название пункта.
    pub title: String,
    /// Категория чек-листа.
    pub category: String,
    /// Описание требования.
    pub description: String,
    /// Обязателен ли пункт для передачи проекта.
    pub required: bool,
    /// Вес пункта в формуле готовности (по умолчанию 1.0).
    pub weight: f64,
    /// Приоритет исправления, если материал отсутствует или неполон.
    pub default_priority: Priority,
}

/// Обнаруженная проблема по пункту чек-листа.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    /// Описание проблемы.
    pub description: String,
    /// Возможные последствия для новой команды.
    pub impact: String,
}

/// Рекомендация по исправлению с приоритетом.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recommendation {
    /// Что нужно сделать.
    pub text: String,
    /// Приоритет исправления.
    pub priority: Priority,
}

/// Результат проверки одного пункта чек-листа.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisResult {
    /// Идентификатор пункта чек-листа.
    pub item_id: String,
    /// Название пункта.
    pub title: String,
    /// Категория пункта.
    pub category: String,
    /// Текст требования.
    pub requirement: String,
    /// Обязателен ли пункт.
    pub required: bool,
    /// Вес пункта в формуле готовности.
    pub weight: f64,
    /// Статус: present / missing / unclear.
    pub status: MaterialStatus,
    /// Причина, по которой выставлен статус.
    pub reason: String,
    /// Обнаруженная проблема; `None` для present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<Issue>,
    /// Рекомендация с приоритетом.
    pub recommendation: Recommendation,
    /// Итоговый приоритет исправления (для present — low).
    pub priority: Priority,
    /// Подтверждение вывода на основе содержимого материалов.
    pub evidence: Vec<String>,
    /// Источник результата.
    pub source: ResultSource,
}

/// Материал, подготовленный для передачи в AI (с учётом лимитов).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiMaterial {
    /// Имя материала.
    pub name: String,
    /// Вид материала.
    pub kind: MaterialKind,
    /// Содержимое (возможно, обрезанное по лимиту).
    pub content: String,
    /// Был ли материал обрезан.
    pub truncated: bool,
}

/// Требование чек-листа в виде, передаваемом AI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiChecklistRequirement {
    pub id: String,
    pub title: String,
    pub category: String,
    pub requirement: String,
    pub required: bool,
}

/// Входные данные AI-анализа. Содержимое материалов считается недоверенным.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiAnalysisInput {
    pub project_name: String,
    pub project_description: String,
    pub materials: Vec<AiMaterial>,
    pub checklist: Vec<AiChecklistRequirement>,
}

/// Оценка одного пункта чек-листа, полученная от AI.
///
/// Текстовые поля разбираются устойчиво: `null` в `reason`/`impact`/
/// `recommendation` превращается в пустую строку и затем отклоняется
/// валидацией Core только для этого пункта (остальные оценки сохраняются).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiItemAssessment {
    /// Идентификатор пункта чек-листа.
    #[serde(default, deserialize_with = "deserialize_lenient_string")]
    pub id: String,
    /// Статус.
    pub status: MaterialStatus,
    /// Причина выставления статуса.
    #[serde(default, deserialize_with = "deserialize_lenient_string")]
    pub reason: String,
    /// Обнаруженная проблема (необязательна для present).
    #[serde(default, deserialize_with = "deserialize_lenient_optional_string")]
    pub issue: Option<String>,
    /// Возможные последствия.
    #[serde(default, deserialize_with = "deserialize_lenient_string")]
    pub impact: String,
    /// Рекомендация.
    #[serde(default, deserialize_with = "deserialize_lenient_string")]
    pub recommendation: String,
    /// Приоритет исправления.
    pub priority: Priority,
    /// Подтверждение вывода (строка или массив строк).
    #[serde(default, deserialize_with = "deserialize_evidence")]
    pub evidence: Vec<String>,
}

/// Принимает строку; `null` и отсутствующее значение превращает в пустую
/// строку, а нестроковые значения — в их JSON-представление.
fn deserialize_lenient_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(serde_json::Value::Null) => String::new(),
        Some(serde_json::Value::String(text)) => text,
        Some(other) => other.to_string(),
    })
}

/// Принимает строку или `null`; пустая строка и `null` дают `None`.
fn deserialize_lenient_optional_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(text)) => {
            if text.trim().is_empty() {
                None
            } else {
                Some(text)
            }
        }
        Some(other) => Some(other.to_string()),
    })
}

/// JSON-ответ AI: список оценок по пунктам чек-листа.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiResponsePayload {
    pub items: Vec<AiItemAssessment>,
}

/// Ответ AI-провайдера вместе с метаданными модели.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiProviderResponse {
    pub provider: String,
    pub model: String,
    pub payload: AiResponsePayload,
}

/// Принимает `evidence` как массив строк, одну строку, `null` или массив с
/// `null`/нестроковыми элементами (модель может вернуть `"issue": null` или
/// `"evidence": [null]` — это не должно ломать разбор всего ответа).
fn deserialize_evidence<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(serde_json::Value::Null) => Vec::new(),
        Some(serde_json::Value::String(text)) => vec![text],
        Some(serde_json::Value::Array(items)) => items
            .into_iter()
            .filter_map(|item| match item {
                serde_json::Value::Null => None,
                serde_json::Value::String(text) => Some(text),
                other => Some(other.to_string()),
            })
            .collect(),
        Some(other) => vec![other.to_string()],
    })
}

/// Метаданные режима анализа: провайдер, модель, резервный режим, предупреждения.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ModeDetails {
    /// Имя AI-провайдера, если он использовался или вызывался.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// Модель AI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Был ли задействован резервный детерминированный режим.
    #[serde(default)]
    pub fallback_used: bool,
    /// Причина перехода в резервный режим.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_reason: Option<String>,
    /// Некритичные замечания (например, частично некорректный ответ AI).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Сводная статистика по статусам и приоритетам.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct StatusCounts {
    pub total: usize,
    pub present: usize,
    pub missing: usize,
    pub unclear: usize,
    pub critical: usize,
    pub high: usize,
    pub medium: usize,
    pub low: usize,
    pub required_total: usize,
    pub required_present: usize,
    pub required_missing: usize,
    pub required_unclear: usize,
}

/// Детализация расчёта готовности.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadinessBreakdown {
    /// Точное значение готовности в процентах (без округления).
    pub readiness_percent: f64,
    /// Сумма весов пунктов со статусом present.
    pub present_weight: f64,
    /// Сумма весов всех пунктов.
    pub total_weight: f64,
    /// Количество пунктов present.
    pub present_items: usize,
    /// Общее количество пунктов.
    pub total_items: usize,
    /// Описание формулы.
    pub formula: String,
    /// Дисклеймер.
    pub disclaimer: String,
}

/// Краткая рекомендация в итоговом списке отчёта.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecommendationSummary {
    pub item_id: String,
    pub title: String,
    pub priority: Priority,
    pub text: String,
}

/// Группа проблем по приоритету.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IssueGroup {
    pub priority: Priority,
    pub count: usize,
    pub item_ids: Vec<String>,
}

/// Вердикт по комплектности материалов.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportVerdict {
    pub title: String,
    pub summary: String,
}

/// Итоговый отчёт о готовности проекта к передаче.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisReport {
    /// Версия схемы отчёта.
    pub schema_version: String,
    /// Название проекта.
    pub project_name: String,
    /// Дата и время формирования (UTC, RFC 3339).
    pub generated_at: String,
    /// Фактический режим анализа.
    pub mode: AnalysisMode,
    /// Детали режима: провайдер, модель, резервный режим, предупреждения.
    pub mode_details: ModeDetails,
    /// Точный процент готовности (без округления).
    pub readiness_percent: f64,
    /// Детализация расчёта готовности.
    pub readiness: ReadinessBreakdown,
    /// Статистика по статусам и приоритетам.
    pub counts: StatusCounts,
    /// Вердикт.
    pub verdict: ReportVerdict,
    /// Результаты по пунктам (отсортированы по приоритету).
    pub results: Vec<AnalysisResult>,
    /// Рекомендации по невыполненным пунктам, отсортированные по приоритету.
    pub recommendations: Vec<RecommendationSummary>,
    /// Группировка проблем по приоритетам.
    pub issue_groups: Vec<IssueGroup>,
    /// Дисклеймер оценки.
    pub disclaimer: String,
    /// Результат проверки синтаксиса, сборки и компиляции (если запускалась).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_check: Option<crate::build_check::BuildCheckReport>,
}

impl AnalysisReport {
    /// Подпись режима анализа.
    pub fn mode_label(&self) -> &'static str {
        self.mode.label()
    }
}
