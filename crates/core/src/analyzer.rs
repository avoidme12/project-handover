//! Координатор анализа: валидация → детерминированная проверка →
//! (опционально) AI → валидация ответа AI → объединение → отчёт.
//!
//! Без AI (или при его недоступности) всегда формируется полноценный
//! детерминированный отчёт. Режим, в котором получен отчёт, явно
//! фиксируется в [`AnalysisReport::mode`] и [`ModeDetails`].

use crate::ai::AiProvider;
use crate::checker::{evaluate_project, validate_project, ValidationError};
use crate::checklist::checklist;
use crate::limits::{
    MAX_AI_EVIDENCE_CHARS, MAX_AI_FIELD_CHARS, MAX_AI_MATERIAL_CHARS, MAX_AI_TOTAL_CHARS,
    MAX_EVIDENCE_ITEMS,
};
use crate::models::{
    AiAnalysisInput, AiChecklistRequirement, AiItemAssessment, AiMaterial, AiResponsePayload,
    AnalysisMode, AnalysisReport, AnalysisResult, Issue, MaterialStatus, ModeDetails,
    ModePreference, Priority, Project, Recommendation, ResultSource,
};
use crate::report::build_report;
use std::collections::{HashMap, HashSet};

/// Параметры запуска анализа.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalysisOptions {
    /// Следует ли пытаться использовать AI-провайдера.
    pub use_ai: bool,
}

impl AnalysisOptions {
    /// Только детерминированная проверка.
    pub fn deterministic() -> Self {
        Self { use_ai: false }
    }

    /// Попытаться выполнить AI-анализ (с резервным детерминированным режимом).
    pub fn with_ai() -> Self {
        Self { use_ai: true }
    }

    /// Построить параметры по предпочтению режима.
    pub fn for_preference(preference: ModePreference) -> Self {
        Self {
            use_ai: preference != ModePreference::Deterministic,
        }
    }
}

/// Ошибка запуска анализа.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AnalysisError {
    /// Входные данные проекта не прошли валидацию. Ошибка прозрачна
    /// (`#[error(transparent)]`), чтобы список проблем не дублировался в
    /// цепочке вывода CLI.
    #[error(transparent)]
    InvalidProject(#[from] ValidationError),
}

/// Результат объединения ответа AI с детерминированным базовым результатом.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeOutcome {
    /// Итоговые результаты по пунктам (в порядке чек-листа).
    pub results: Vec<AnalysisResult>,
    /// Замечания о некорректных или отсутствующих пунктах ответа AI.
    pub warnings: Vec<String>,
    /// Количество пунктов, принятых от AI.
    pub ai_items: usize,
    /// Количество пунктов, для которых использован детерминированный резерв.
    pub fallback_items: usize,
}

/// Выполнить анализ проекта.
///
/// * `options.use_ai == false` — только детерминированная проверка
///   (`mode = Deterministic`), провайдер не вызывается.
/// * `options.use_ai == true` и передан `ai` — вызов AI; при ошибке или
///   полностью некорректном ответе формируется отчёт `AiFallback`, при
///   частично некорректном — `Ai` с предупреждениями и резервом по
///   проблемным пунктам.
/// * `options.use_ai == true` и `ai == None` — `AiFallback` с причиной
///   «AI-провайдер не настроен».
pub async fn analyze(
    project: &Project,
    options: AnalysisOptions,
    ai: Option<&dyn AiProvider>,
) -> Result<AnalysisReport, AnalysisError> {
    validate_project(project)?;
    let baseline_results = evaluate_project(project);

    if !options.use_ai {
        return Ok(build_report(
            &project.name,
            AnalysisMode::Deterministic,
            ModeDetails::default(),
            baseline_results,
        ));
    }

    let Some(provider) = ai else {
        let details = ModeDetails {
            fallback_used: true,
            fallback_reason: Some(
                "AI-провайдер не настроен: проверьте API-ключ выбранного провайдера (например, DEEPSEEK_API_KEY или OPENAI_API_KEY) и параметры подключения в настройках."
                    .to_string(),
            ),
            ..ModeDetails::default()
        };
        return Ok(build_fallback_report(
            &project.name,
            details,
            baseline_results,
        ));
    };

    let input = prepare_ai_input(project);
    match provider.assess(&input).await {
        Ok(response) => {
            let provider_name = if response.provider.trim().is_empty() {
                provider.provider_name().to_string()
            } else {
                response.provider.clone()
            };
            let model_name = if response.model.trim().is_empty() {
                provider.model_name().to_string()
            } else {
                response.model.clone()
            };

            let outcome = merge_ai_response(&baseline_results, response.payload);
            if outcome.ai_items == 0 {
                let details = ModeDetails {
                    provider: Some(provider_name),
                    model: Some(model_name),
                    fallback_used: true,
                    fallback_reason: Some(
                        "Ответ AI не прошёл проверку ни по одному пункту; использованы детерминированные результаты."
                            .to_string(),
                    ),
                    warnings: outcome.warnings,
                };
                let results = baseline_results.into_iter().map(mark_fallback).collect();
                return Ok(build_report(
                    &project.name,
                    AnalysisMode::AiFallback,
                    details,
                    results,
                ));
            }

            let fallback_items = outcome.fallback_items;
            let details = ModeDetails {
                provider: Some(provider_name),
                model: Some(model_name),
                fallback_used: fallback_items > 0,
                fallback_reason: if fallback_items > 0 {
                    Some(format!(
                        "Для {fallback_items} пунктов ответ AI не прошёл проверку — использован детерминированный результат."
                    ))
                } else {
                    None
                },
                warnings: outcome.warnings,
            };
            Ok(build_report(
                &project.name,
                AnalysisMode::Ai,
                details,
                outcome.results,
            ))
        }
        Err(error) => {
            let details = ModeDetails {
                provider: Some(provider.provider_name().to_string()),
                model: Some(provider.model_name().to_string()),
                fallback_used: true,
                fallback_reason: Some(format!(
                    "AI-анализ недоступен: {error}. Использован детерминированный резервный режим."
                )),
                warnings: Vec::new(),
            };
            Ok(build_fallback_report(
                &project.name,
                details,
                baseline_results,
            ))
        }
    }
}

