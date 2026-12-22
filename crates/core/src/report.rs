//! Формирование и экспорт отчёта Handover AI.
//!
//! Здесь живут подсчёт статистики, расчёт готовности, сортировка и
//! группировка проблем, формирование рекомендаций и рендеринг отчёта
//! в JSON, Markdown и TXT. CLI и Desktop используют эти функции напрямую,
//! поэтому результаты и экспорт всегда идентичны.

use crate::build_check::{BuildCheckReport, BuildCheckStatus};
use crate::markdown::{render_inline_html, render_markdown_html};
use crate::models::{
    AnalysisMode, AnalysisReport, AnalysisResult, IssueGroup, MaterialStatus, ModeDetails,
    Priority, ReadinessBreakdown, RecommendationSummary, ReportVerdict, StatusCounts,
    READINESS_DISCLAIMER, REPORT_SCHEMA_VERSION,
};
use std::fmt::Write as _;

/// Подсчитать статистику по результатам проверки.
pub fn count_results(results: &[AnalysisResult]) -> StatusCounts {
    let mut counts = StatusCounts {
        total: results.len(),
        ..StatusCounts::default()
    };
    for result in results {
        match result.status {
            MaterialStatus::Present => counts.present += 1,
            MaterialStatus::Missing => counts.missing += 1,
            MaterialStatus::Unclear => counts.unclear += 1,
        }
        match result.priority {
            Priority::Critical => counts.critical += 1,
            Priority::High => counts.high += 1,
            Priority::Medium => counts.medium += 1,
            Priority::Low => counts.low += 1,
        }
        if result.required {
            counts.required_total += 1;
            match result.status {
                MaterialStatus::Present => counts.required_present += 1,
                MaterialStatus::Missing => counts.required_missing += 1,
                MaterialStatus::Unclear => counts.required_unclear += 1,
            }
        }
    }
    counts
}

/// Сформировать итоговый отчёт из результатов проверки.
///
/// Результаты сортируются по приоритету (Critical → Low), внутри одного
/// приоритета проблемы идут раньше выполненных пунктов, сохраняя исходный
/// порядок чек-листа. Готовность считается по формуле
/// `Σ весов present / Σ весов всех пунктов × 100%` без округления.
pub fn build_report(
    project_name: &str,
    mode: AnalysisMode,
    mode_details: ModeDetails,
    results: Vec<AnalysisResult>,
) -> AnalysisReport {
    let mut indexed: Vec<(usize, AnalysisResult)> = results.into_iter().enumerate().collect();
    indexed.sort_by_key(|(index, result)| {
        (
            result.priority.rank(),
            if result.status == MaterialStatus::Present {
                1u8
            } else {
                0u8
            },
            *index,
        )
    });
    let results: Vec<AnalysisResult> = indexed.into_iter().map(|(_, result)| result).collect();

    let counts = count_results(&results);
    let raw_present_weight: f64 = results
        .iter()
        .filter(|result| result.status == MaterialStatus::Present)
        .map(|result| result.weight)
        .sum();
    // Сумма f64 по пустому итератору в Rust равна -0.0; нормализуем к +0.0,
    // чтобы в JSON и интерфейсе никогда не появлялось «-0%».
    let present_weight = if raw_present_weight == 0.0 {
        0.0
    } else {
        raw_present_weight
    };
    let total_weight: f64 = results.iter().map(|result| result.weight).sum();
    let readiness_percent = if total_weight > 0.0 && present_weight > 0.0 {
        present_weight / total_weight * 100.0
    } else {
        0.0
    };

    let readiness = ReadinessBreakdown {
        readiness_percent,
        present_weight,
        total_weight,
        present_items: counts.present,
        total_items: counts.total,
        formula: "Readiness = сумма весов пунктов со статусом present / сумма весов всех пунктов × 100%. Статусы missing и unclear не засчитываются. Вес каждого пункта по умолчанию равен 1, поэтому формула совпадает с долей пунктов present; веса можно настроить в определениях чек-листа.".to_string(),
        disclaimer: READINESS_DISCLAIMER.to_string(),
    };

    let verdict = build_verdict(&counts, readiness_percent);
    let recommendations: Vec<RecommendationSummary> = results
        .iter()
        .filter(|result| result.status != MaterialStatus::Present)
        .map(|result| RecommendationSummary {
            item_id: result.item_id.clone(),
            title: result.title.clone(),
            priority: result.priority,
            text: result.recommendation.text.clone(),
        })
        .collect();
    let issue_groups = build_issue_groups(&results);

    AnalysisReport {
        schema_version: REPORT_SCHEMA_VERSION.to_string(),
        project_name: project_name.to_string(),
        generated_at: crate::now_rfc3339(),
        mode,
        mode_details,
        readiness_percent,
        readiness,
        counts,
        verdict,
        results,
        recommendations,
        issue_groups,
        disclaimer: READINESS_DISCLAIMER.to_string(),
        build_check: None,
    }
}

