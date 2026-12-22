//! Определения чек-листа Handover AI.
//!
//! Чек-лист — единый источник требований для детерминированной проверки,
//! AI-промпта, CLI-команды `checklist` и интерфейса.

use crate::models::{ChecklistItem, Priority};
use std::sync::LazyLock;

static CHECKLIST: LazyLock<Vec<ChecklistItem>> = LazyLock::new(build_checklist);

/// Публичный доступ к пунктам чек-листа.
pub fn checklist() -> &'static [ChecklistItem] {
    CHECKLIST.as_slice()
}

/// Найти пункт чек-листа по идентификатору.
pub fn checklist_item(id: &str) -> Option<&'static ChecklistItem> {
    CHECKLIST.iter().find(|item| item.id == id)
}

fn item(
    id: &str,
    title: &str,
    category: &str,
    description: &str,
    priority: Priority,
) -> ChecklistItem {
    ChecklistItem {
        id: id.to_string(),
        title: title.to_string(),
        category: category.to_string(),
        description: description.to_string(),
        required: true,
        weight: 1.0,
        default_priority: priority,
    }
}

fn build_checklist() -> Vec<ChecklistItem> {
    vec![
        item(
            "project_goal",
            "Цель проекта",
            "Контекст",
            "Описано, какую проблему решает проект, для кого он предназначен и какую ценность даёт.",
            Priority::High,
        ),
        item(
            "current_status",
            "Текущий статус",
            "Контекст",
            "Указано текущее состояние проекта: что уже реализовано, что работает и на какой стадии находится проект.",
            Priority::High,
        ),
        item(
            "source_code",
            "Исходный код",
            "Код и запуск",
            "Указано, где находится исходный код (репозиторий или структура файлов) и из каких модулей и компонентов состоит проект.",
            Priority::Critical,
        ),
        item(
            "dependencies",
            "Зависимости",
            "Код и запуск",
            "Перечислены зависимости проекта (языки, библиотеки, сервисы) с версиями или способом установки.",
            Priority::Critical,
        ),
        item(
            "install_run",
            "Инструкция установки и запуска",
            "Код и запуск",
            "Есть пошаговая инструкция установки, настройки и команды запуска проекта.",
            Priority::Critical,
        ),
        item(
            "testing",
            "Результаты тестирования",
            "Качество",
            "Описаны проведённые проверки: какие тесты запускались, их результаты и покрытие.",
            Priority::High,
        ),
        item(
            "known_issues",
            "Известные ошибки",
            "Качество",
            "Перечислены известные ошибки, ограничения и обходные пути.",
            Priority::High,
        ),
        item(
            "unfinished_tasks",
            "Незавершённые задачи",
            "Планы",
            "Перечислены незавершённые задачи и то, что осталось сделать.",
            Priority::Medium,
        ),
        item(
            "next_steps",
            "Дальнейшие шаги",
            "Планы",
            "Описаны дальнейшие шаги развития проекта.",
            Priority::Medium,
        ),
    ]
}