fn mark_fallback(mut result: AnalysisResult) -> AnalysisResult {
    result.source = ResultSource::DeterministicFallback;
    result
}

fn build_fallback_report(
    project_name: &str,
    details: ModeDetails,
    baseline_results: Vec<AnalysisResult>,
) -> AnalysisReport {
    let results = baseline_results.into_iter().map(mark_fallback).collect();
    build_report(project_name, AnalysisMode::AiFallback, details, results)
}

/// Подготовить данные проекта для AI-анализа с учётом лимитов контекста.
///
/// Содержимое материалов не изменяется по смыслу (кроме обрезки по лимиту)
/// и передаётся как данные: защита от prompt injection обеспечивается
/// системным промптом и валидацией ответа в [`merge_ai_response`].
pub fn prepare_ai_input(project: &Project) -> AiAnalysisInput {
    let mut remaining = MAX_AI_TOTAL_CHARS;
    let mut materials: Vec<AiMaterial> = Vec::with_capacity(project.materials.len());

    for material in &project.materials {
        let limit = remaining.min(MAX_AI_MATERIAL_CHARS);
        let char_count = material.content.chars().count();
        let take = char_count.min(limit);
        let mut content: String = material.content.chars().take(take).collect();
        let truncated = take < char_count;
        if truncated {
            if take == 0 {
                content
                    .push_str("[... содержимое не передано: исчерпан общий лимит контекста ...]");
            } else {
                content.push_str("\n[... текст обрезан по лимиту ...]");
            }
        }
        remaining = remaining.saturating_sub(take);
        materials.push(AiMaterial {
            name: truncate_chars(material.name.trim(), 200),
            kind: material.kind(),
            content,
            truncated,
        });
    }

    let checklist_items = checklist()
        .iter()
        .map(|item| AiChecklistRequirement {
            id: item.id.clone(),
            title: item.title.clone(),
            category: item.category.clone(),
            requirement: item.description.clone(),
            required: item.required,
        })
        .collect();

    AiAnalysisInput {
        project_name: truncate_chars(project.name.trim(), 200),
        project_description: truncate_chars(project.description.trim(), 2_000),
        materials,
        checklist: checklist_items,
    }
}

