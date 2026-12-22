use crate::{app::App, components::*, theme::*};
use eframe::egui::{self, RichText, Ui};
use handover_ai::ApiKeySource;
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

    let (model, base_url) = match handover_ai::DeepSeekConfig::from_env_or_store() {
        Ok(config) => (config.model, config.base_url),
        Err(_) => (
            handover_ai::deepseek::DEFAULT_MODEL.to_string(),
            handover_ai::deepseek::DEFAULT_BASE_URL.to_string(),
        ),
    };
    let mut save_key = false;
    let mut delete_key = false;
    let mut recheck_key = false;
    card(ui, PANEL, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("DeepSeek API");
        ui.label(
            RichText::new(
                "Каждый пользователь использует свой ключ DeepSeek: в приложение не встроен общий ключ. Без ключа работает детерминированный режим.",
            )
            .color(MUTED)
            .size(12.0),
        );
        match app.key_source {
            Some(ApiKeySource::Environment) => {
                ui.label("Ключ: используется переменная окружения DEEPSEEK_API_KEY.");
            }
            Some(ApiKeySource::Stored) => {
                ui.label("Ключ: используется сохранённый локальный ключ.");
            }
            None => {
                ui.label(
                    "Ключ не найден. Вставьте свой ключ DeepSeek ниже — без ключа работает детерминированный режим.",
                );
            }
        }
        ui.label(
            RichText::new(format!("Модель: {model} · URL: {base_url}"))
                .color(MUTED)
                .size(12.0),
        );
        if app.key_source == Some(ApiKeySource::Environment) {
            ui.label(
                RichText::new(
                    "Переменная окружения имеет приоритет над сохранённым локальным ключом.",
                )
                .color(MUTED)
                .size(12.0),
            );
        }

        ui.add_space(4.0);
        ui.label("API-ключ DeepSeek");
        ui.add(
            egui::TextEdit::singleline(&mut app.api_key_input)
                .password(true)
                .hint_text("sk-...")
                .desired_width(f32::INFINITY)
                .margin(egui::vec2(10.0, 8.0)),
        );
        ui.horizontal(|ui| {
            save_key = secondary_button(ui, "Сохранить ключ");
            if app.stored_key_present {
                delete_key = secondary_button(ui, "Удалить сохранённый ключ");
            }
            recheck_key = secondary_button(ui, "Проверить наличие ключа");
        });
        ui.label(
            RichText::new(
                "Ключ хранится только локально в credentials.json (права 600 на Unix), не показывается после сохранения и не попадает в отчёты, экспорт и логи. Не передавайте свой .env и credentials.json другим людям. Получить ключ можно в личном кабинете DeepSeek (platform.deepseek.com → API keys).",
            )
            .color(MUTED)
            .size(12.0),
        );
    });
    if save_key {
        app.save_api_key();
    }
    if delete_key {
        app.delete_api_key();
    }
    if recheck_key {
        handover_ai::load_dotenv();
        app.refresh_key_status();
        app.settings_notice = match app.key_source {
            Some(ApiKeySource::Environment) => {
                "DEEPSEEK_API_KEY обнаружен в окружении.".to_string()
            }
            Some(ApiKeySource::Stored) => {
                "Обнаружен сохранённый локальный API-ключ.".to_string()
            }
            None => {
                "Ключ DeepSeek не найден. Вставьте ключ в поле выше и нажмите «Сохранить ключ» или добавьте DEEPSEEK_API_KEY в .env."
                    .to_string()
            }
        };
    }

    card(ui, BG, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("Файлы настроек и ключа");
        ui.label(
            RichText::new(format!("Настройки: {}", app.config_path))
                .color(MUTED)
                .size(12.0),
        );
        ui.label(
            RichText::new(format!(
                "Сохранённый API-ключ: {} {}",
                app.credentials_path,
                if app.stored_key_present {
                    "(файл существует)"
                } else {
                    "(файл не создан)"
                }
            ))
            .color(MUTED)
            .size(12.0),
        );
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
