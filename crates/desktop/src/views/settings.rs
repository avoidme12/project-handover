use crate::{app::App, components::*, theme::*};
use eframe::egui::{self, RichText, Ui};
use handover_ai::{ApiKeySource, ProviderKind};
use handover_core::models::ModePreference;

pub fn settings(app: &mut App, ui: &mut Ui) {
    header(
        ui,
        "Настройки",
        "Параметры анализа, AI-провайдер и API-ключи.",
    );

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

    let provider = app.selected_provider;
    let mut switch_to: Option<ProviderKind> = None;
    let mut save_key = false;
    let mut delete_key = false;
    let mut recheck_key = false;
    let mut apply_model = false;
    let mut reset_model = false;

    card(ui, PANEL, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("AI-провайдер и API-ключ");
        ui.label(
            RichText::new(
                "Каждый пользователь использует свой ключ выбранного провайдера: в приложение не встроен общий ключ. Без ключа работает детерминированный режим.",
            )
            .color(MUTED)
            .size(12.0),
        );

        ui.horizontal(|ui| {
            ui.label("AI-провайдер");
            let mut selected = app.selected_provider;
            egui::ComboBox::from_id_source("settings_provider")
                .selected_text(app.selected_provider.label())
                .width(320.0)
                .show_ui(ui, |ui| {
                    for option in ProviderKind::ALL {
                        ui.selectable_value(&mut selected, option, option.label());
                    }
                });
            if selected != app.selected_provider {
                switch_to = Some(selected);
            }
        });
        ui.label(
            RichText::new(format!(
                "Модель по умолчанию: {} · ключ: {} · API: {}",
                provider.default_model(),
                provider.env_var(),
                provider.default_base_url()
            ))
            .color(MUTED)
            .size(12.0),
        );
        ui.label(
            RichText::new(format!("Где получить ключ: {}", provider.console_hint()))
                .color(MUTED)
                .size(12.0),
        );

        ui.add_space(2.0);
        match app.key_source {
            Some(source) => {
                ui.label(format!(
                    "Ключ: используется {}.",
                    source.label_for(provider)
                ));
            }
            None => {
                ui.label(format!(
                    "Ключ {} не найден. Вставьте свой ключ ниже или задайте переменную окружения — без ключа работает детерминированный режим.",
                    provider.env_var()
                ));
            }
        }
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
        ui.label(format!("API-ключ {}", provider.label()));
        ui.add(
            egui::TextEdit::singleline(&mut app.api_key_input)
                .password(true)
                .hint_text("вставьте ключ провайдера")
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

        ui.add_space(4.0);
        ui.label(format!("Модель {}", provider.label()));
        let model_response = ui.add(
            egui::TextEdit::singleline(&mut app.ai_model_input)
                .hint_text(provider.default_model())
                .desired_width(f32::INFINITY)
                .margin(egui::vec2(10.0, 8.0)),
        );
        if model_response.lost_focus() {
            apply_model = true;
        }
        reset_model = secondary_button(ui, "Модель по умолчанию");

        ui.label(
            RichText::new(
                "Ключ хранится только локально в credentials.json (права 600 на Unix) отдельно для каждого провайдера, не показывается после сохранения и не попадает в отчёты, экспорт и логи. Не передавайте свой .env и credentials.json другим людям. Модель можно изменить вручную (Enter или клик вне поля — сохранить).",
            )
            .color(MUTED)
            .size(12.0),
        );
    });

    if let Some(new_provider) = switch_to {
        app.select_provider(new_provider);
    } else {
        if save_key {
            app.save_api_key();
        }
        if delete_key {
            app.delete_api_key();
        }
        if recheck_key {
            handover_ai::load_dotenv();
            app.refresh_key_status();
            let provider = app.selected_provider;
            app.settings_notice = match app.key_source {
                Some(ApiKeySource::Environment) => {
                    format!("{} обнаружен в окружении.", provider.env_var())
                }
                Some(ApiKeySource::Stored) => {
                    format!("Обнаружен сохранённый локальный ключ {}.", provider.label())
                }
                None => format!(
                    "Ключ {} не найден. Вставьте ключ в поле выше и нажмите «Сохранить ключ» или добавьте {} в .env.",
                    provider.label(),
                    provider.env_var()
                ),
            };
        }
        if apply_model {
            app.apply_model_input();
        }
        if reset_model {
            app.reset_model();
        }
    }

    let stored_ids = handover_platform::load_credentials()
        .map(|credentials| credentials.provider_ids())
        .unwrap_or_default();
    card(ui, BG, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("Файлы настроек и ключей");
        ui.label(
            RichText::new(format!("Настройки: {}", app.config_path))
                .color(MUTED)
                .size(12.0),
        );
        ui.label(
            RichText::new(format!(
                "Сохранённые ключи: {} · файл: {}",
                if stored_ids.is_empty() {
                    "нет".to_string()
                } else {
                    stored_ids.join(", ")
                },
                app.credentials_path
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
            "Отчёт всегда показывает фактический режим анализа и использованного провайдера. Если AI недоступен, используется детерминированный резервный режим — без фиктивных данных.",
        )
        .color(MUTED)
        .size(12.0),
    );
}
