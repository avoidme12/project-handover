use crate::{
    app::{App, Doc},
    components::*,
    theme::*,
};
use eframe::egui::{self, RichText, Ui};
use handover_core::limits::{MAX_MATERIALS, MAX_MATERIAL_BYTES};
use std::path::{Path, PathBuf};

const ALLOWED_EXTENSIONS: [&str; 3] = ["md", "txt", "json"];

fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn load_folder(app: &mut App, folder: &Path) {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) => {
            app.error = Some(format!(
                "Не удалось открыть папку «{}»: {error}",
                folder.display()
            ));
            return;
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file() && ALLOWED_EXTENSIONS.contains(&extension_of(path).as_str()))
        .collect();
    paths.sort();

    if paths.is_empty() {
        app.error = Some(format!(
            "В папке «{}» не найдено файлов Markdown (.md), TXT или JSON.",
            folder.display()
        ));
        return;
    }

    let before = app.docs.len();
    app.error = None;
    let mut last_error: Option<String> = None;
    for path in paths {
        if app.docs.len() >= MAX_MATERIALS {
            last_error = Some(format!("Достигнут лимит материалов ({MAX_MATERIALS})."));
            break;
        }
        add_file(app, path);
        if let Some(error) = app.error.take() {
            last_error = Some(error);
        }
    }

    let added = app.docs.len() - before;
    if added == 0 {
        app.error = Some(last_error.unwrap_or_else(|| {
            format!(
                "В папке «{}» не удалось добавить документы.",
                folder.display()
            )
        }));
        app.notice.clear();
    } else if let Some(error) = last_error {
        app.notice = format!("Из папки добавлено документов: {added}. Замечание: {error}");
        app.error = None;
    } else {
        app.notice = format!("Из папки добавлено документов: {added}.");
        app.error = None;
    }
}

fn add_file(app: &mut App, path: PathBuf) {
    if path.is_dir() {
        load_folder(app, &path);
        return;
    }

    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "material".to_string());
    let extension = extension_of(&path);
    if !ALLOWED_EXTENSIONS.contains(&extension.as_str()) {
        app.error = Some(format!(
            "Файл «{name}» не добавлен: поддерживаются только Markdown (.md), TXT (.txt) и JSON (.json)."
        ));
        return;
    }
    if app.docs.len() >= MAX_MATERIALS {
        app.error = Some(format!(
            "Достигнут лимит материалов ({MAX_MATERIALS}). Удалите часть документов, чтобы добавить новые."
        ));
        return;
    }
    if app
        .docs
        .iter()
        .any(|doc| doc.name.eq_ignore_ascii_case(&name))
    {
        app.error = Some(format!("Материал «{name}» уже добавлен."));
        return;
    }
    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) => {
            app.error = Some(format!("Не удалось прочитать файл «{name}»: {error}"));
            return;
        }
    };
    if metadata.len() > MAX_MATERIAL_BYTES as u64 {
        app.error = Some(format!(
            "Файл «{name}» превышает лимит {} КиБ и не добавлен.",
            MAX_MATERIAL_BYTES / 1024
        ));
        return;
    }
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            if text.trim().is_empty() {
                app.error = Some(format!("Файл «{name}» пуст и не добавлен."));
                return;
            }
            app.docs.push(Doc { name, text });
            app.error = None;
            app.notice.clear();
        }
        Err(error) => {
            app.error = Some(format!(
                "Не удалось прочитать файл «{name}» как текст UTF-8: {error}"
            ));
        }
    }
}

