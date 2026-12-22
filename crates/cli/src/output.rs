//! Форматирование вывода CLI и запись файлов.

use anyhow::{Context, Result};
use handover_core::models::{AnalysisReport, ChecklistItem};
use handover_core::{render_html, render_json, render_markdown, render_text};
use std::fmt::Write as _;
use std::path::Path;

/// Формат вывода отчёта и чек-листа.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum OutputFormat {
    /// Человекочитаемый текст.
    #[value(alias = "txt")]
    Text,
    /// Markdown.
    #[value(alias = "md")]
    Markdown,
    /// JSON.
    Json,
    /// Самодостаточный HTML-отчёт (встроенные стили, без внешних ресурсов).
    #[value(alias = "htm")]
    Html,
}

/// Определить формат по расширению файла.
pub fn detect_format(path: &Path) -> Option<OutputFormat> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "json" => Some(OutputFormat::Json),
        "md" | "markdown" => Some(OutputFormat::Markdown),
        "txt" | "text" => Some(OutputFormat::Text),
        "html" | "htm" => Some(OutputFormat::Html),
        _ => None,
    }
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Отрендерить отчёт в выбранном формате.
pub fn render_report(report: &AnalysisReport, format: OutputFormat) -> Result<String> {
    match format {
        OutputFormat::Text => Ok(render_text(report)),
        OutputFormat::Markdown => Ok(render_markdown(report)),
        OutputFormat::Json => {
            let mut json = render_json(report).context("не удалось сериализовать отчёт в JSON")?;
            json.push('\n');
            Ok(json)
        }
        OutputFormat::Html => Ok(render_html(report)),
    }
}

/// Записать файл, создав родительские каталоги при необходимости.
pub fn write_output_file(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("Не удалось создать каталог для файла «{}»", path.display())
            })?;
        }
    }
    std::fs::write(path, content)
        .with_context(|| format!("Не удалось записать файл «{}»", path.display()))
}

/// Текстовое представление чек-листа.
pub fn format_checklist_text(items: &[ChecklistItem]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Чек-лист Handover AI — {} пунктов", items.len());
    let _ = writeln!(out, "==========================================");
    for (index, item) in items.iter().enumerate() {
        let _ = writeln!(out, "\n{}. {} ({})", index + 1, item.title, item.id);
        let _ = writeln!(
            out,
            "   Категория: {} · Обязателен: {} · Приоритет при отсутствии: {} · Вес: {}",
            item.category,
            if item.required { "да" } else { "нет" },
            item.default_priority.label(),
            handover_core::format_weight(item.weight)
        );
        let _ = writeln!(out, "   Требование: {}", item.description);
    }
    out
}

/// Самодостаточное HTML-представление чек-листа.
pub fn format_checklist_html(items: &[ChecklistItem]) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"ru\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Handover AI — чек-лист</title>\n<style>body{margin:0;background:#080808;color:#eee;font:15px/1.55 system-ui,sans-serif}.page{max-width:960px;margin:0 auto;padding:36px 22px}h1{margin:0 0 6px;font-size:30px}.muted{color:#8f8f8f;font-size:13px}.item{background:#121212;border:1px solid #303030;border-radius:8px;padding:14px 16px;margin:10px 0}.title{font-weight:600}.badge{display:inline-block;border:1px solid #303030;border-radius:999px;padding:2px 9px;font-size:11.5px;background:#1c1c1c;margin-left:8px}.k{color:#8f8f8f;font-size:11.5px;text-transform:uppercase;letter-spacing:.06em}</style>\n</head>\n<body>\n<main class=\"page\">\n");
    let _ = writeln!(out, "<h1>Чек-лист Handover AI</h1>");
    let _ = writeln!(
        out,
        "<p class=\"muted\">Всего пунктов: {} · Готовность = сумма весов пунктов present / сумма весов всех пунктов × 100%.</p>",
        items.len()
    );
    for (index, item) in items.iter().enumerate() {
        let _ = writeln!(
            out,
            "<div class=\"item\"><span class=\"title\">{}.</span> <span class=\"title\">{}</span>",
            index + 1,
            escape_html(&item.title)
        );
        let _ = writeln!(
            out,
            "<span class=\"badge\">{}</span><span class=\"badge\">{}</span><span class=\"badge\">{}</span>",
            escape_html(&item.category),
            if item.required { "обязателен" } else { "необязателен" },
            escape_html(item.default_priority.label())
        );
        let _ = writeln!(out, "<div class=\"k\">ID: {}</div>", escape_html(&item.id));
        let _ = writeln!(out, "<p>{}</p></div>", escape_html(&item.description));
    }
    out.push_str("</main>\n</body>\n</html>\n");
    out
}

/// Markdown-представление чек-листа.
pub fn format_checklist_markdown(items: &[ChecklistItem]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Чек-лист Handover AI\n");
    let _ = writeln!(out, "Всего пунктов: {}\n", items.len());
    let _ = writeln!(
        out,
        "| # | ID | Пункт | Категория | Обязателен | Приоритет | Вес | Требование |"
    );
    let _ = writeln!(out, "|---|---|---|---|---|---|---|---|");
    for (index, item) in items.iter().enumerate() {
        let _ = writeln!(
            out,
            "| {} | `{}` | {} | {} | {} | {} | {} | {} |",
            index + 1,
            item.id,
            item.title,
            item.category,
            if item.required { "да" } else { "нет" },
            item.default_priority.label(),
            handover_core::format_weight(item.weight),
            item.description.replace('|', "\\|")
        );
    }
    out
}
