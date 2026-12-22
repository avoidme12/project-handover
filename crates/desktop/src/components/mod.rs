use crate::theme::*;
use eframe::egui::{
    self, vec2, Button, Color32, Frame, Margin, RichText, Rounding, Sense, Shape, Stroke, Ui,
};
use handover_core::build_check::{BuildCheckReport, BuildCheckStatus};
use handover_core::models::{AnalysisResult, Priority};

/// Моноширинная ASCII-графика без переноса строк.
pub fn ascii(ui: &mut Ui, art: &str, size: f32, color: Color32) {
    ui.add(egui::Label::new(RichText::new(art).monospace().size(size).color(color)).wrap(false));
}
/// Текстовая шкала вида [██████░░░░].
pub fn meter(share: f64, width: usize) -> String {
    let n = (share.clamp(0.0, 1.0) * width as f64).round() as usize;
    format!("[{}{}]", "█".repeat(n), "░".repeat(width - n))
}
/// Карточка с белыми уголками, как в терминальных интерфейсах.
pub fn card<R>(ui: &mut Ui, fill: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let r = Frame::none()
        .fill(if fill == BG { PANEL } else { fill })
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(RADIUS))
        .inner_margin(Margin::same(18.0))
        .show(ui, add);
    let (q, s) = (r.response.rect, Stroke::new(1.5_f32, TEXT));
    for (p, x, y) in [(q.left_top(), 10.0, 10.0), (q.right_bottom(), -10.0, -10.0)] {
        ui.painter().line_segment([p, p + vec2(x, 0.0)], s);
        ui.painter().line_segment([p, p + vec2(0.0, y)], s);
    }
    r.inner
}
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    let b = Button::new(RichText::new(text).color(BG))
        .fill(TEXT)
        .min_size(vec2(160.0, 36.0));
    ui.add_enabled(enabled, b).clicked()
}
pub fn secondary_button(ui: &mut Ui, text: &str) -> bool {
    ui.add(Button::new(text).fill(SURFACE).min_size(vec2(0.0, 36.0)))
        .clicked()
}
const ART_NEW: &str = r"  .------.
  | ≡≡≡  |---.
  | ≡≡   | ≡ |     .----.
  | ≡≡≡≡ | ≡ | ==> | AI |
  '------' ≡ |     '----'
      '------'";
const ART_SETTINGS: &str = r"  ──●──────────
  ──────●──────
  ────────●────
  ───●─────────";
const ART_HELP: &str = r"  $ handover --help
  > 1. документы
  > 2. анализ
  > 3. передача _";
const ART_REPORT: &str = r"  ┌──────────────┐
  │ ▁▂▃▅▆▇  scan │
  │ ✔ ✔ ? ✖ ✔    │
  └──────────────┘";

