//! Форматирование вывода CLI и запись файлов.

use anyhow::{Context, Result};
use handover_core::models::{AnalysisReport, ChecklistItem};
use handover_core::{render_json, render_markdown, render_text};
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
        _ => None,
    }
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
