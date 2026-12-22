use crate::theme::*;
use eframe::egui::{
    self, vec2, Button, Color32, Frame, Margin, RichText, Rounding, Sense, Shape, Stroke, Ui,
};
use handover_core::models::{AnalysisResult, Priority};

pub fn card<R>(ui: &mut Ui, fill: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(RADIUS))
        .inner_margin(Margin::same(16.0))
        .show(ui, add)
        .inner
}
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    let b = Button::new(RichText::new(text).color(BG))
        .fill(Color32::BLACK)
        .min_size(vec2(160.0, 36.0));
    ui.add_enabled(enabled, b).clicked()
}
pub fn secondary_button(ui: &mut Ui, text: &str) -> bool {
    ui.add(Button::new(text).fill(BG).min_size(vec2(0.0, 36.0)))
        .clicked()
}
pub fn header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.heading(title);
    ui.label(RichText::new(subtitle).color(MUTED));
    ui.add_space(GAP);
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
    let (fill, color) = if strong { (TEXT, BG) } else { (PANEL, TEXT) };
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
        ui.label(RichText::new(value.to_string()).size(30.0));
        ui.label(RichText::new(label).color(MUTED));
    });
}
/// Круговой индикатор готовности. Внутри отображается точное значение
/// (до двух знаков), дуга строится по фактическому проценту.
pub fn readiness(ui: &mut Ui, percent: f64) {
    let (rect, _) = ui.allocate_exact_size(vec2(140.0, 140.0), Sense::hover());
    let (p, c) = (ui.painter(), rect.center());
    let clamped = if percent.is_finite() {
        percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    p.circle_stroke(c, 60.0, Stroke::new(10.0_f32, PANEL));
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
pub fn issue_card(ui: &mut Ui, issue: &AnalysisResult, open: bool) -> bool {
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
                ui.label(text);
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
/// Пустое состояние и ошибка: заголовок, пояснение, действие.
pub fn state(ui: &mut Ui, title: &str, text: &str, action: &str) -> bool {
    card(ui, PANEL, |ui| {
        ui.set_width(ui.available_width());
        ui.strong(title);
        ui.label(text);
        secondary_button(ui, action)
    })
}