fn build_verdict(counts: &StatusCounts, readiness_percent: f64) -> ReportVerdict {
    if counts.total == 0 {
        return ReportVerdict {
            title: "Нет данных".to_string(),
            summary: "Чек-лист пуст — оценивать нечего.".to_string(),
        };
    }
    if counts.present == counts.total {
        return ReportVerdict {
            title: "Комплект готов к передаче".to_string(),
            summary: format!(
                "Все {} пунктов чек-листа подтверждены материалами. Оценка отражает комплектность передаваемых материалов.",
                counts.total
            ),
        };
    }
    if counts.missing == 0 {
        return ReportVerdict {
            title: "Нужны уточнения".to_string(),
            summary: format!(
                "Подтверждено {} из {} пунктов. Требуют уточнения: {}. Критических проблем: {}.",
                counts.present, counts.total, counts.unclear, counts.critical
            ),
        };
    }
    let title = if readiness_percent >= 50.0 {
        "Нужна доработка"
    } else {
        "Требуется существенная доработка"
    };
    ReportVerdict {
        title: title.to_string(),
        summary: format!(
            "Подтверждено {} из {} пунктов. Отсутствует: {}, требует уточнения: {}. Критических проблем: {}.",
            counts.present, counts.total, counts.missing, counts.unclear, counts.critical
        ),
    }
}

fn build_issue_groups(results: &[AnalysisResult]) -> Vec<IssueGroup> {
    let mut groups: Vec<IssueGroup> = Vec::new();
    for priority in Priority::ALL {
        let item_ids: Vec<String> = results
            .iter()
            .filter(|result| {
                result.priority == priority && result.status != MaterialStatus::Present
            })
            .map(|result| result.item_id.clone())
            .collect();
        if !item_ids.is_empty() {
            groups.push(IssueGroup {
                priority,
                count: item_ids.len(),
                item_ids,
            });
        }
    }
    groups
}

/// Форматирование процента для отображения.
///
/// В отчёте и JSON хранится точное значение `f64`; функция лишь
/// представляет его с точностью до двух знаков без лишних нулей.
pub fn format_percent(percent: f64) -> String {
    let value = if percent.is_finite() {
        percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let mut text = format!("{value:.2}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    format!("{text}%")
}

/// Форматирование веса (без лишних нулей).
pub fn format_weight(weight: f64) -> String {
    if weight.fract().abs() < 1e-9 {
        format!("{weight:.0}")
    } else {
        let mut text = format!("{weight:.2}");
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
        text
    }
}

/// Сериализовать отчёт в JSON (pretty).
pub fn render_json(report: &AnalysisReport) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(report)
}

fn build_status_class(status: BuildCheckStatus) -> &'static str {
    match status {
        BuildCheckStatus::Passed => "ok",
        BuildCheckStatus::Failed => "bad",
        BuildCheckStatus::Incomplete => "warn",
        BuildCheckStatus::Skipped => "neutral",
    }
}

fn build_check_markdown_section(report: &BuildCheckReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "## Проверка синтаксиса, сборки и компиляции\n");
    let _ = writeln!(out, "- **Статус:** {}", report.status.label());
    let _ = writeln!(out, "- **Тип проекта:** {}", report.project_kind);
    let _ = writeln!(out, "- **Итог:** {}", report.summary);
    let _ = writeln!(out, "- **Длительность:** {} мс", report.duration_ms);
    if report.checks.is_empty() {
        let _ = writeln!(out);
        return out;
    }
    let _ = writeln!(out, "\n### Проверки\n");
    for check in &report.checks {
        let _ = writeln!(
            out,
            "#### {} — {} ({})\n",
            check.name,
            check.status.label(),
            check.kind.label()
        );
        let _ = writeln!(out, "- Команда: `{}`", check.command);
        if let Some(exit_code) = check.exit_code {
            let _ = writeln!(out, "- Код выхода: {exit_code}");
        }
        let _ = writeln!(out, "- Длительность: {} мс", check.duration_ms);
        if let Some(note) = &check.note {
            let _ = writeln!(out, "- Примечание: {note}");
        }
        if !check.output.trim().is_empty() {
            let _ = writeln!(out, "\n```text\n{}\n```\n", check.output);
        } else {
            let _ = writeln!(out);
        }
    }
    out
}

