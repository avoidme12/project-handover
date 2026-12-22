use crate::{
    app::{App, Doc},
    components::*,
    theme::*,
};
use eframe::egui::{self, RichText, Ui};
use handover_core::limits::{MAX_MATERIALS, MAX_MATERIAL_BYTES};
use std::path::{Path, PathBuf};

const ALLOWED_EXTENSIONS: [&str; 3] = ["md", "txt", "json"];
/// Максимальная глубина обхода подпапок при импорте из каталога
/// (0 — только файлы в корне папки, 2 — плюс два уровня вложенности).
const MAX_SCAN_DEPTH: usize = 2;
/// Служебные и тяжёлые каталоги, которые не нужно обходить.
const SKIPPED_DIRS: [&str; 9] = [
    "target",
    "node_modules",
    ".git",
    "vendor",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
];

fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Результат сканирования папки: найденные материалы и описание элементов,
/// которые не удалось прочитать (они не должны прерывать весь импорт).
#[derive(Debug, Default, PartialEq, Eq)]
struct FolderScan {
    paths: Vec<PathBuf>,
    skipped: Vec<String>,
}

/// Собрать поддерживаемые материалы из папки: файлы в корне и в подпапках
/// до `max_depth` уровней. Скрытые и служебные каталоги пропускаются,
/// результат детерминированно отсортирован. Нечитаемые вложенные каталоги
/// не прерывают сканирование: они попадают в `skipped` как предупреждения.
fn collect_material_paths(folder: &Path, max_depth: usize) -> std::io::Result<FolderScan> {
    let mut scan = FolderScan::default();
    // Ошибка чтения самой выбранной папки — фатальна и возвращается наверх.
    collect_dir(folder, folder, 0, max_depth, &mut scan)?;
    scan.paths.sort();
    Ok(scan)
}

fn collect_dir(
    root: &Path,
    dir: &Path,
    depth: usize,
    max_depth: usize,
    scan: &mut FolderScan,
) -> std::io::Result<()> {
    let mut entries: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        match entry {
            Ok(entry) => entries.push(entry.path()),
            Err(error) => scan
                .skipped
                .push(format!("{}: {error}", relative_display(root, dir))),
        }
    }
    entries.sort();
    for path in entries {
        if path.is_file() {
            if ALLOWED_EXTENSIONS.contains(&extension_of(&path).as_str()) {
                scan.paths.push(path);
            }
        } else if path.is_dir() && depth < max_depth {
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            let lower = name.to_ascii_lowercase();
            let hidden = name.starts_with('.');
            let skipped = SKIPPED_DIRS.contains(&lower.as_str());
            if !hidden && !skipped {
                if let Err(error) = collect_dir(root, &path, depth + 1, max_depth, scan) {
                    // Недоступный подкаталог (например, EACCES) пропускаем,
                    // продолжая импорт остальных материалов.
                    scan.skipped
                        .push(format!("{}: {error}", relative_display(root, &path)));
                }
            }
        }
    }
    Ok(())
}

fn relative_display(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    if relative.as_os_str().is_empty() {
        ".".to_string()
    } else {
        relative.display().to_string()
    }
}

/// Подобрать свободное имя для материала, добавленного вручную: после
/// удаления документов простой счётчик по количеству мог бы дать дубликат.
fn next_manual_name(docs: &[Doc]) -> String {
    let mut index = docs.len() + 1;
    loop {
        let name = format!("Текст {index}.txt");
        if !docs.iter().any(|doc| doc.name.eq_ignore_ascii_case(&name)) {
            return name;
        }
        index += 1;
    }
}