pub fn upload(app: &mut App, ui: &mut Ui) {
    header(
        ui,
        "Новый анализ",
        "Добавьте документацию, чтобы проверить готовность проекта к передаче.",
    );
    if let Some((mode_label, elapsed)) = app.running_info() {
        card(ui, PANEL, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spinner();
                ui.strong("Анализ выполняется");
            });
            ui.label("Проверяем документы…");
            ui.label(RichText::new(format!("Режим: {mode_label}")).color(MUTED));
            ui.label(
                RichText::new(format!(
                    "Прошло: {elapsed:.1} с. Запросы к DeepSeek выполняются в фоновом потоке."
                ))
                .color(MUTED)
                .size(12.0),
            );
        });
        return;
    }
    if let Some(error) = app.error.clone() {
        if state(ui, "✖ Ошибка", &error, "Скрыть") {
            app.error = None;
        }
    }
    text_input(
        ui,
        "Название проекта",
        &mut app.project,
        "Например, TaskFlow API",
    );
    text_input(ui, "Папка проекта", &mut app.folder, "Путь к папке");
    let mut picked_folder: Option<PathBuf> = None;
    let mut load_typed_folder = false;
    ui.horizontal(|ui| {
        if secondary_button(ui, "Выбрать папку") {
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                picked_folder = Some(path);
            }
        }
        load_typed_folder = secondary_button(ui, "Загрузить документы из папки");
    });
    if let Some(path) = picked_folder {
        app.folder = path.display().to_string();
        load_folder(app, &path);
    }
    if load_typed_folder {
        let folder = app.folder.trim().to_string();
        if folder.is_empty() {
            app.error = Some("Укажите путь к папке проекта.".to_string());
        } else {
            load_folder(app, Path::new(&folder));
        }
    }
    if !app.notice.is_empty() {
        ui.label(RichText::new(&app.notice).color(MUTED));
    }

    card(ui, PANEL, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("Перетащите документы сюда");
        ui.label(RichText::new("Markdown, TXT, JSON").color(MUTED));
        if secondary_button(ui, "Выбрать файлы") {
            for path in rfd::FileDialog::new()
                .add_filter("Документы", &["md", "txt", "json"])
                .pick_files()
                .unwrap_or_default()
            {
                add_file(app, path);
            }
        }
    });
    let dropped: Vec<PathBuf> = ui.ctx().input(|input| {
        input
            .raw
            .dropped_files
            .iter()
            .filter_map(|file| file.path.clone())
            .collect()
    });
    for path in dropped {
        add_file(app, path);
    }

    ui.label("Или вставьте документацию вручную");
    ui.add(
        egui::TextEdit::multiline(&mut app.manual)
            .desired_rows(4)
            .desired_width(f32::INFINITY),
    );
    if !app.manual.trim().is_empty() && secondary_button(ui, "Добавить текст") {
        let text = std::mem::take(&mut app.manual);
        if text.len() > MAX_MATERIAL_BYTES {
            app.manual = text;
            app.error = Some(format!(
                "Текст превышает лимит {} КиБ и не добавлен.",
                MAX_MATERIAL_BYTES / 1024
            ));
        } else {
            app.docs.push(Doc {
                name: format!("Текст {}.txt", app.docs.len() + 1),
                text,
            });
            app.error = None;
            app.notice.clear();
        }
    }

    if app.docs.is_empty()
        && state(
            ui,
            "Документов пока нет",
            "Добавьте файлы или откройте пример.",
            "Открыть TaskFlow API",
        )
    {
        app.load_demo();
    }

    let preview = app.preview;
    let mut toggle_preview: Option<usize> = None;
    let mut remove: Option<usize> = None;
    for (index, doc) in app.docs.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!(
                "{}  ·  {} симв.",
                doc.name,
                doc.text.chars().count()
            ));
            let preview_label = if preview == Some(index) {
                "Скрыть"
            } else {
                "Просмотреть"
            };
            if ui.small_button(preview_label).clicked() {
                toggle_preview = Some(index);
            }
            if ui.small_button("Удалить").clicked() {
                remove = Some(index);
            }
        });
        if preview == Some(index) {
            card(ui, PANEL, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(&doc.name).strong());
                egui::ScrollArea::vertical()
                    .id_source(("material_preview", index))
                    .max_height(240.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.label(RichText::new(&doc.text));
                    });
            });
        }
    }
    if let Some(index) = toggle_preview {
        app.preview = if app.preview == Some(index) {
            None
        } else {
            Some(index)
        };
    }
    if let Some(index) = remove {
        app.docs.remove(index);
        app.notice.clear();
        app.preview = match app.preview {
            Some(open) if open == index => None,
            Some(open) if open > index => Some(open - 1),
            other => other,
        };
    }

    let ready = !app.project.trim().is_empty() && !app.docs.is_empty();
    if primary_button(ui, "Запустить анализ", ready) {
        app.start();
    }
}
