use crate::{
    app::{App, ExportFormat, Screen},
    components::*,
    theme::*,
};
use eframe::egui::{self, RichText, Ui};
use handover_core::models::{AnalysisReport, MaterialStatus, Priority};
use handover_core::{format_weight, render_html, render_json, render_markdown, render_text};
use std::path::Path;

fn format_date(generated_at: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(generated_at)
        .map(|value| {
            value
                .with_timezone(&chrono::Local)
                .format("%d.%m.%Y %H:%M")
                .to_string()
        })
        .unwrap_or_else(|_| generated_at.to_string())
}

/// Сохранить отчёт. Формат определяется расширением файла; если расширения
/// нет — используется формат, выбранный в интерфейсе (и расширение
/// дописывается автоматически). Неподдерживаемое расширение — ошибка.
fn export_report(report: &AnalysisReport, path: &Path, preferred: ExportFormat) -> String {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let format = match extension.as_str() {
        "json" => ExportFormat::Json,
        "md" | "markdown" => ExportFormat::Markdown,
        "txt" | "text" => ExportFormat::Text,
        "html" | "htm" => ExportFormat::Html,
        "" => preferred,
        _ => {
            return "Ошибка экспорта: поддерживаются только .json, .md, .txt и .html.".to_string();
        }
    };
    let content = match format {
        ExportFormat::Json => match render_json(report) {
            Ok(mut json) => {
                json.push('\n');
                json
            }
            Err(error) => return format!("Ошибка экспорта: {error}"),
        },
        ExportFormat::Markdown => render_markdown(report),
        ExportFormat::Html => render_html(report),
        ExportFormat::Text => render_text(report),
    };
    let mut target = path.to_path_buf();
    if extension.is_empty() {
        target.set_extension(preferred.extension());
    }
    match std::fs::write(&target, content) {
        Ok(()) => format!("Отчёт сохранён: {}", target.display()),
        Err(error) => format!("Ошибка сохранения: {error}"),
    }
}

/// Режим анализа с указанием фактического AI-провайдера и модели.
fn mode_caption(report: &AnalysisReport) -> String {
    match (&report.mode_details.provider, &report.mode_details.model) {
        (Some(provider), Some(model)) => {
            format!("{} · {} / {}", report.mode.label(), provider, model)
        }
        (Some(provider), None) => format!("{} · {}", report.mode.label(), provider),
        _ => report.mode.label().to_string(),
    }
}