pub fn header(ui: &mut Ui, title: &str, subtitle: &str) {
    let art = match title {
        "Новый анализ" => ART_NEW,
        "Настройки" => ART_SETTINGS,
        "Инструкция" => ART_HELP,
        _ => ART_REPORT,
    };
    ui.horizontal(|ui| {
        let left = (ui.available_width() - 260.0).max(240.0);
        ui.vertical(|ui| {
            ui.set_width(left);
            ui.label(RichText::new(title).size(32.0).strong());
            ui.label(RichText::new(subtitle).color(MUTED));
        });
        ascii(ui, art, 12.0, MUTED);
    });
    let width = ui.available_width();
    ascii(ui, &"─".repeat((width / 8.0) as usize), 11.0, BORDER);
}
pub fn text_input(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(label);
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .margin(vec2(10.0, 8.0)),
    );
}
pub fn badge(ui: &mut Ui, text: &str, strong: bool) {
    let (fill, color) = if strong { (TEXT, BG) } else { (SURFACE, TEXT) };
    Frame::none()
        .fill(fill)
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(8.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.0).color(color))
        });
}
pub fn stat_card(ui: &mut Ui, label: &str, value: usize) {
    card(ui, BG, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(value.to_string()).size(40.0).monospace());
        ascii(ui, &meter(value as f64 / 10.0, 10), 11.0, MUTED);
        ui.label(RichText::new(label).color(MUTED));
    });
}
/// Круговой индикатор готовности. Внутри отображается точное значение
/// (до двух знаков), дуга строится по фактическому проценту.
pub fn readiness(ui: &mut Ui, percent: f64) {
    let (rect, _) = ui.allocate_exact_size(vec2(150.0, 170.0), Sense::hover());
    let (p, c) = (ui.painter(), rect.center_top() + vec2(0.0, 72.0));
    let clamped = if percent.is_finite() {
        percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    p.circle_stroke(c, 60.0, Stroke::new(10.0_f32, SURFACE));
    let steps = ((clamped / 100.0) * 100.0).round() as usize;
    if steps > 0 {
        let points = (0..=steps)
            .map(|i| {
                let a = i as f32 / 100.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                c + 60.0 * vec2(a.cos(), a.sin())
            })
            .collect();
        p.add(Shape::line(points, Stroke::new(10.0_f32, TEXT)));
    }
    p.circle_stroke(c, 71.0, Stroke::new(1.0_f32, BORDER));
    p.text(
        c + vec2(0.0, 88.0),
        egui::Align2::CENTER_CENTER,
        meter(clamped / 100.0, 16),
        egui::FontId::monospace(11.0),
        MUTED,
    );
    let text = handover_core::format_percent(clamped);
    let font_size = if text.chars().count() > 5 { 24.0 } else { 32.0 };
    p.text(
        c,
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(font_size),
        TEXT,
    );
}
/// Карточка пункта проверки: заголовок, статус, приоритет и раскрываемые
/// причина, проблема, последствия, рекомендация и подтверждение.
pub fn issue_card(ui: &mut Ui, issue: &AnalysisResult, open: bool, markdown: bool) -> bool {
    card(ui, BG, |ui| {
        ui.set_width(ui.available_width());
        let mut clicked = false;
        ui.horizontal(|ui| {
            let arrow = if open { "⏷" } else { "⏵" };
            clicked = ui
                .add(Button::new(format!("{arrow}  {}", issue.title)).frame(false))
                .clicked();
            badge(ui, issue.status.label(), false);
            badge(
                ui,
                issue.priority.label(),
                issue.priority == Priority::Critical,
            );
        });
        if open {
            let reason = issue.reason.clone();
            let problem = issue
                .issue
                .as_ref()
                .map(|item| item.description.clone())
                .unwrap_or_else(|| "Не обнаружена.".to_string());
            let impact = issue
                .issue
                .as_ref()
                .map(|item| item.impact.clone())
                .unwrap_or_else(|| "Рисков не обнаружено.".to_string());
            let evidence = if issue.evidence.is_empty() {
                "—".to_string()
            } else if markdown {
                issue
                    .evidence
                    .iter()
                    .map(|item| format!("- {}", item.replace('\n', " ")))
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                issue
                    .evidence
                    .iter()
                    .map(|item| format!("• {item}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            ui.label(
                RichText::new(format!("Требование · {}", issue.requirement))
                    .color(MUTED)
                    .size(12.0),
            );
            for (name, text) in [
                ("Причина", reason),
                ("Обнаруженная проблема", problem),
                ("Последствия", impact),
                ("Рекомендация", issue.recommendation.text.clone()),
                ("Подтверждение", evidence),
            ] {
                ui.label(RichText::new(name).color(MUTED).size(12.0));
                if markdown {
                    crate::markdown::render_markdown(ui, &text);
                } else {
                    ui.label(text);
                }
            }
            ui.label(
                RichText::new(format!("Источник: {}", issue.source.label()))
                    .color(MUTED)
                    .size(12.0),
            );
        }
        clicked
    })
}

/// Карточка результата проверки синтаксиса, сборки и компиляции.
pub fn build_check_card(ui: &mut Ui, report: &BuildCheckReport) {
    card(ui, PANEL, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Проверка синтаксиса, сборки и компиляции").strong());
            badge(
                ui,
                report.status.label(),
                report.status == BuildCheckStatus::Failed,
            );
        });
        ui.label(
            RichText::new(format!(
                "Тип проекта: {} · {} мс",
                report.project_kind, report.duration_ms
            ))
            .color(MUTED)
            .size(12.0),
        );
        if report.status == BuildCheckStatus::Failed {
            ui.label(RichText::new(&report.summary).strong());
        } else {
            ui.label(&report.summary);
        }
        for (index, check) in report.checks.iter().enumerate() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                badge(
                    ui,
                    check.status.label(),
                    check.status == BuildCheckStatus::Failed,
                );
                ui.label(RichText::new(&check.name).strong());
                ui.label(
                    RichText::new(format!("{} · {} мс", check.kind.label(), check.duration_ms))
                        .color(MUTED)
                        .size(11.5),
                );
            });
            ui.label(
                RichText::new(format!("Команда: {}", check.command))
                    .color(MUTED)
                    .size(12.0),
            );
            if let Some(note) = &check.note {
                ui.label(RichText::new(note).color(MUTED).size(12.0));
            }
            if check.status == BuildCheckStatus::Failed && !check.output.trim().is_empty() {
                Frame::none()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(RADIUS))
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .id_source(("build_check_output", index))
                            .max_height(180.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&check.output)
                                            .monospace()
                                            .size(11.5)
                                            .color(TEXT),
                                    )
                                    .wrap(true),
                                );
                            });
                    });
            }
        }
    });
}

/// Пустое состояние и ошибка: заголовок, пояснение, действие.
pub fn state(ui: &mut Ui, title: &str, text: &str, action: &str) -> bool {
    card(ui, PANEL, |ui| {
        ui.set_width(ui.available_width());
        ascii(
            ui,
            "   __\n  /  \\____\n |  . . .  |\n |_________|",
            12.0,
            MUTED,
        );
        ui.strong(title);
        ui.label(text);
        secondary_button(ui, action)
    })
}

/// Векторный логотип: ровные блоки, не зависят от шрифта.
pub fn logo(ui: &mut Ui) {
    const ROWS: [&str; 5] = [
        "1001 0110 1001 1110",
        "1001 1001 1101 1001",
        "1111 1111 1011 1001",
        "1001 1001 1001 1001",
        "1001 1001 1001 1110",
    ];
    const CELL: f32 = 9.0;
    let (rect, _) = ui.allocate_exact_size(vec2(19.0 * CELL, 5.0 * CELL), Sense::hover());
    for (y, row) in ROWS.iter().enumerate() {
        for (x, pixel) in row.chars().enumerate() {
            if pixel == '1' {
                let min = rect.min + vec2(x as f32 * CELL, y as f32 * CELL);
                let block = eframe::egui::Rect::from_min_size(min, vec2(CELL - 1.0, CELL - 1.0));
                ui.painter().rect_filled(block, 0.0, TEXT);
            }
        }
    }
}
