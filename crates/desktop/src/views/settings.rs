use crate::{app::App, components::*, theme::*};
use eframe::egui::{self, RichText, Ui};
use handover_core::models::ModePreference;

pub fn settings(app: &mut App, ui: &mut Ui) {
    header(ui, "Настройки", "Параметры анализа и подключение DeepSeek.");

    if !app.settings_notice.is_empty() {
        ui.label(RichText::new(&app.settings_notice).color(MUTED));
    }

    let mut changed = false;
    card(ui, PANEL, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("Режим анализа по умолчанию");
        ui.label(
            RichText::new(
                "Применяется при запуске анализа в Desktop и в CLI (если не указан флаг --mode).",
            )
            .color(MUTED)
            .size(12.0),
        );
        egui::ComboBox::from_id_source("settings_mode")
            .selected_text(app.settings.default_mode.label())
            .width(340.0)
            .show_ui(ui, |ui| {
                for mode in ModePreference::ALL {
                    if ui
                        .selectable_value(&mut app.settings.default_mode, mode, mode.label())
                        .changed()
                    {
                        changed = true;
                    }
                }
            });
        ui.label(
            RichText::new(app.settings.default_mode.description())
                .color(MUTED)
                .size(12.0),
        );
    });
    if changed {
        app.save_settings();
    }

    let (model, base_url) = match handover_ai::DeepSeekConfig::from_env() {
        Ok(config) => (config.model, config.base_url),
        Err(_) => (
            handover_ai::deepseek::DEFAULT_MODEL.to_string(),
            handover_ai::deepseek::DEFAULT_BASE_URL.to_string(),
        ),
    };
    let mut recheck_key = false;
    card(ui, PANEL, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("DeepSeek API");
        if app.key_present {
            ui.label("DEEPSEEK_API_KEY: обнаружен в окружении.");
        } else {
            ui.label(
                "DEEPSEEK_API_KEY: не найден. Добавьте ключ в файл .env или переменные окружения и нажмите «Проверить наличие ключа».",
            );
        }
        ui.label(
            RichText::new(format!("Модель: {model} · URL: {base_url}"))
                .color(MUTED)
                .size(12.0),
        );
        ui.label(
            RichText::new(
                "Ключ не отображается в интерфейсе, не сохраняется в настройках и не попадает в отчёты и логи.",
            )
            .color(MUTED)
            .size(12.0),
        );
        recheck_key = secondary_button(ui, "Проверить наличие ключа");
    });
    if recheck_key {
        handover_ai::load_dotenv();
        app.key_present = handover_ai::api_key_present();
        app.settings_notice = if app.key_present {
            "DEEPSEEK_API_KEY обнаружен в окружении.".to_string()
        } else {
            "DEEPSEEK_API_KEY не найден. Проверьте файл .env в рабочем каталоге или переменные окружения."
                .to_string()
        };
    }

    card(ui, BG, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("Файл настроек");
        ui.label(RichText::new(&app.config_path).color(MUTED).size(12.0));
        ui.label(
            RichText::new(format!(
                "Платформа: {} · каталог конфигурации определяется по стандартным правилам ОС (XDG, AppData, Application Support).",
                app.platform_name
            ))
            .color(MUTED)
            .size(12.0),
        );
    });

    ui.label(
        RichText::new(
            "Отчёт всегда показывает фактический режим анализа. Если DeepSeek недоступен, используется детерминированный резервный режим — без фиктивных данных.",
        )
        .color(MUTED)
        .size(12.0),
    );
}