pub fn report(app: &mut App, ui: &mut Ui) {
    let report_markdown = app.report_markdown;
    let Some(report) = app.report.clone() else {
        if state(
            ui,
            "Отчёта пока нет",
            "Сначала запустите анализ.",
            "Новый анализ",
        ) {
            app.screen = Screen::New;
        }
        return;
    };

    header(
        ui,
        &report.project_name,
        &format!(
            "Анализ от {} · {}",
            format_date(&report.generated_at),
            mode_caption(&report)
        ),
    );

    let (mut again, mut export) = (false, false);
    ui.horizontal(|ui| {
        again = secondary_button(ui, "Повторить анализ");
        export = primary_button(ui, "Экспорт отчёта", true);
        ui.label(RichText::new("Формат:").color(MUTED));
        egui::ComboBox::from_id_source("export_format")
            .selected_text(app.export_format.label())
            .show_ui(ui, |ui| {
                for format in ExportFormat::ALL {
                    ui.selectable_value(&mut app.export_format, format, format.label());
                }
            });
        ui.checkbox(&mut app.report_markdown, "Markdown")
            .on_hover_text(
            "Рендерить Markdown в причинах, рекомендациях и подтверждениях (включено по умолчанию)",
        );
    });
    if export {
        let preferred = app.export_format;
        let preferred_name = match preferred {
            ExportFormat::Markdown => "Markdown",
            ExportFormat::Html => "HTML",
            ExportFormat::Json => "JSON",
            ExportFormat::Text => "Текст",
        };
        let all_filters: [(&str, &[&str]); 4] = [
            ("Markdown", &["md", "markdown"]),
            ("HTML", &["html", "htm"]),
            ("JSON", &["json"]),
            ("Текст", &["txt"]),
        ];
        let mut dialog = rfd::FileDialog::new().set_file_name(preferred.file_name());
        // Выбранный формат — первым фильтром, остальные — следом.
        for (name, extensions) in all_filters {
            if name == preferred_name {
                dialog = dialog.add_filter(name, extensions);
            }
        }
        for (name, extensions) in all_filters {
            if name != preferred_name {
                dialog = dialog.add_filter(name, extensions);
            }
        }
        if let Some(path) = dialog.save_file() {
            app.notice = export_report(&report, &path, preferred);
        }
    }
    if !app.notice.is_empty() {
        ui.label(&app.notice);
    }

    if report.mode_details.fallback_used {
        card(ui, PANEL, |ui| {
            ui.set_width(ui.available_width());
            ui.strong("Резервный детерминированный режим");
            let reason = report
                .mode_details
                .fallback_reason
                .as_deref()
                .unwrap_or("AI-анализ недоступен — использованы детерминированные результаты.");
            if report_markdown {
                crate::markdown::render_markdown(ui, reason);
            } else {
                ui.label(reason);
            }
        });
    }
    if !report.mode_details.warnings.is_empty() {
        card(ui, PANEL, |ui| {
            ui.set_width(ui.available_width());
            ui.strong("Замечания к ответу AI");
            for warning in &report.mode_details.warnings {
                if report_markdown {
                    let text = format!("- {warning}");
                    crate::markdown::render_markdown(ui, &text);
                } else {
                    ui.label(format!("• {warning}"));
                }
            }
        });
    }

    card(ui, BG, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            readiness(ui, report.readiness_percent);
            ui.vertical(|ui| {
                ui.heading(&report.verdict.title);
                if report_markdown {
                    crate::markdown::render_markdown(ui, &report.verdict.summary);
                } else {
                    ui.label(&report.verdict.summary);
                }
                ui.label(
                    RichText::new(format!("Режим анализа: {}", mode_caption(&report)))
                        .color(MUTED)
                        .size(12.0),
                );
                ui.label(
                    RichText::new(format!(
                        "Формула готовности: пунктов present — {} из {}; сумма весов — {} из {}.",
                        report.counts.present,
                        report.counts.total,
                        format_weight(report.readiness.present_weight),
                        format_weight(report.readiness.total_weight)
                    ))
                    .color(MUTED)
                    .size(12.0),
                );
            });
        });
    });
    ui.label(RichText::new(&report.disclaimer).color(MUTED).size(12.0));

    if let Some(build_check) = &report.build_check {
        build_check_card(ui, build_check);
    }

    ui.columns(4, |c| {
        stat_card(&mut c[0], "Присутствует", report.counts.present);
        stat_card(&mut c[1], "Отсутствует", report.counts.missing);
        stat_card(&mut c[2], "Уточнить", report.counts.unclear);
        stat_card(&mut c[3], "Критические", report.counts.critical);
    });

    ui.horizontal(|ui| {
        egui::ComboBox::from_id_source("status")
            .selected_text(app.status.map_or("Все статусы", MaterialStatus::label))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.status, None, "Все статусы");
                for status in MaterialStatus::ALL {
                    ui.selectable_value(&mut app.status, Some(status), status.label());
                }
            });
        egui::ComboBox::from_id_source("priority")
            .selected_text(app.priority.map_or("Все приоритеты", Priority::label))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.priority, None, "Все приоритеты");
                for priority in Priority::ALL {
                    ui.selectable_value(&mut app.priority, Some(priority), priority.label());
                }
            });
    });

    let status_filter = app.status;
    let priority_filter = app.priority;
    let mut shown = 0usize;
    for result in report.results.iter().filter(|result| {
        status_filter.map_or(true, |status| status == result.status)
            && priority_filter.map_or(true, |priority| priority == result.priority)
    }) {
        shown += 1;
        let open = app.open.contains(&result.item_id);
        if issue_card(ui, result, open, report_markdown) && !app.open.remove(&result.item_id) {
            app.open.insert(result.item_id.clone());
        }
    }
    if shown == 0
        && state(
            ui,
            "Ничего не найдено",
            "Под эти фильтры нет пунктов.",
            "Сбросить фильтры",
        )
    {
        app.status = None;
        app.priority = None;
    }

    if again {
        app.start();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let unique = format!(
            "handover-desktop-report-test-{label}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).expect("создать временный каталог");
        dir
    }

    fn sample_report() -> AnalysisReport {
        let project = handover_core::demo_project(handover_core::ExampleKind::Full);
        let results = handover_core::analyze_deterministic(&project).expect("результаты");
        handover_core::build_report(
            "Demo Export",
            handover_core::AnalysisMode::Deterministic,
            handover_core::ModeDetails::default(),
            results,
        )
    }

    #[test]
    fn html_is_default_export_format() {
        assert_eq!(ExportFormat::ALL[0], ExportFormat::Html);
        assert_eq!(ExportFormat::Html.file_name(), "handover-report.html");
    }

    #[test]
    fn export_report_respects_extension_and_preferred_format() {
        let dir = temp_dir("export");
        let report = sample_report();

        // Расширение .json имеет приоритет над выбранным форматом.
        let json_path = dir.join("report.json");
        let notice = export_report(&report, &json_path, ExportFormat::Markdown);
        assert!(notice.contains("Отчёт сохранён"), "{notice}");
        let text = std::fs::read_to_string(&json_path).expect("report.json");
        let parsed: AnalysisReport = serde_json::from_str(&text).expect("JSON отчёта");
        assert_eq!(parsed.project_name, "Demo Export");
        assert_eq!(parsed.readiness_percent, 100.0);

        // Без расширения используется выбранный формат, расширение дописывается.
        let no_ext = dir.join("report-no-ext");
        let notice = export_report(&report, &no_ext, ExportFormat::Json);
        assert!(notice.contains("report-no-ext.json"), "{notice}");
        let written = dir.join("report-no-ext.json");
        assert!(written.exists());
        let parsed: AnalysisReport =
            serde_json::from_str(&std::fs::read_to_string(&written).expect("written"))
                .expect("JSON");
        assert_eq!(parsed.project_name, "Demo Export");

        // Markdown по расширению .md даже при выбранном JSON.
        let md_path = dir.join("report.md");
        export_report(&report, &md_path, ExportFormat::Json);
        let markdown = std::fs::read_to_string(&md_path).expect("report.md");
        assert!(markdown.contains("# Handover AI — отчёт о готовности к передаче"));

        // TXT по расширению .txt.
        let txt_path = dir.join("report.txt");
        export_report(&report, &txt_path, ExportFormat::Markdown);
        let text = std::fs::read_to_string(&txt_path).expect("report.txt");
        assert!(text.contains("HANDOVER AI — ОТЧЁТ О ГОТОВНОСТИ К ПЕРЕДАЧЕ"));

        // HTML по расширению .html — самодостаточный документ со стилями.
        let html_path = dir.join("report.html");
        let notice = export_report(&report, &html_path, ExportFormat::Markdown);
        assert!(notice.contains("Отчёт сохранён"), "{notice}");
        let html = std::fs::read_to_string(&html_path).expect("report.html");
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("<style>"));
        assert!(html.contains("Demo Export"));
        assert!(!html.contains("<script"));

        // Без расширения и с выбранным HTML дописывается .html.
        let html_no_ext = dir.join("report-html");
        let notice = export_report(&report, &html_no_ext, ExportFormat::Html);
        assert!(notice.contains("report-html.html"), "{notice}");
        assert!(dir.join("report-html.html").exists());

        // Неподдерживаемое расширение — ошибка, файл не создаётся.
        let bad_path = dir.join("report.pdf");
        let notice = export_report(&report, &bad_path, ExportFormat::Json);
        assert!(notice.contains("Ошибка экспорта"), "{notice}");
        assert!(!bad_path.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