fn build_check_text_section(report: &BuildCheckReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "ПРОВЕРКА СИНТАКСИСА, СБОРКИ И КОМПИЛЯЦИИ:");
    let _ = writeln!(out, "  Статус: {}", report.status.label());
    let _ = writeln!(out, "  Тип проекта: {}", report.project_kind);
    let _ = writeln!(out, "  Итог: {}", report.summary);
    let _ = writeln!(out, "  Длительность: {} мс", report.duration_ms);
    for check in &report.checks {
        let _ = writeln!(
            out,
            "  • [{}] {} ({}) — {} мс",
            check.status.label(),
            check.name,
            check.kind.label(),
            check.duration_ms
        );
        let _ = writeln!(out, "    Команда: {}", check.command);
        if let Some(exit_code) = check.exit_code {
            let _ = writeln!(out, "    Код выхода: {exit_code}");
        }
        if let Some(note) = &check.note {
            let _ = writeln!(out, "    Примечание: {note}");
        }
        if !check.output.trim().is_empty() {
            for line in check.output.lines().take(40) {
                let _ = writeln!(out, "    | {line}");
            }
            if check.output.lines().count() > 40 {
                let _ = writeln!(out, "    | … (вывод сокращён)");
            }
        }
    }
    let _ = writeln!(out);
    out
}

/// Текстовое представление результата проверки сборки (для `handover verify`).
pub fn render_build_check_text(report: &BuildCheckReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "HANDOVER AI — ПРОВЕРКА СИНТАКСИСА, СБОРКИ И КОМПИЛЯЦИИ"
    );
    let _ = writeln!(
        out,
        "======================================================"
    );
    if let Some(directory) = &report.directory {
        let _ = writeln!(out, "Каталог: {directory}");
    }
    let _ = write!(out, "{}", build_check_text_section(report));
    out
}

fn build_check_html_section(report: &BuildCheckReport) -> String {
    let status_class = build_status_class(report.status);
    let section_class = match report.status {
        BuildCheckStatus::Failed => " failed",
        BuildCheckStatus::Incomplete => " incomplete",
        BuildCheckStatus::Passed | BuildCheckStatus::Skipped => "",
    };
    let mut out = String::new();
    let _ = writeln!(
        out,
        "<section class=\"build-check{section_class}\">\n<h2>Проверка синтаксиса, сборки и компиляции</h2>\n<div class=\"build-head\"><span class=\"badge {status_class}\">{}</span><span class=\"muted\">{} · {} мс</span></div>\n<p class=\"build-summary{}\">{}</p>",
        report.status.label(),
        escape_html(&report.project_kind),
        report.duration_ms,
        if report.status == BuildCheckStatus::Failed { " failed" } else { "" },
        escape_html(&report.summary)
    );
    for check in &report.checks {
        let open = if check.status == BuildCheckStatus::Failed {
            " open"
        } else {
            ""
        };
        let check_class = build_status_class(check.status);
        let _ = writeln!(
            out,
            "<details class=\"build-item\"{open}>\n<summary><span class=\"build-name\">{}</span><span class=\"badge neutral\">{}</span><span class=\"badge {}\">{}</span></summary>\n<div class=\"build-body\">",
            escape_html(&check.name),
            escape_html(check.kind.label()),
            check_class,
            check.status.label()
        );
        let exit_note = check
            .exit_code
            .map(|code| format!(" · код выхода: {code}"))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "<p class=\"build-meta\">Команда: <code>{}</code>{} · {} мс</p>",
            escape_html(&check.command),
            escape_html(&exit_note),
            check.duration_ms
        );
        if let Some(note) = &check.note {
            let _ = writeln!(out, "<p class=\"build-meta\">{}</p>", escape_html(note));
        }
        if !check.output.trim().is_empty() {
            let _ = writeln!(out, "<pre>{}</pre>", escape_html(&check.output));
        }
        out.push_str("</div>\n</details>\n");
    }
    out.push_str("</section>\n");
    out
}

