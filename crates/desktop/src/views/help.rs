use crate::{
    app::{App, Screen},
    components::*,
    theme::*,
};
use eframe::egui::{RichText, Ui};

fn step_card(ui: &mut Ui, number: &str, title: &str, lines: &[&str]) {
    card(ui, PANEL, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            badge(ui, number, true);
            ui.strong(title);
        });
        for line in lines {
            ui.label(RichText::new(*line));
        }
    });
}

pub fn help(app: &mut App, ui: &mut Ui) {
    header(
        ui,
        "Инструкция",
        "Как подготовить проект и получить объяснимый отчёт о готовности к передаче.",
    );
    ui.label(
        RichText::new(
            "Handover AI проверяет комплект материалов проекта: статус, причину, проблему, последствия, рекомендацию и приоритет по каждому пункту чек-листа.",
        )
        .color(MUTED),
    );
    ui.add_space(4.0);

    step_card(
        ui,
        "1",
        "Получите API-ключ DeepSeek (необязательно)",
        &[
            "• Приложение не содержит встроенного общего ключа: каждый пользователь использует свой ключ DeepSeek или работает без ключа в детерминированном режиме (отчёт строится по правилам и подтверждениям из материалов, без сети).",
            "• Для AI-анализа получите собственный ключ в личном кабинете DeepSeek: platform.deepseek.com → API keys.",
            "• Вставьте ключ в «Настройки → DeepSeek API → API-ключ DeepSeek» и нажмите «Сохранить ключ». Ключ хранится локально в credentials.json (права 600 на Unix) и не попадает в отчёты, экспорт и логи.",
            "• Альтернатива: переменная окружения DEEPSEEK_API_KEY или файл .env в каталоге запуска. Переменная окружения имеет приоритет над сохранённым ключом. Не передавайте свой .env и credentials.json другим людям.",
        ],
    );
    step_card(
        ui,
        "2",
        "Добавьте материалы проекта",
        &[
            "• Откройте «Новый анализ» и укажите название проекта.",
            "• Добавьте файлы .md, .txt или .json: кнопкой «Выбрать файлы», перетаскиванием в окно, загрузкой из папки (корень и подпапки до 2 уровней) или вставьте текст вручную.",
            "• Что приложить: README с целью и текущим статусом, структуру исходного кода, зависимости с версиями, инструкцию установки и запуска, результаты тестирования, известные ошибки, незавершённые задачи и дальнейшие шаги.",
            "• Ограничения: до 64 материалов, до 512 КиБ каждый, только текст UTF-8. Содержимое файлов не исполняется.",
        ],
    );
    step_card(
        ui,
        "3",
        "Запустите анализ",
        &[
            "• Нажмите «Запустить анализ». Проверка выполняется в фоновом потоке, окно не блокируется.",
            "• Режим «Авто»: DeepSeek при наличии ключа, иначе детерминированная проверка. Режим по умолчанию меняется в «Настройках» (он же используется CLI).",
            "• Если DeepSeek недоступен или вернул некорректный ответ, формируется отчёт в резервном детерминированном режиме — фактический режим и причина всегда указаны в отчёте.",
        ],
    );
    step_card(
        ui,
        "4",
        "Изучите отчёт",
        &[
            "• Статусы: present (✔) — сведений достаточно; missing (✖) — материал отсутствует; unclear (?) — сведения неполные, противоречивые или содержат оговорку.",
            "• Клик по карточке пункта раскрывает требование, причину, обнаруженную проблему, последствия, рекомендацию и подтверждение из материалов.",
            "• Фильтры по статусу и приоритету помогают быстро найти критичные пробелы; «Повторить анализ» перезапускает проверку с теми же материалами.",
            "• Готовность = сумма весов пунктов present / сумма весов всех пунктов × 100%. Это оценка комплектности передаваемых материалов и не гарантия качества проекта.",
        ],
    );
    step_card(
        ui,
        "5",
        "Экспортируйте результат",
        &[
            "• В отчёте выберите формат рядом с кнопкой «Экспорт отчёта»: Markdown (.md), JSON (.json) или Текст (.txt).",
            "• Нажмите «Экспорт отчёта», укажите папку и имя файла, затем нажмите «Save». Сообщение о сохранении появится под кнопками.",
        ],
    );

    card(ui, BG, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("Проверка за минуту");
        ui.label(
            "Нажмите «Открыть TaskFlow API» — загрузятся два демо-документа. Затем нажмите «Запустить анализ» и изучите готовый отчёт.",
        );
    });

    let mut open_demo = false;
    let mut open_settings = false;
    let mut open_new = false;
    ui.horizontal(|ui| {
        open_demo = primary_button(ui, "Открыть TaskFlow API", true);
        open_settings = secondary_button(ui, "Настройки DeepSeek");
        open_new = secondary_button(ui, "Новый анализ");
    });

    card(ui, PANEL, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("Установка и запуск");
        ui.label(
            "• Linux / macOS: ./install.sh — проверит зависимости, соберёт release-версии, установит handover и handover-desktop в ~/.local/bin, создаст ярлык «Handover AI» в меню приложений и запустит Desktop, если есть графическое окружение (--no-launch отключает автозапуск).",
        );
        ui.label(
            "• Windows: powershell -ExecutionPolicy Bypass -File install.ps1 (или двойной щелчок по install.cmd) — соберёт бинарники, добавит их в PATH, создаст ярлыки «Handover AI» на рабочем столе и в меню «Пуск», проверит CLI и запустит Desktop (-NoLaunch отключает автозапуск).",
        );
        ui.label(
            "• Запуск из исходников: cargo run -p handover-desktop; CLI: cargo run -p handover-cli -- --help.",
        );
        ui.label(
            "• После установки: handover-desktop — Desktop, handover --help — CLI. CLI поддерживает те же режимы: handover analyze --input project.json --mode auto|deterministic|ai --output report.json.",
        );
        ui.label(
            RichText::new(format!(
                "• На этой машине: файл настроек {}; ключ (если сохранён) {}.",
                app.config_path, app.credentials_path
            ))
            .color(MUTED)
            .size(12.0),
        );
    });

    ui.label(
        RichText::new(
            "Подробная документация: README.md, DESIGN_INTEGRATION.md и TECHNICAL_ARCHITECTURE.md в репозитории проекта.",
        )
        .color(MUTED)
        .size(12.0),
    );

    if open_demo {
        app.load_demo();
        app.screen = Screen::New;
    }
    if open_settings {
        app.screen = Screen::Settings;
    }
    if open_new {
        app.screen = Screen::New;
    }
}
