use crate::{
    app::{App, Screen},
    components::*,
    theme::*,
};
use eframe::egui::{RichText, Ui};

/// Экран «Чек-лист»: все требования, по которым проверяется комплект
/// материалов, с категориями, приоритетами и весами.
pub fn checklist(app: &mut App, ui: &mut Ui) {
    header(
        ui,
        "Чек-лист",
        "Девять требований к комплекту материалов для передачи проекта.",
    );
    ui.label(
        RichText::new(
            "Каждый пункт проверяется по содержимому материалов, а не по имени файла: present — сведений достаточно; unclear — сведения неполные, содержат оговорку или противоречие; missing — сведений нет. Готовность = сумма весов пунктов present / сумма весов всех пунктов × 100%.",
        )
        .color(MUTED),
    );
    ui.add_space(4.0);

    for (index, item) in handover_core::checklist().iter().enumerate() {
        card(ui, PANEL, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                badge(ui, &format!("{:02}", index + 1), true);
                ui.strong(&item.title);
                ui.label(
                    RichText::new(format!(
                        "{} · {} · {}",
                        item.id,
                        item.category,
                        if item.required {
                            "обязателен"
                        } else {
                            "необязателен"
                        }
                    ))
                    .color(MUTED)
                    .size(11.5),
                );
            });
            ui.label(&item.description);
            ui.label(
                RichText::new(format!(
                    "Приоритет при отсутствии: {} · вес: {}",
                    item.default_priority.label(),
                    handover_core::format_weight(item.weight)
                ))
                .color(MUTED)
                .size(12.0),
            );
        });
    }

    card(ui, BG, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("Как это связано с отчётом");
        ui.label(
            "В отчёте каждый из девяти пунктов получает статус, причину, обнаруженную проблему, последствия, рекомендацию, приоритет и подтверждение из материалов. Проблемы сортируются по приоритету: сначала критичные (исходный код, зависимости, установка и запуск).",
        );
    });

    let mut open_demo = false;
    let mut open_new = false;
    ui.horizontal(|ui| {
        open_demo = primary_button(ui, "Открыть TaskFlow API", true);
        open_new = secondary_button(ui, "Новый анализ");
    });

    if open_demo {
        app.load_demo();
        app.screen = Screen::New;
    }
    if open_new {
        app.screen = Screen::New;
    }
}