/// Отрендерить отчёт в Markdown.
pub fn render_markdown(report: &AnalysisReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Handover AI — отчёт о готовности к передаче\n");
    let _ = writeln!(out, "- **Проект:** {}", report.project_name);
    let _ = writeln!(out, "- **Дата анализа:** {}", report.generated_at);
    let _ = writeln!(out, "- **Режим анализа:** {}", report.mode.label());
    if let Some(provider) = &report.mode_details.provider {
        let _ = writeln!(out, "- **AI-провайдер:** {provider}");
    }
    if let Some(model) = &report.mode_details.model {
        let _ = writeln!(out, "- **Модель:** {model}");
    }
    if report.mode_details.fallback_used {
        let reason = report
            .mode_details
            .fallback_reason
            .as_deref()
            .unwrap_or("причина не указана");
        let _ = writeln!(out, "- **Резервный режим:** да — {reason}");
    }
    let _ = writeln!(
        out,
        "- **Готовность материалов:** {} (пунктов present: {} из {}; вес: {} из {})",
        format_percent(report.readiness_percent),
        report.counts.present,
        report.counts.total,
        format_weight(report.readiness.present_weight),
        format_weight(report.readiness.total_weight)
    );
    let _ = writeln!(out, "\n> {}\n", report.disclaimer);
    let _ = writeln!(
        out,
        "## Вердикт\n\n**{}.** {}\n",
        report.verdict.title, report.verdict.summary
    );

    if !report.mode_details.warnings.is_empty() {
        let _ = writeln!(out, "## Замечания к ответу AI\n");
        for warning in &report.mode_details.warnings {
            let _ = writeln!(out, "- {warning}");
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "## Статистика\n");
    let _ = writeln!(out, "| Показатель | Значение |\n|---|---|");
    let _ = writeln!(out, "| Всего пунктов | {} |", report.counts.total);
    let _ = writeln!(
        out,
        "| Присутствует (present) | {} |",
        report.counts.present
    );
    let _ = writeln!(out, "| Отсутствует (missing) | {} |", report.counts.missing);
    let _ = writeln!(
        out,
        "| Требует уточнения (unclear) | {} |",
        report.counts.unclear
    );
    let _ = writeln!(
        out,
        "| Критический приоритет | {} |",
        report.counts.critical
    );
    let _ = writeln!(out, "| Высокий приоритет | {} |", report.counts.high);
    let _ = writeln!(out, "| Средний приоритет | {} |", report.counts.medium);
    let _ = writeln!(out, "| Низкий приоритет | {} |", report.counts.low);
    let _ = writeln!(
        out,
        "| Обязательных пунктов подтверждено | {} из {} |",
        report.counts.required_present, report.counts.required_total
    );
    let _ = writeln!(out);

    if let Some(build_check) = &report.build_check {
        let _ = write!(out, "{}", build_check_markdown_section(build_check));
    }

    if !report.issue_groups.is_empty() {
        let _ = writeln!(out, "## Группы проблем по приоритету\n");
        for group in &report.issue_groups {
            let _ = writeln!(
                out,
                "- **{}** — {}: {}",
                group.priority.label(),
                group.count,
                group.item_ids.join(", ")
            );
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "## Рекомендации по приоритету\n");
    if report.recommendations.is_empty() {
        let _ = writeln!(
            out,
            "Все пункты чек-листа подтверждены — обязательных рекомендаций нет.\n"
        );
    } else {
        for (index, recommendation) in report.recommendations.iter().enumerate() {
            let _ = writeln!(
                out,
                "{}. **[{}] {}** (`{}`) — {}",
                index + 1,
                recommendation.priority.label(),
                recommendation.title,
                recommendation.item_id,
                recommendation.text
            );
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "## Проверка требований\n");
    for (index, result) in report.results.iter().enumerate() {
        let _ = writeln!(
            out,
            "### {}. {} — {}\n",
            index + 1,
            result.title,
            result.status.label()
        );
        let _ = writeln!(out, "- **ID:** `{}`", result.item_id);
        let _ = writeln!(
            out,
            "- **Статус:** {} (`{}`)",
            result.status.label(),
            result.status.as_str()
        );
        let _ = writeln!(out, "- **Приоритет:** {}", result.priority.label());
        let _ = writeln!(
            out,
            "- **Обязателен:** {}",
            if result.required { "да" } else { "нет" }
        );
        let _ = writeln!(out, "- **Источник:** {}", result.source.label());
        let _ = writeln!(out, "- **Требование:** {}", result.requirement);
        let _ = writeln!(out, "- **Причина:** {}", result.reason);
        match &result.issue {
            Some(issue) => {
                let _ = writeln!(out, "- **Обнаруженная проблема:** {}", issue.description);
                let _ = writeln!(out, "- **Последствия:** {}", issue.impact);
            }
            None => {
                let _ = writeln!(out, "- **Обнаруженная проблема:** не обнаружена");
                let _ = writeln!(out, "- **Последствия:** рисков не обнаружено");
            }
        }
        let _ = writeln!(out, "- **Рекомендация:** {}", result.recommendation.text);
        let _ = writeln!(out, "- **Подтверждение:**");
        if result.evidence.is_empty() {
            let _ = writeln!(out, "  - —");
        } else {
            for evidence in &result.evidence {
                let _ = writeln!(out, "  - {}", evidence.replace('\n', " "));
            }
        }
        let _ = writeln!(out);
    }
    out
}

/// Отрендерить отчёт в текстовом виде (для терминала и TXT-экспорта).
pub fn render_text(report: &AnalysisReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "HANDOVER AI — ОТЧЁТ О ГОТОВНОСТИ К ПЕРЕДАЧЕ");
    let _ = writeln!(out, "==========================================");
    let _ = writeln!(out, "Проект: {}", report.project_name);
    let _ = writeln!(out, "Дата анализа: {}", report.generated_at);
    let _ = writeln!(out, "Режим анализа: {}", report.mode.label());
    if let Some(provider) = &report.mode_details.provider {
        let _ = writeln!(out, "AI-провайдер: {provider}");
    }
    if let Some(model) = &report.mode_details.model {
        let _ = writeln!(out, "Модель: {model}");
    }
    if report.mode_details.fallback_used {
        let _ = writeln!(
            out,
            "Резервный режим: да — {}",
            report
                .mode_details
                .fallback_reason
                .as_deref()
                .unwrap_or("причина не указана")
        );
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "ГОТОВНОСТЬ: {} (пунктов present: {} из {}; вес: {} из {})",
        format_percent(report.readiness_percent),
        report.counts.present,
        report.counts.total,
        format_weight(report.readiness.present_weight),
        format_weight(report.readiness.total_weight)
    );
    let _ = writeln!(out, "Формула: {}", report.readiness.formula);
    let _ = writeln!(out, "Дисклеймер: {}", report.disclaimer);
    let _ = writeln!(out);
    let _ = writeln!(out, "ВЕРДИКТ: {}", report.verdict.title);
    let _ = writeln!(out, "{}", report.verdict.summary);
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "СТАТИСТИКА: present={} missing={} unclear={} | critical={} high={} medium={} low={} | обязательно подтверждено {} из {}",
        report.counts.present,
        report.counts.missing,
        report.counts.unclear,
        report.counts.critical,
        report.counts.high,
        report.counts.medium,
        report.counts.low,
        report.counts.required_present,
        report.counts.required_total
    );
    let _ = writeln!(out);

    if let Some(build_check) = &report.build_check {
        let _ = write!(out, "{}", build_check_text_section(build_check));
    }

    if !report.mode_details.warnings.is_empty() {
        let _ = writeln!(out, "ЗАМЕЧАНИЯ К ОТВЕТУ AI:");
        for warning in &report.mode_details.warnings {
            let _ = writeln!(out, "  • {warning}");
        }
        let _ = writeln!(out);
    }

    if !report.issue_groups.is_empty() {
        let _ = writeln!(out, "ГРУППЫ ПРОБЛЕМ ПО ПРИОРИТЕТУ:");
        for group in &report.issue_groups {
            let _ = writeln!(
                out,
                "  {} — {}: {}",
                group.priority.label(),
                group.count,
                group.item_ids.join(", ")
            );
        }
        let _ = writeln!(out);
    }

    if !report.recommendations.is_empty() {
        let _ = writeln!(out, "РЕКОМЕНДАЦИИ ПО ПРИОРИТЕТУ:");
        for (index, recommendation) in report.recommendations.iter().enumerate() {
            let _ = writeln!(
                out,
                "  {}. [{}] {} — {}",
                index + 1,
                recommendation.priority.label(),
                recommendation.title,
                recommendation.text
            );
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "ПРОВЕРКА ТРЕБОВАНИЙ:");
    for (index, result) in report.results.iter().enumerate() {
        let _ = writeln!(
            out,
            "\n[{}] {} — {} ({}) | Приоритет: {} | Источник: {}",
            index + 1,
            result.title,
            result.status.label(),
            result.status.as_str(),
            result.priority.label(),
            result.source.label()
        );
        let _ = writeln!(out, "    ID: {}", result.item_id);
        let _ = writeln!(out, "    Требование: {}", result.requirement);
        let _ = writeln!(out, "    Причина: {}", result.reason);
        match &result.issue {
            Some(issue) => {
                let _ = writeln!(out, "    Обнаруженная проблема: {}", issue.description);
                let _ = writeln!(out, "    Последствия: {}", issue.impact);
            }
            None => {
                let _ = writeln!(out, "    Обнаруженная проблема: не обнаружена");
                let _ = writeln!(out, "    Последствия: рисков не обнаружено");
            }
        }
        let _ = writeln!(out, "    Рекомендация: {}", result.recommendation.text);
        if result.evidence.is_empty() {
            let _ = writeln!(out, "    Подтверждение: —");
        } else {
            let _ = writeln!(out, "    Подтверждение:");
            for evidence in &result.evidence {
                let _ = writeln!(out, "      • {}", evidence.replace('\n', " "));
            }
        }
    }
    out
}

const HTML_STYLE: &str = r#"
:root { color-scheme: dark; --bg:#080808; --panel:#121212; --surface:#1c1c1c; --text:#eeeeee; --muted:#8f8f8f; --border:#303030; --ok:#7ee787; --bad:#ff7b72; --warn:#e3b341; }
* { box-sizing: border-box; }
body { margin:0; background:var(--bg); color:var(--text); font: 15px/1.55 -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif; }
.page { max-width: 1080px; margin: 0 auto; padding: 40px 24px 64px; }
.top { border-bottom: 1px solid var(--border); padding-bottom: 20px; margin-bottom: 24px; }
.brand { font-size: 12px; letter-spacing: .18em; font-weight: 700; color: var(--muted); }
h1 { font-size: 34px; margin: 10px 0 6px; font-weight: 650; }
h2 { font-size: 20px; margin: 28px 0 12px; }
.meta { color: var(--muted); margin: 0; font-size: 13px; }
.banner { background: var(--panel); border: 1px solid var(--border); border-left: 3px solid var(--warn); padding: 12px 16px; border-radius: 6px; margin-top: 16px; font-size: 13px; }
.hero { display: flex; gap: 28px; align-items: center; background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 24px; }
.ring { --p: 0; width: 150px; height: 150px; flex: 0 0 150px; border-radius: 50%; background: conic-gradient(var(--text) calc(var(--p) * 1%), var(--surface) 0); display: grid; place-items: center; }
.ring-inner { width: 118px; height: 118px; border-radius: 50%; background: var(--panel); display: grid; place-items: center; align-content: center; }
.ring-inner strong { font-size: 28px; line-height: 1; }
.ring-inner span { font-size: 10.5px; color: var(--muted); margin-top: 5px; text-transform: uppercase; letter-spacing: .08em; }
.verdict h2 { margin: 0 0 6px; font-size: 26px; }
.verdict p { margin: 0 0 6px; }
.muted { color: var(--muted); font-size: 12.5px; }
.disclaimer { color: var(--muted); font-size: 12.5px; margin: 12px 2px 0; }
.stats { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; margin-top: 16px; }
.stat { background: var(--panel); border: 1px solid var(--border); border-radius: 8px; padding: 16px; }
.stat b { display: block; font-size: 32px; line-height: 1; margin-bottom: 6px; }
.stat span { color: var(--muted); font-size: 12.5px; }
.recs { margin: 0; padding: 0; list-style: none; display: grid; gap: 8px; counter-reset: rec; }
.recs li { background: var(--panel); border: 1px solid var(--border); border-radius: 8px; padding: 12px 14px; }
.item { background: var(--panel); border: 1px solid var(--border); border-radius: 8px; margin-bottom: 10px; overflow: hidden; }
.item summary { cursor: pointer; display: flex; flex-wrap: wrap; gap: 8px 12px; align-items: center; padding: 14px 16px; list-style: none; }
.item summary::-webkit-details-marker { display: none; }
.item summary::before { content: "▸"; color: var(--muted); font-size: 11px; }
.item[open] summary::before { content: "▾"; }
.item .title { font-weight: 600; margin-right: auto; }
.badge { display: inline-block; border: 1px solid var(--border); border-radius: 999px; padding: 2px 9px; font-size: 11.5px; white-space: nowrap; background: var(--surface); }
.badge.ok { color: var(--ok); border-color: rgba(126,231,135,.35); }
.badge.bad { color: var(--bad); border-color: rgba(255,123,114,.4); }
.badge.warn { color: var(--warn); border-color: rgba(227,179,65,.4); }
.badge.crit { background: var(--text); color: var(--bg); border-color: var(--text); }
.item .body { padding: 4px 18px 16px 32px; border-top: 1px solid var(--border); }
.item .body .field { margin-top: 10px; }
.item .body .field:first-of-type { margin-top: 0; }
.k { display: block; color: var(--muted); font-size: 11.5px; text-transform: uppercase; letter-spacing: .06em; margin-bottom: 2px; }
.item ul { margin: 4px 0 0; padding-left: 18px; }
.item li { margin: 2px 0; }
.md { font-size: 14px; line-height: 1.5; }
.md > :first-child { margin-top: 0; }
.md p { margin: 6px 0 0; }
.md h1, .md h2, .md h3, .md h4, .md h5, .md h6 { margin: 10px 0 4px; font-size: 1.05em; }
.md ul, .md ol { margin: 6px 0 0; padding-left: 20px; }
.md li { margin: 2px 0; }
.md .task-list { list-style: none; padding-left: 4px; }
.md .task-box { color: var(--muted); }
.md code { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: .9em; background: var(--surface); border: 1px solid var(--border); border-radius: 4px; padding: 1px 5px; }
.md pre { background: var(--surface); border: 1px solid var(--border); border-radius: 6px; padding: 10px 12px; overflow-x: auto; margin: 8px 0 0; }
.md pre code { background: none; border: none; padding: 0; font-size: 12.5px; }
.md blockquote { margin: 8px 0 0; padding: 4px 12px; border-left: 3px solid var(--border); color: var(--muted); }
.md blockquote p { margin: 4px 0; }
.md .table-wrap { overflow-x: auto; margin-top: 8px; }
.md table { border-collapse: collapse; font-size: 13px; width: auto; }
.md th, .md td { border: 1px solid var(--border); padding: 5px 9px; text-align: left; vertical-align: top; }
.md th { background: var(--surface); font-weight: 600; }
.md a { color: #9dbcff; text-decoration: underline; }
.md hr { border: none; border-top: 1px solid var(--border); margin: 12px 0; }
.md del { color: var(--muted); }
.md-item { margin: 4px 0; }
.md-item .md p { margin: 0; }
.verdict .md p { margin: 0 0 6px; }
.banner .md { font-size: 13px; }
.banner .md p { margin: 4px 0 0; }
.build-check { background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 18px 20px; margin: 24px 0 0; }
.build-check.failed { border-color: rgba(255,123,114,.55); }
.build-check.incomplete { border-color: rgba(227,179,65,.45); }
.build-check h2 { margin: 0 0 10px; font-size: 20px; }
.build-head { display: flex; flex-wrap: wrap; gap: 8px 12px; align-items: center; margin-bottom: 8px; }
.build-summary { margin: 0 0 12px; }
.build-summary.failed { color: var(--bad); }
.build-item { background: var(--bg); border: 1px solid var(--border); border-radius: 8px; margin-top: 8px; overflow: hidden; }
.build-item summary { cursor: pointer; display: flex; flex-wrap: wrap; gap: 8px 10px; align-items: center; padding: 10px 12px; list-style: none; }
.build-item summary::-webkit-details-marker { display: none; }
.build-item summary::before { content: "▸"; color: var(--muted); font-size: 11px; }
.build-item[open] summary::before { content: "▾"; }
.build-item .build-name { font-weight: 600; margin-right: auto; }
.build-item .build-body { padding: 4px 14px 12px 28px; border-top: 1px solid var(--border); }
.build-item .build-meta { color: var(--muted); font-size: 12.5px; margin: 8px 0 0; }
.build-item pre { background: var(--surface); border: 1px solid var(--border); border-radius: 6px; padding: 10px 12px; margin: 8px 0 0; overflow-x: auto; white-space: pre-wrap; word-break: break-word; font: 12.5px/1.45 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; color: var(--text); }
.badge.neutral { color: var(--muted); }
footer { margin-top: 36px; padding-top: 16px; border-top: 1px solid var(--border); color: var(--muted); font-size: 12px; }
@media (max-width: 720px) { .hero { flex-direction: column; align-items: flex-start; } .stats { grid-template-columns: repeat(2, 1fr); } .item .body { padding-left: 18px; } }
@media print { body { background:#fff; color:#111; } .hero, .stat, .item, .recs li { background:#fff; border-color:#ccc; } .ring-inner { background:#fff; } .k, .muted, .meta, .disclaimer, footer { color:#555; } .badge.crit { background:#111; color:#fff; } }
"#;

/// Экранировать текст для вставки в HTML.
fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Отрендерить отчёт в самодостаточный HTML-файл (встроенные стили,
/// без внешних ресурсов и скриптов). Все данные экранируются.
pub fn render_html(report: &AnalysisReport) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"ru\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Handover AI — ");
    out.push_str(&escape_html(&report.project_name));
    out.push_str("</title>\n<style>");
    out.push_str(HTML_STYLE);
    out.push_str("</style>\n</head>\n<body>\n<main class=\"page\">\n");

    let _ = writeln!(
        out,
        "<header class=\"top\">\n<div class=\"brand\">HANDOVER AI · PROJECT HANDOVER REPORT</div>\n<h1>{}</h1>",
        escape_html(&report.project_name)
    );
    let mut meta = format!("Анализ от {}", escape_html(&report.generated_at));
    meta.push_str(&format!(" · Режим: {}", report.mode.label()));
    if let Some(provider) = &report.mode_details.provider {
        meta.push_str(&format!(" · {}", escape_html(provider)));
    }
    if let Some(model) = &report.mode_details.model {
        meta.push_str(&format!(" / {}", escape_html(model)));
    }
    let _ = writeln!(out, "<p class=\"meta\">{meta}</p>");
    if report.mode_details.fallback_used {
        let reason = report
            .mode_details
            .fallback_reason
            .as_deref()
            .unwrap_or("AI-анализ недоступен — использованы детерминированные результаты.");
        let _ = writeln!(
            out,
            "<div class=\"banner\"><b>Резервный детерминированный режим.</b><div class=\"md\">{}</div></div>",
            render_markdown_html(reason)
        );
    }
    if !report.mode_details.warnings.is_empty() {
        let _ = writeln!(
            out,
            "<div class=\"banner\"><b>Замечания к ответу AI:</b><ul>"
        );
        for warning in &report.mode_details.warnings {
            let _ = writeln!(
                out,
                "<li><div class=\"md\">{}</div></li>",
                render_markdown_html(warning)
            );
        }
        let _ = writeln!(out, "</ul></div>");
    }
    out.push_str("</header>\n");

    let percent = if report.readiness_percent.is_finite() {
        report.readiness_percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let _ = writeln!(
        out,
        "<section class=\"hero\">\n<div class=\"ring\" style=\"--p:{percent:.2}\"><div class=\"ring-inner\"><strong>{}</strong><span>готовность</span></div></div>\n<div class=\"verdict\"><h2>{}</h2><div class=\"md\">{}</div><p class=\"muted\">Формула: {} из {} пунктов present; сумма весов — {} из {}.</p></div>\n</section>",
        escape_html(&format_percent(report.readiness_percent)),
        escape_html(&report.verdict.title),
        render_markdown_html(&report.verdict.summary),
        report.counts.present,
        report.counts.total,
        format_weight(report.readiness.present_weight),
        format_weight(report.readiness.total_weight)
    );
    let _ = writeln!(
        out,
        "<p class=\"disclaimer\">{}</p>",
        escape_html(&report.disclaimer)
    );

    let _ = writeln!(out, "<section class=\"stats\">");
    for (value, label) in [
        (report.counts.present, "Присутствует"),
        (report.counts.missing, "Отсутствует"),
        (report.counts.unclear, "Требует уточнения"),
        (report.counts.critical, "Критических проблем"),
    ] {
        let _ = writeln!(
            out,
            "<div class=\"stat\"><b>{value}</b><span>{label}</span></div>"
        );
    }
    out.push_str("</section>\n");

    if let Some(build_check) = &report.build_check {
        out.push_str(&build_check_html_section(build_check));
    }

    if !report.recommendations.is_empty() {
        out.push_str("<h2>Рекомендации по приоритету</h2>\n<ol class=\"recs\">\n");
        for recommendation in &report.recommendations {
            let critical = if recommendation.priority == Priority::Critical {
                " crit"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "<li><span class=\"badge{critical}\">{}</span> <b>{}</b> — <span class=\"md\">{}</span></li>",
                recommendation.priority.label(),
                escape_html(&recommendation.title),
                render_inline_html(&recommendation.text)
            );
        }
        out.push_str("</ol>\n");
    }

    out.push_str("<h2>Проверка требований</h2>\n");
    for result in &report.results {
        let (status_class, open) = match result.status {
            MaterialStatus::Present => ("ok", ""),
            MaterialStatus::Missing => ("bad", " open"),
            MaterialStatus::Unclear => ("warn", " open"),
        };
        let priority_class = if result.priority == Priority::Critical {
            " crit"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "<details class=\"item\"{open}>\n<summary><span class=\"title\">{}</span><span class=\"badge {status_class}\">{}</span><span class=\"badge{priority_class}\">{}</span></summary>\n<div class=\"body\">",
            escape_html(&result.title),
            result.status.label(),
            result.priority.label()
        );
        let _ = writeln!(
            out,
            "<div class=\"field\"><span class=\"k\">Требование</span><div class=\"md\">{}</div></div>",
            render_markdown_html(&result.requirement)
        );
        let _ = writeln!(
            out,
            "<div class=\"field\"><span class=\"k\">Причина</span><div class=\"md\">{}</div></div>",
            render_markdown_html(&result.reason)
        );
        match &result.issue {
            Some(issue) => {
                let _ = writeln!(
                    out,
                    "<div class=\"field\"><span class=\"k\">Обнаруженная проблема</span><div class=\"md\">{}</div></div>",
                    render_markdown_html(&issue.description)
                );
                let _ = writeln!(
                    out,
                    "<div class=\"field\"><span class=\"k\">Последствия</span><div class=\"md\">{}</div></div>",
                    render_markdown_html(&issue.impact)
                );
            }
            None => {
                out.push_str("<div class=\"field\"><span class=\"k\">Обнаруженная проблема</span><div class=\"md\"><p>не обнаружена</p></div></div><div class=\"field\"><span class=\"k\">Последствия</span><div class=\"md\"><p>рисков не обнаружено</p></div></div>");
            }
        }
        let _ = writeln!(
            out,
            "<div class=\"field\"><span class=\"k\">Рекомендация</span><div class=\"md\">{}</div></div>",
            render_markdown_html(&result.recommendation.text)
        );
        out.push_str("<div class=\"field\"><span class=\"k\">Подтверждение</span><ul>");
        if result.evidence.is_empty() {
            out.push_str("<li>—</li>");
        } else {
            for evidence in &result.evidence {
                let _ = writeln!(
                    out,
                    "<li class=\"md-item\"><div class=\"md\">{}</div></li>",
                    render_markdown_html(evidence)
                );
            }
        }
        out.push_str("</ul></div>");
        let _ = writeln!(
            out,
            "<p class=\"muted\">ID: {} · Категория: {} · Обязателен: {} · Источник: {}</p>\n</div>\n</details>",
            escape_html(&result.item_id),
            escape_html(&result.category),
            if result.required { "да" } else { "нет" },
            escape_html(result.source.label())
        );
    }

    let _ = writeln!(
        out,
        "<footer>Handover AI · схема отчёта {} · {}</footer>\n</main>\n</body>\n</html>\n",
        escape_html(&report.schema_version),
        escape_html(&report.disclaimer)
    );
    out
}
