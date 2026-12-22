use crate::{
    app::{App, Screen},
    components::*,
    theme::*,
};
use eframe::egui::{self, RichText, Ui};
use handover_core::models::{AnalysisReport, MaterialStatus, Priority};
use handover_core::{format_weight, render_json, render_markdown, render_text};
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

fn export_report(report: &AnalysisReport, path: &Path) -> String {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let content = match extension.as_str() {
        "json" => match render_json(report) {
            Ok(mut json) => {
                json.push('\n');
                json
            }
            Err(error) => return format!("Ошибка экспорта: {error}"),
        },
        "" | "md" | "markdown" => render_markdown(report),
        "txt" | "text" => render_text(report),
        _ => {
            return "Ошибка экспорта: поддерживаются только .json, .md и .txt.".to_string();
        }
    };
    match std::fs::write(path, content) {
        Ok(()) => format!("Отчёт сохранён: {}", path.display()),
        Err(error) => format!("Ошибка сохранения: {error}"),
    }
}

pub fn report(app: &mut App, ui: &mut Ui) {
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
            report.mode.label()
        ),
    );

    let (mut again, mut export) = (false, false);
    ui.horizontal(|ui| {
        again = secondary_button(ui, "Повторить анализ");
        export = primary_button(ui, "Экспорт отчёта", true);
    });
    if export {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("handover-report.md")
            .add_filter("Markdown", &["md", "markdown"])
            .add_filter("JSON", &["json"])
            .add_filter("Текст", &["txt"])
            .save_file()
        {
            app.notice = export_report(&report, &path);
        }
    }
    if !app.notice.is_empty() {
        ui.label(&app.notice);
    }

    if report.mode_details.fallback_used {
        card(ui, PANEL, |ui| {
            ui.set_width(ui.available_width());
            ui.strong("Резервный детерминированный режим");
            ui.label(
                report
                    .mode_details
                    .fallback_reason
                    .as_deref()
                    .unwrap_or("AI-анализ недоступен — использованы детерминированные результаты."),
            );
        });
    }
    if !report.mode_details.warnings.is_empty() {
        card(ui, PANEL, |ui| {
            ui.set_width(ui.available_width());
            ui.strong("Замечания к ответу AI");
            for warning in &report.mode_details.warnings {
                ui.label(format!("• {warning}"));
            }
        });
    }

    card(ui, BG, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            readiness(ui, report.readiness_percent);
            ui.vertical(|ui| {
                ui.heading(&report.verdict.title);
                ui.label(&report.verdict.summary);
                ui.label(
                    RichText::new(format!("Режим анализа: {}", report.mode.label()))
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
        if issue_card(ui, result, open) && !app.open.remove(&result.item_id) {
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