fn load_folder(app: &mut App, folder: &Path) {
    let scan = match collect_material_paths(folder, MAX_SCAN_DEPTH) {
        Ok(scan) => scan,
        Err(error) => {
            app.error = Some(format!(
                "Не удалось открыть папку «{}»: {error}",
                folder.display()
            ));
            return;
        }
    };

    if scan.paths.is_empty() {
        let mut message = format!(
            "В папке «{}» (включая подпапки до {MAX_SCAN_DEPTH} уровней) не найдено файлов Markdown (.md), TXT или JSON.",
            folder.display()
        );
        if !scan.skipped.is_empty() {
            message.push_str(&format!(
                " Пропущены недоступные элементы: {}.",
                scan.skipped.join("; ")
            ));
        }
        app.error = Some(message);
        return;
    }

    let mut notes: Vec<String> = Vec::new();
    if !scan.skipped.is_empty() {
        notes.push(format!(
            "пропущены недоступные элементы: {}",
            scan.skipped.join("; ")
        ));
    }

    let before = app.docs.len();
    app.error = None;
    let mut last_error: Option<String> = None;
    for path in scan.paths {
        if app.docs.len() >= MAX_MATERIALS {
            last_error = Some(format!("Достигнут лимит материалов ({MAX_MATERIALS})."));
            break;
        }
        add_file(app, path);
        if let Some(error) = app.error.take() {
            last_error = Some(error);
        }
    }
    if let Some(error) = last_error {
        notes.push(error);
    }

    let added = app.docs.len() - before;
    if added == 0 {
        let detail = if notes.is_empty() {
            format!(
                "В папке «{}» не удалось добавить документы.",
                folder.display()
            )
        } else {
            format!(
                "В папке «{}» не удалось добавить документы: {}.",
                folder.display(),
                notes.join("; ")
            )
        };
        app.error = Some(detail);
        app.notice.clear();
    } else {
        app.notice = if notes.is_empty() {
            format!("Из папки добавлено документов: {added}.")
        } else {
            format!(
                "Из папки добавлено документов: {added}. Замечание: {}.",
                notes.join("; ")
            )
        };
        app.project_dir = Some(folder.display().to_string());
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
        app.error = Some(format!(
            "Материал «{name}» уже добавлен (файл {}).",
            path.display()
        ));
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
            let name = next_manual_name(&app.docs);
            app.docs.push(Doc { name, text });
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
            let is_markdown = crate::markdown::is_markdown_name(&doc.name);
            card(ui, PANEL, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&doc.name).strong());
                    if is_markdown {
                        badge(ui, "Markdown · предпросмотр", false);
                    } else {
                        badge(ui, "Исходный текст", false);
                    }
                });
                egui::ScrollArea::vertical()
                    .id_source(("material_preview", index))
                    .max_height(380.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if is_markdown {
                            crate::markdown::render_markdown(ui, &doc.text);
                        } else {
                            ui.label(RichText::new(&doc.text).monospace().size(12.5).color(TEXT));
                        }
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
        if app.docs.is_empty() {
            app.project_dir = None;
        }
    }

    ui.add_space(4.0);
    ui.checkbox(
        &mut app.build_check,
        "Проверить синтаксис, сборку и компиляцию",
    )
    .on_hover_text("Запускает разрешённые команды сборки в папке проекта с тайм-аутом 180 с");
    if app.build_check {
        let hint = if app.project_dir.is_some() {
            "После анализа в папке проекта будут запущены разрешённые команды проверки (JSON/JS/Python/shell-синтаксис, cargo build, tsc, npm run build, cmake). Ошибки попадут в отчёт."
        } else {
            "Чтобы проверить синтаксис и сборку, загрузите документы из папки проекта (кнопки «Выбрать папку» или «Загрузить документы из папки»)."
        };
        ui.label(RichText::new(hint).color(MUTED).size(12.0));
    }

    let ready = !app.project.trim().is_empty() && !app.docs.is_empty();
    if primary_button(ui, "Запустить анализ", ready) {
        app.start();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let unique = format!(
            "handover-desktop-test-{label}-{}-{}",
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

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("создать каталог");
        }
        std::fs::write(path, content).expect("записать файл");
    }

    #[test]
    fn manual_names_do_not_collide_after_deletion() {
        assert_eq!(next_manual_name(&[]), "Текст 1.txt");
        let docs = vec![
            Doc {
                name: "Текст 1.txt".to_string(),
                text: "a".to_string(),
            },
            Doc {
                name: "Текст 2.txt".to_string(),
                text: "b".to_string(),
            },
        ];
        assert_eq!(next_manual_name(&docs), "Текст 3.txt");
        // После удаления «Текст 1.txt» остаётся «Текст 2.txt»: новое имя
        // не должно совпасть с существующим.
        let docs = vec![Doc {
            name: "Текст 2.txt".to_string(),
            text: "b".to_string(),
        }];
        assert_eq!(next_manual_name(&docs), "Текст 3.txt");
    }

    #[test]
    fn folder_scan_is_recursive_bounded_and_skips_service_dirs() {
        let dir = temp_dir("scan");
        write_file(&dir.join("README.md"), "# Readme");
        write_file(&dir.join("data.json"), "{}");
        write_file(&dir.join("image.png"), "not a document");
        write_file(&dir.join("docs").join("guide.md"), "# Guide");
        write_file(&dir.join("docs").join("deep").join("notes.txt"), "Заметки");
        write_file(
            &dir.join("docs")
                .join("deep")
                .join("deeper")
                .join("ignored.md"),
            "Слишком глубоко",
        );
        write_file(&dir.join("target").join("build.md"), "Служебный каталог");
        write_file(
            &dir.join("node_modules").join("pkg").join("readme.md"),
            "Зависимости",
        );
        write_file(&dir.join(".hidden").join("secret.md"), "Скрытый каталог");

        let scan = collect_material_paths(&dir, MAX_SCAN_DEPTH).expect("скан папки");
        assert!(scan.skipped.is_empty(), "{:?}", scan.skipped);
        let mut relative: Vec<String> = scan
            .paths
            .iter()
            .map(|path| {
                path.strip_prefix(&dir)
                    .unwrap_or(path)
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        relative.sort();
        let mut expected = vec![
            "README.md".to_string(),
            "data.json".to_string(),
            "docs/guide.md".to_string(),
            "docs/deep/notes.txt".to_string(),
        ];
        expected.sort();
        assert_eq!(relative, expected);

        // Нулевая глубина — только файлы в корне папки.
        let root_only = collect_material_paths(&dir, 0).expect("скан без вложенности");
        let mut root_names: Vec<String> = root_only
            .paths
            .iter()
            .map(|path| {
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string()
            })
            .collect();
        root_names.sort();
        assert_eq!(
            root_names,
            vec!["README.md".to_string(), "data.json".to_string()]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn folder_scan_skips_unreadable_subdirectories() {
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_dir("scan-permissions");
        write_file(&dir.join("README.md"), "# Readme");
        write_file(&dir.join("docs").join("guide.md"), "# Guide");
        let locked = dir.join("docs").join("locked");
        write_file(&locked.join("secret.md"), "# Недоступный документ");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))
            .expect("ограничить права на подкаталог");

        // Под root (или при наличии ACL) каталог всё равно читается —
        // тогда проверять пропуск недоступного каталога бессмысленно.
        let unreadable = std::fs::read_dir(&locked).is_err();
        let scan = collect_material_paths(&dir, MAX_SCAN_DEPTH).expect("скан не должен падать");
        let _ = std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755));

        if unreadable {
            let mut names: Vec<String> = scan
                .paths
                .iter()
                .map(|path| {
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string()
                })
                .collect();
            names.sort();
            assert_eq!(names, vec!["README.md".to_string(), "guide.md".to_string()]);
            assert!(
                scan.skipped.iter().any(|item| item.contains("locked")),
                "недоступный каталог должен попасть в предупреждения: {:?}",
                scan.skipped
            );
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
