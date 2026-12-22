//! Демонстрационные проекты для проверки продукта и тестов.
//!
//! * [`ExampleKind::Full`] — полный комплект материалов (все 9 пунктов present).
//! * [`ExampleKind::Incomplete`] — неполный комплект (описана только цель).
//! * [`ExampleKind::Unclear`] — неоднозначный комплект (темы упомянуты без конкретики).
//! * [`taskflow_project`] — пример из дизайнерского прототипа (TaskFlow API).

use crate::models::{Project, ProjectMaterial};

/// Вид демонстрационного проекта.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExampleKind {
    Full,
    Incomplete,
    Unclear,
}

impl ExampleKind {
    /// Все виды примеров.
    pub const ALL: [ExampleKind; 3] = [
        ExampleKind::Full,
        ExampleKind::Incomplete,
        ExampleKind::Unclear,
    ];

    /// Разобрать значение из CLI (`full`, `incomplete`, `unclear`).
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "full" | "complete" => Some(ExampleKind::Full),
            "incomplete" => Some(ExampleKind::Incomplete),
            "unclear" => Some(ExampleKind::Unclear),
            _ => None,
        }
    }

    /// Имя для CLI и имён файлов.
    pub fn as_str(self) -> &'static str {
        match self {
            ExampleKind::Full => "full",
            ExampleKind::Incomplete => "incomplete",
            ExampleKind::Unclear => "unclear",
        }
    }

    /// Подпись для интерфейса.
    pub fn label(self) -> &'static str {
        match self {
            ExampleKind::Full => "Полный комплект",
            ExampleKind::Incomplete => "Неполный комплект",
            ExampleKind::Unclear => "Неоднозначный комплект",
        }
    }
}

/// Вернуть демонстрационный проект выбранного вида.
pub fn demo_project(kind: ExampleKind) -> Project {
    match kind {
        ExampleKind::Full => full_project(),
        ExampleKind::Incomplete => incomplete_project(),
        ExampleKind::Unclear => unclear_project(),
    }
}

/// Проект из дизайнерского прототипа: короткий README и INSTALL без деталей.
pub fn taskflow_project() -> Project {
    Project {
        name: "TaskFlow API".to_string(),
        description: String::new(),
        materials: vec![
            ProjectMaterial::new("README.md", "# TaskFlow API\nСервис управления задачами."),
            ProjectMaterial::new("INSTALL.md", "cargo build\ncargo run"),
        ],
    }
}

fn full_project() -> Project {
    Project {
        name: "Atlas CRM API".to_string(),
        description:
            "REST API для управления клиентами и сделками малого бизнеса (демонстрационный полный комплект)."
                .to_string(),
        materials: vec![
            ProjectMaterial::new("README.md", FULL_README),
            ProjectMaterial::new("TESTING.md", FULL_TESTING),
            ProjectMaterial::new("KNOWN_ISSUES.md", FULL_KNOWN_ISSUES),
            ProjectMaterial::new("ROADMAP.md", FULL_ROADMAP),
        ],
    }
}

const FULL_README: &str = r#"# Atlas CRM API

## Цель проекта
Atlas CRM API — сервис для управления клиентами и сделками малого бизнеса. Он позволяет командам продаж вести клиентскую базу, фиксировать договорённости и контролировать этапы сделок.

## Текущий статус
Проект находится на стадии MVP: базовый функционал реализован и работает. Реализованы модули клиентов, сделок и отчётов. Модуль интеграции с почтой пока не реализован.

## Исходный код
Репозиторий: https://github.com/example/atlas-crm
Структура проекта:
- `crates/api` — HTTP-сервер, точка входа `src/main.rs`
- `crates/domain` — бизнес-логика и модели
- `crates/storage` — работа с PostgreSQL

## Зависимости
- Rust 1.78 (cargo 1.78)
- PostgreSQL 15
- Redis 7
- Крейты: axum 0.7, sqlx 0.7, tokio 1.38, serde 1.0

## Установка и запуск
1. Установите Rust 1.78 и PostgreSQL 15.
2. Склонируйте репозиторий: `git clone https://github.com/example/atlas-crm`.
3. Создайте файл `.env` на основе `.env.example` и укажите `DATABASE_URL` и `REDIS_URL`.
4. Соберите проект командой `cargo build`.
5. Запустите сервис командой `cargo run`.
"#;

const FULL_TESTING: &str = r#"# Результаты тестирования

Дата прогона: 2026-12-10.

- Команда запуска: `cargo test`.
- Результат: все 42 теста прошли успешно, ошибок нет.
- Покрытие: 81% (`cargo llvm-cov`).
- Ручные сценарии создания клиента и сделки пройдены.
"#;

const FULL_KNOWN_ISSUES: &str = r#"# Известные ошибки и ограничения

- Известная ошибка: при одновременном редактировании сделки двумя пользователями возникает конфликт версий (issue #42). Обходной путь: обновить страницу.
- Ограничение: отчёты строятся только за последние 90 дней.
- Известная проблема: экспорт в CSV не поддерживает кириллицу.
"#;

const FULL_ROADMAP: &str = r#"# Незавершённые задачи и дальнейшие шаги

## Незавершённые задачи
- [ ] Реализовать интеграцию с почтой.
- [ ] Добавить экспорт отчётов в XLSX.
- [ ] Исправить ошибку конфликта версий (issue #42).

## Дальнейшие шаги
1. Добавить интеграцию с платёжным провайдером.
2. Улучшить производительность отчётов и расширить покрытие тестами до 90%.
3. Подготовить релиз версии 1.0 и миграцию на Kubernetes.
"#;

fn incomplete_project() -> Project {
    Project {
        name: "QuickNotes CLI".to_string(),
        description: String::new(),
        materials: vec![ProjectMaterial::new("README.md", INCOMPLETE_README)],
    }
}

const INCOMPLETE_README: &str = r#"# QuickNotes CLI

QuickNotes — консольная утилита для быстрых заметок в терминале. Она позволяет пользователям создавать, искать и удалять заметки.

## Возможности
- создание заметок;
- поиск по тексту;
- хранение в локальном файле.
"#;

fn unclear_project() -> Project {
    Project {
        name: "PixelBoard".to_string(),
        description: "Учебный проект доски задач.".to_string(),
        materials: vec![ProjectMaterial::new("README.md", UNCLEAR_README)],
    }
}

const UNCLEAR_README: &str = r#"# PixelBoard

## Цель проекта
Цель проекта — доска задач для совместной работы.

## Текущий статус
Проект находится в разработке.

## Исходный код
Код опубликован в репозитории.

## Зависимости
У проекта есть зависимости.

## Установка
Инструкция по установке будет добавлена позже.

## Тестирование
Тесты запускались, но результаты не сохранились.

## Известные ошибки
Интерфейс работает неправильно.

## Незавершённые задачи
Осталось доделать некоторые задачи.

## Дальнейшие шаги
В будущем проект будет развиваться.
"#;