/// Объединить ответ AI с детерминированным базовым результатом.
///
/// Оценка AI принимается для пункта только при выполнении контракта:
/// известный `id`, непустая `reason`, хотя бы одно непустое подтверждение
/// `evidence`, а для `missing`/`unclear` — также непустые `impact` и
/// `recommendation`. Для `present` пустые `impact`/`recommendation`
/// (например, `null` в ответе модели) заполняются нейтральными значениями
/// по умолчанию, приоритет приводится к `low`, а проблема не сохраняется.
/// Дубликаты и неизвестные `id` игнорируются с предупреждением. Все
/// текстовые поля нормализуются и ограничиваются по длине.
pub fn merge_ai_response(baseline: &[AnalysisResult], payload: AiResponsePayload) -> MergeOutcome {
    let known_ids: HashSet<&str> = baseline.iter().map(|item| item.item_id.as_str()).collect();
    let mut by_id: HashMap<String, AiItemAssessment> = HashMap::new();
    let mut warnings: Vec<String> = Vec::new();

    for mut assessment in payload.items {
        let id = assessment.id.trim().to_string();
        if id.is_empty() {
            warnings.push(
                "AI вернул оценку без идентификатора пункта — запись проигнорирована.".to_string(),
            );
            continue;
        }
        if !known_ids.contains(id.as_str()) {
            warnings.push(format!(
                "AI вернул неизвестный идентификатор пункта «{}» — запись проигнорирована.",
                truncate_chars(&id, 60)
            ));
            continue;
        }
        if by_id.contains_key(&id) {
            warnings.push(format!(
                "AI вернул пункт «{id}» несколько раз — использована первая оценка."
            ));
            continue;
        }
        assessment.id = id.clone();
        by_id.insert(id, assessment);
    }

    let mut results: Vec<AnalysisResult> = Vec::with_capacity(baseline.len());
    let mut ai_items = 0usize;
    let mut fallback_items = 0usize;

    for base in baseline {
        let Some(assessment) = by_id.get(&base.item_id) else {
            warnings.push(format!(
                "AI не вернул оценку для пункта «{}» — использован детерминированный результат.",
                base.title
            ));
            fallback_items += 1;
            results.push(mark_fallback(base.clone()));
            continue;
        };

        let problems = validate_assessment(assessment);
        if !problems.is_empty() {
            warnings.push(format!(
                "Ответ AI для пункта «{}» не прошёл проверку ({}); использован детерминированный результат.",
                base.title,
                problems.join(", ")
            ));
            fallback_items += 1;
            results.push(mark_fallback(base.clone()));
            continue;
        }

        let status = assessment.status;
        let priority = if status == MaterialStatus::Present {
            Priority::Low
        } else {
            assessment.priority
        };
        let reason = clean_text(&assessment.reason, MAX_AI_FIELD_CHARS);
        let impact = if assessment.impact.trim().is_empty() {
            "Рисков не обнаружено.".to_string()
        } else {
            clean_text(&assessment.impact, MAX_AI_FIELD_CHARS)
        };
        let recommendation_text = if assessment.recommendation.trim().is_empty() {
            "Сведения подтверждены. Поддерживайте их в актуальном состоянии при изменениях проекта."
                .to_string()
        } else {
            clean_text(&assessment.recommendation, MAX_AI_FIELD_CHARS)
        };
        let issue = if status == MaterialStatus::Present {
            None
        } else {
            let description = assessment
                .issue
                .as_deref()
                .map(|text| clean_text(text, MAX_AI_FIELD_CHARS))
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| {
                    format!("Обнаружена проблема по пункту «{}»: {reason}", base.title)
                });
            Some(Issue {
                description,
                impact: impact.clone(),
            })
        };
        let evidence: Vec<String> = assessment
            .evidence
            .iter()
            .map(|item| clean_text(item, MAX_AI_EVIDENCE_CHARS))
            .filter(|item| !item.is_empty())
            .take(MAX_EVIDENCE_ITEMS)
            .collect();

        results.push(AnalysisResult {
            item_id: base.item_id.clone(),
            title: base.title.clone(),
            category: base.category.clone(),
            requirement: base.requirement.clone(),
            required: base.required,
            weight: base.weight,
            status,
            reason,
            issue,
            recommendation: Recommendation {
                text: recommendation_text,
                priority,
            },
            priority,
            evidence,
            source: ResultSource::Ai,
        });
        ai_items += 1;
    }

    MergeOutcome {
        results,
        warnings,
        ai_items,
        fallback_items,
    }
}

fn validate_assessment(assessment: &AiItemAssessment) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    if assessment.reason.trim().is_empty() {
        problems.push("пустая причина (reason)".to_string());
    }
    // Для present отсутствие последствий и рекомендаций допустимо: модель
    // часто возвращает для них null («рисков нет»). Для проблемных статусов
    // оба поля обязательны.
    if assessment.status != MaterialStatus::Present {
        if assessment.impact.trim().is_empty() {
            problems.push("пустые последствия (impact)".to_string());
        }
        if assessment.recommendation.trim().is_empty() {
            problems.push("пустая рекомендация (recommendation)".to_string());
        }
    }
    if !assessment
        .evidence
        .iter()
        .any(|item| !item.trim().is_empty())
    {
        problems.push("отсутствует подтверждение (evidence)".to_string());
    }
    problems
}

fn clean_text(text: &str, max_chars: usize) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate_chars(&normalized, max_chars)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let mut out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    out
}
