//! Детерминированная проверка материалов проекта.
//!
//! Проверка не ограничивается наличием файлов: материалы разбиваются на
//! разделы по заголовкам Markdown, для каждого пункта чек-листа ищутся
//! смысловые признаки в содержимом (в русских и английских формулировках),
//! проверяются полнота, оговорки и противоречия. Каждый вывод сопровождается
//! подтверждением (цитатой или указанием на отсутствие сведений).
//!
//! Детерминированный режим не заменяет смысловой анализ DeepSeek: это
//! прозрачный резерв, который всегда доступен без сети и ключей.

use crate::checklist::checklist;
use crate::limits::{
    MAX_DESCRIPTION_CHARS, MAX_MATERIALS, MAX_MATERIAL_BYTES, MAX_MATERIAL_NAME_CHARS,
    MAX_PROJECT_NAME_CHARS,
};
use crate::models::{
    AnalysisResult, ChecklistItem, Issue, MaterialStatus, Priority, Project, ProjectMaterial,
    Recommendation, ResultSource,
};
use std::collections::{HashMap, HashSet};

/// Ошибки валидации входных данных проекта.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", .0.join(" "))]
pub struct ValidationError(pub Vec<String>);

impl ValidationError {
    /// Список сообщений об ошибках.
    pub fn messages(&self) -> &[String] {
        &self.0
    }
}

/// Проверить структуру проекта: обязательные поля, пустые значения, лимиты,
/// дубликаты материалов.
pub fn validate_project(project: &Project) -> Result<(), ValidationError> {
    let mut errors: Vec<String> = Vec::new();

    let name = project.name.trim();
    if name.is_empty() {
        errors.push("Не указано название проекта.".to_string());
    } else if name.chars().count() > MAX_PROJECT_NAME_CHARS {
        errors.push(format!(
            "Название проекта слишком длинное: {} символов (максимум {MAX_PROJECT_NAME_CHARS}).",
            name.chars().count()
        ));
    }
    if project.description.chars().count() > MAX_DESCRIPTION_CHARS {
        errors.push(format!(
            "Описание проекта слишком длинное: {} символов (максимум {MAX_DESCRIPTION_CHARS}).",
            project.description.chars().count()
        ));
    }

    if project.materials.is_empty() {
        errors.push("Не добавлено ни одного материала.".to_string());
    } else if project.materials.len() > MAX_MATERIALS {
        errors.push(format!(
            "Слишком много материалов: {} (максимум {MAX_MATERIALS}).",
            project.materials.len()
        ));
    }

    let mut seen: HashMap<String, usize> = HashMap::new();
    for (index, material) in project.materials.iter().enumerate() {
        let number = index + 1;
        let material_name = material.name.trim();
        let label = if material_name.is_empty() {
            format!("№{number}")
        } else {
            format!("«{}»", truncate_chars(material_name, 80))
        };

        if material_name.is_empty() {
            errors.push(format!("Материал №{number} не имеет имени."));
        } else {
            if material_name.chars().count() > MAX_MATERIAL_NAME_CHARS {
                errors.push(format!(
                    "Имя материала {label} слишком длинное (максимум {MAX_MATERIAL_NAME_CHARS} символов)."
                ));
            }
            let key = material_name.to_lowercase();
            if let Some(previous) = seen.get(&key) {
                errors.push(format!(
                    "Материал {label} добавлен несколько раз (№{} и №{number}).",
                    previous + 1
                ));
            } else {
                seen.insert(key, index);
            }
        }

        if material.content.trim().is_empty() {
            errors.push(format!(
                "Материал {label} пуст — удалите его или добавьте содержимое."
            ));
        }
        if material.content.len() > MAX_MATERIAL_BYTES {
            errors.push(format!(
                "Материал {label} превышает лимит {} КиБ.",
                MAX_MATERIAL_BYTES / 1024
            ));
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(ValidationError(errors))
    }
}

// ---------------------------------------------------------------------------
// Правила детерминированной проверки
// ---------------------------------------------------------------------------

struct SignalGroup {
    /// Что именно проверяет группа признаков.
    label: &'static str,
    /// Ключевые фразы (в нижнем регистре), любой из которых достаточно.
    keywords: &'static [&'static str],
    /// Учитывать ли номера версий вида `1.78` или `v2`.
    version_marker: bool,
}

const fn g(label: &'static str, keywords: &'static [&'static str]) -> SignalGroup {
    SignalGroup {
        label,
        keywords,
        version_marker: false,
    }
}

const fn gv(label: &'static str, keywords: &'static [&'static str]) -> SignalGroup {
    SignalGroup {
        label,
        keywords,
        version_marker: true,
    }
}

struct Rule {
    id: &'static str,
    /// Фрагменты заголовков разделов/имён файлов, относящихся к пункту.
    aliases: &'static [&'static str],
    /// Обязательные группы признаков для статуса present.
    groups: &'static [SignalGroup],
    /// Оговорки, которые переводят пункт в unclear.
    negative: &'static [&'static str],
    /// Положительные формулировки, конфликтующие с оговоркой (противоречие).
    positive_result: &'static [&'static str],
    /// Явные формулировки, подтверждающие выполнение требования.
    complete_negative: &'static [&'static str],
    /// Последствия, если сведения отсутствуют или неполны.
    impact: &'static str,
    /// Рекомендация по умолчанию.
    recommendation: &'static str,
}

static RULES: &[Rule] = &[
    Rule {
        id: "project_goal",
        aliases: &[
            "цель",
            "назначен",
            "о проекте",
            "описание проекта",
            "purpose",
            "goal",
            "about",
            "overview",
        ],
        groups: &[
            g(
                "назначение проекта",
                &[
                    "цель",
                    "назначен",
                    "предназначен",
                    "сервис для",
                    "сервис управления",
                    "инструмент для",
                    "приложение для",
                    "утилита для",
                    "платформа для",
                    "система для",
                    "библиотека для",
                    "позволяет",
                    "purpose",
                    "goal",
                    "designed to",
                    "aims to",
                    "allows",
                    "service for",
                    "tool for",
                    "application for",
                ],
            ),
            g(
                "польза и пользователи",
                &[
                    "пользовател",
                    "команд",
                    "бизнес",
                    "решает проблем",
                    "для кого",
                    "ценност",
                    "сценари",
                    "users",
                    "audience",
                    "use case",
                    "problem",
                    "customer",
                ],
            ),
        ],
        negative: &[],
        positive_result: &[],
        complete_negative: &[],
        impact: "Новая команда не поймёт, зачем нужен проект и какие задачи он должен решать, и может неверно расставить приоритеты развития.",
        recommendation: "Опишите в README, какую проблему решает проект, для кого он предназначен и какую пользу приносит.",
    },
    Rule {
        id: "current_status",
        aliases: &["статус", "состояние", "текущее", "status", "state", "progress", "прогресс"],
        groups: &[
            g(
                "описание стадии или статуса",
                &[
                    "статус",
                    "состояние",
                    "стадия",
                    "готовност",
                    "реализован",
                    "работает",
                    "прототип",
                    "mvp",
                    "в разработке",
                    "завершен",
                    "завершён",
                    "status",
                    "current state",
                    "implemented",
                    "in progress",
                    "production",
                    "release",
                    "версия",
                ],
            ),
            g(
                "что реализовано и что осталось",
                &[
                    "готов",
                    "реализован",
                    "не реализован",
                    "осталось",
                    "функционал",
                    "модул",
                    "features",
                    "completed",
                    "remaining",
                    "done",
                    "works",
                    "поддерживает",
                    "работает",
                    "пока не",
                    "завершен",
                    "завершён",
                ],
            ),
        ],
        negative: &[],
        positive_result: &[],
        complete_negative: &[],
        impact: "Команда не сможет понять, что уже работает, а что находится в процессе, и будет вынуждена проверять это вручную.",
        recommendation: "Укажите текущую стадию проекта и перечислите, какие модули или функции уже реализованы, а какие ещё нет.",
    },
    Rule {
        id: "source_code",
        aliases: &[
            "исходн",
            "структура проекта",
            "структура репозитория",
            "репозитор",
            "архитектур",
            "source code",
            "repository",
            "structure",
            "architecture",
            "код",
        ],
        groups: &[
            g(
                "ссылка на репозиторий или исходники",
                &[
                    "github.com",
                    "gitlab",
                    "bitbucket",
                    "репозитор",
                    "исходный код",
                    "source code",
                    "исходники",
                    "код доступен",
                    "код опубликован",
                    "код лежит",
                    "код расположен",
                ],
            ),
            g(
                "структура кода и модули",
                &[
                    "src/",
                    "crates/",
                    "main.rs",
                    "lib.rs",
                    "app.rs",
                    "модул",
                    "компонент",
                    "точка входа",
                    "entry point",
                    "структура проекта",
                    "структура репозитория",
                    "основные файлы",
                    "module",
                    "crate",
                    "package",
                    "каталог",
                    "директор",
                    "папк",
                ],
            ),
        ],
        negative: &[],
        positive_result: &[],
        complete_negative: &[],
        impact: "Новая команда не найдёт исходный код или не поймёт, с каких файлов и модулей начинать изучение проекта.",
        recommendation: "Добавьте ссылку на репозиторий и краткую структуру проекта: основные каталоги, модули и точки входа.",
    },
    Rule {
        id: "dependencies",
        aliases: &[
            "зависимост",
            "requirements",
            "dependencies",
            "стек",
            "технологи",
            "stack",
            "окружение",
            "environment",
        ],
        groups: &[
            g(
                "перечень зависимостей",
                &[
                    "зависимост",
                    "dependencies",
                    "requirements.txt",
                    "cargo.toml",
                    "package.json",
                    "pyproject",
                    "go.mod",
                    "poetry",
                    "библиотек",
                    "крейт",
                    "пакет",
                    "инструмент",
                    "окружение",
                ],
            ),
            gv(
                "версии или способ установки",
                &[
                    "версия",
                    "версии",
                    "version",
                    "toolchain",
                    "msrv",
                    ">=",
                    "==",
                    "pip install",
                    "npm install",
                    "apt install",
                    "brew install",
                    "cargo add",
                    "cargo install",
                    "docker",
                ],
            ),
        ],
        negative: &[],
        positive_result: &[],
        complete_negative: &[],
        impact: "Без списка зависимостей и версий проект не удастся воспроизводимо собрать на чистом окружении.",
        recommendation: "Перечислите языки, библиотеки, сервисы и их версии; приложите манифест зависимостей или команды установки.",
    },
    Rule {
        id: "install_run",
        aliases: &[
            "установ",
            "запуст",
            "install",
            "run",
            "быстрый старт",
            "quick start",
            "getting started",
            "развёртыван",
            "развертыван",
            "setup",
            "настройк",
        ],
        groups: &[
            g(
                "раздел об установке или запуске",
                &[
                    "установ",
                    "install",
                    "setup",
                    "настройк",
                    "склонир",
                    "clone",
                    "требования",
                    "prerequisites",
                    "перед запуском",
                    "запуст",
                ],
            ),
            g(
                "команды установки и запуска",
                &[
                    "cargo run",
                    "cargo build",
                    "npm run",
                    "npm start",
                    "yarn ",
                    "pnpm ",
                    "python ",
                    "python3 ",
                    "uvicorn",
                    "gunicorn",
                    "docker run",
                    "docker compose",
                    "docker-compose",
                    "make run",
                    "make build",
                    "go run",
                    "dotnet run",
                    "java -jar",
                    "запустите",
                    "выполните",
                    "run the",
                    "start the",
                ],
            ),
        ],
        negative: &[],
        positive_result: &[],
        complete_negative: &[],
        impact: "Новая команда не сможет локально собрать и запустить проект, что затянет ввод в работу и замедлит исправление ошибок.",
        recommendation: "Добавьте пошаговую инструкцию: подготовка окружения, установка зависимостей, настройка и точные команды запуска.",
    },
    Rule {
        id: "testing",
        aliases: &[
            "тест",
            "testing",
            "tests",
            "test",
            "qa",
            "проверк",
            "верификац",
        ],
        groups: &[
            g(
                "упоминание тестов или проверок",
                &["тест", "test", "pytest", "jest", "cargo test", "qa", "проверк"],
            ),
            g(
                "результаты, статус или покрытие",
                &[
                    "прошли",
                    "пройден",
                    "pass",
                    "passed",
                    "failed",
                    "успешно",
                    "покрыти",
                    "coverage",
                    "результат",
                    "отчёт о тестировании",
                    "test report",
                    "%",
                    "ошибок нет",
                    "зелен",
                ],
            ),
        ],
        negative: &[
            "не проводил",
            "не запускал",
            "не выполн",
            "не сохранил",
            "нет результатов",
            "тесты отсутствуют",
            "not run",
            "not tested",
            "no tests",
            "never run",
        ],
        positive_result: &[
            "прошли",
            "пройден",
            "passed",
            "успешно",
            "покрыти",
            "coverage",
            "%",
            "ошибок нет",
        ],
        complete_negative: &[],
        impact: "Без результатов тестирования нельзя оценить надёжность текущей версии и понять, какие сценарии уже проверены.",
        recommendation: "Укажите, как запускать тесты, и приложите результаты последнего прогона: количество тестов, статус и покрытие.",
    },
    Rule {
        id: "known_issues",
        aliases: &[
            "известн",
            "ошибк",
            "баг",
            "проблем",
            "ограничен",
            "known issues",
            "limitations",
            "bugs",
            "issues",
        ],
        groups: &[
            g(
                "упоминание известных ошибок или ограничений",
                &[
                    "известн",
                    "ошибк",
                    "баг",
                    "проблем",
                    "ограничен",
                    "known issue",
                    "bug",
                    "limitation",
                    "defect",
                    "не работает",
                    "падает",
                    "workaround",
                    "обходной путь",
                ],
            ),
            g(
                "конкретные проблемы или обходные пути",
                &[
                    "не работает",
                    "падает",
                    "ошибка при",
                    "возникает",
                    "воспроизвод",
                    "шаги для",
                    "issue #",
                    "bug #",
                    "обходной путь",
                    "workaround",
                    "не поддерживает",
                    "приводит к",
                    "проявляется",
                    "теряются данные",
                    "некорректно",
                ],
            ),
        ],
        negative: &[
            "известных ошибок нет",
            "известные ошибки отсутствуют",
            "no known issues",
            "known issues: none",
            "known issues — none",
        ],
        positive_result: &[],
        complete_negative: &[],
        impact: "Команда потратит время на диагностику уже известных дефектов и может принять их за регрессию после изменений.",
        recommendation: "Опишите известные ошибки и ограничения: симптомы, условия воспроизведения и обходные пути, если они есть.",
    },
    Rule {
        id: "unfinished_tasks",
        aliases: &[
            "незаверш",
            "недоделан",
            "осталось",
            "todo",
            "unfinished",
            "remaining",
            "wip",
            "незакрыт",
            "бэклог",
            "backlog",
            "открытые задачи",
        ],
        groups: &[
            g(
                "упоминание незавершённых задач",
                &[
                    "незаверш",
                    "недоделан",
                    "доделать",
                    "осталось",
                    "todo",
                    "в работе",
                    "не реализован",
                    "не готов",
                    "unfinished",
                    "remaining",
                    "in progress",
                    "not implemented",
                    "pending",
                    "wip",
                    "открытые задачи",
                ],
            ),
            g(
                "конкретный перечень оставшихся работ",
                &[
                    "реализовать",
                    "добавить",
                    "добавьте",
                    "исправить",
                    "внедрить",
                    "улучшить",
                    "расширить",
                    "завершить",
                    "настроить",
                    "перенести",
                    "обновить",
                    "интеграц",
                    "оплат",
                    "уведомл",
                    "экспорт",
                    "implement",
                    "fix",
                    "add ",
                    "feature",
                    "endpoint",
                ],
            ),
        ],
        negative: &[],
        positive_result: &[],
        complete_negative: &[
            "незавершённых задач нет",
            "незавершенных задач нет",
            "все задачи выполнены",
            "no unfinished tasks",
            "all tasks completed",
        ],
        impact: "Новая команда может не знать, какие работы уже начаты и что осталось сделать, и потратит время на повторное планирование.",
        recommendation: "Перечислите незавершённые задачи с кратким описанием и текущим состоянием каждой из них.",
    },
    Rule {
        id: "next_steps",
        aliases: &[
            "дальнейш",
            "следующ",
            "план",
            "развити",
            "roadmap",
            "next steps",
            "future",
            "перспектив",
            "будущ",
        ],
        groups: &[
            g(
                "упоминание планов и дальнейшего развития",
                &[
                    "дальнейш",
                    "следующ",
                    "план",
                    "роадмап",
                    "roadmap",
                    "next step",
                    "future",
                    "развити",
                    "развива",
                    "перспектив",
                    "планируется",
                    "будет добавлен",
                    "будет реализован",
                    "в будущем",
                    "итерац",
                    "milestone",
                    "бэклог",
                    "backlog",
                ],
            ),
            g(
                "конкретные шаги развития",
                &[
                    "добав",
                    "реализ",
                    "внедр",
                    "улучш",
                    "расшир",
                    "оптимиз",
                    "implement",
                    "improve",
                    "support",
                    "integrat",
                    "migrat",
                    "масштаб",
                    "релиз",
                    "подготов",
                    "перейти",
                    "автоматизир",
                    "усилить",
                ],
            ),
        ],
        negative: &[],
        positive_result: &[],
        complete_negative: &[],
        impact: "Команда не поймёт стратегию развития продукта и приоритеты следующих итераций.",
        recommendation: "Опишите ближайшие шаги развития: какие функции добавить, что улучшить и к каким срокам или релизам это привязано.",
    },
];

// ---------------------------------------------------------------------------
// Публичный API
// ---------------------------------------------------------------------------

/// Выполнить детерминированную проверку проекта.
pub fn analyze_deterministic(project: &Project) -> Result<Vec<AnalysisResult>, ValidationError> {
    validate_project(project)?;
    Ok(evaluate_project(project))
}

/// Детерминированная оценка без повторной валидации (для analyzer).
pub(crate) fn evaluate_project(project: &Project) -> Vec<AnalysisResult> {
    let sections = build_sections(&project.materials);
    let file_count = unique_material_count(&project.materials);

    checklist()
        .iter()
        .map(
            |definition| match RULES.iter().find(|rule| rule.id == definition.id) {
                Some(rule) => evaluate_rule(rule, definition, &sections, file_count),
                None => missing_without_rule(definition, file_count),
            },
        )
        .collect()
}

/// Проверить, что для каждого пункта чек-листа есть правило (используется в тестах).
pub fn rules_match_checklist() -> bool {
    checklist()
        .iter()
        .all(|item| RULES.iter().any(|rule| rule.id == item.id))
        && RULES
            .iter()
            .all(|rule| checklist().iter().any(|item| item.id == rule.id))
}

// ---------------------------------------------------------------------------
// Разбиение материалов на разделы
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Section {
    material_name: String,
    /// Заголовок раздела в исходном регистре (для подтверждений).
    heading: String,
    /// Заголовок в нижнем регистре (для поиска).
    heading_lower: String,
    body: String,
}

impl Section {
    fn search_text(&self) -> String {
        if self.body.is_empty() {
            self.heading_lower.clone()
        } else {
            format!("{}\n{}", self.heading_lower, self.body.to_lowercase())
        }
    }
}

fn unique_material_count(materials: &[ProjectMaterial]) -> usize {
    let mut names: HashSet<&str> = HashSet::new();
    for material in materials {
        names.insert(material.name.trim());
    }
    names.len()
}

fn file_stem(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let stem = match base.rfind('.') {
        Some(index) if index > 0 => &base[..index],
        _ => base,
    };
    stem.replace(['_', '-'], " ").to_lowercase()
}

fn parse_heading(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    if !trimmed.starts_with('#') {
        return None;
    }
    let level = trimmed.chars().take_while(|ch| *ch == '#').count();
    let rest = &trimmed[level..];
    let separated = rest
        .chars()
        .next()
        .map(|ch| ch.is_whitespace())
        .unwrap_or(true);
    if !separated {
        return None;
    }
    let heading = rest.trim().trim_end_matches('#').trim();
    if heading.is_empty() {
        None
    } else {
        Some(heading.to_string())
    }
}

fn push_section(
    sections: &mut Vec<Section>,
    material_name: &str,
    heading: &str,
    explicit: bool,
    body: &str,
) {
    if body.trim().is_empty() && !explicit {
        return;
    }
    sections.push(Section {
        material_name: material_name.to_string(),
        heading: heading.to_string(),
        heading_lower: heading.to_lowercase(),
        body: body.to_string(),
    });
}

/// Подчёркивание setext-заголовка Markdown (`===` или `---`, не короче 3).
fn is_setext_underline(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.len() >= 3
        && (trimmed.chars().all(|ch| ch == '=') || trimmed.chars().all(|ch| ch == '-'))
}

fn build_sections(materials: &[ProjectMaterial]) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for material in materials {
        let stem = file_stem(&material.name);
        let mut current_heading = stem.clone();
        let mut explicit = false;
        let mut body = String::new();
        // Строки внутри ограждённых блоков кода (``` или ~~~) не являются
        // заголовками, даже если начинаются с # (например, комментарии bash).
        let mut in_code_fence = false;
        let lines: Vec<&str> = material.content.lines().collect();
        let mut index = 0usize;

        while index < lines.len() {
            let line = lines[index];
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                in_code_fence = !in_code_fence;
                body.push_str(line);
                body.push('\n');
                index += 1;
                continue;
            }
            if !in_code_fence {
                // Setext-заголовки Markdown: текст строки + строка из === или ---.
                if index + 1 < lines.len() {
                    let text = line.trim();
                    let list_or_table = text.starts_with("- ")
                        || text.starts_with("* ")
                        || text.starts_with("+ ")
                        || text.starts_with('|');
                    if !text.is_empty()
                        && !text.starts_with('#')
                        && !list_or_table
                        && is_setext_underline(lines[index + 1])
                    {
                        push_section(
                            &mut sections,
                            &material.name,
                            &current_heading,
                            explicit,
                            &body,
                        );
                        current_heading = text.to_string();
                        explicit = true;
                        body.clear();
                        index += 2;
                        continue;
                    }
                }
                if let Some(heading) = parse_heading(line) {
                    push_section(
                        &mut sections,
                        &material.name,
                        &current_heading,
                        explicit,
                        &body,
                    );
                    current_heading = heading;
                    explicit = true;
                    body.clear();
                    index += 1;
                    continue;
                }
            }
            body.push_str(line);
            body.push('\n');
            index += 1;
        }
        push_section(
            &mut sections,
            &material.name,
            &current_heading,
            explicit,
            &body,
        );
    }
    sections
}

// ---------------------------------------------------------------------------
// Оценка правил
// ---------------------------------------------------------------------------

fn first_match<'a>(haystack: &str, phrases: &[&'a str]) -> Option<&'a str> {
    phrases
        .iter()
        .copied()
        .find(|phrase| !phrase.is_empty() && haystack.contains(phrase))
}

fn has_version_marker(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes
        .windows(3)
        .any(|window| window[0].is_ascii_digit() && window[1] == b'.' && window[2].is_ascii_digit())
    {
        return true;
    }
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'v' || *byte == b'V' {
            let previous_ok = index == 0 || !bytes[index - 1].is_ascii_alphanumeric();
            let next_is_digit = bytes
                .get(index + 1)
                .map(|next| next.is_ascii_digit())
                .unwrap_or(false);
            if previous_ok && next_is_digit {
                return true;
            }
        }
    }
    false
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let mut out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

fn group_hit(group: &SignalGroup, text: &str) -> bool {
    first_match(text, group.keywords).is_some()
        || (group.version_marker && has_version_marker(text))
}

fn collect_evidence(
    sections: &[Section],
    indices: &[usize],
    phrases: &[&str],
    include_version_markers: bool,
    limit: usize,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut heading_hits: Vec<String> = Vec::new();

    for &index in indices {
        let section = &sections[index];
        let mut matched_line = false;
        for line in section.body.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_lowercase();
            let phrase_hit = phrases
                .iter()
                .any(|phrase| !phrase.is_empty() && lower.contains(phrase));
            let version_hit = include_version_markers && has_version_marker(&lower);
            if phrase_hit || version_hit {
                matched_line = true;
                let item = format!(
                    "{}: {}",
                    section.material_name,
                    truncate_chars(trimmed, 180)
                );
                if !out.contains(&item) {
                    out.push(item);
                }
                if out.len() >= limit {
                    return out;
                }
            }
        }
        if !matched_line
            && phrases
                .iter()
                .any(|phrase| !phrase.is_empty() && section.heading_lower.contains(phrase))
        {
            let item = format!(
                "{}: раздел «{}»",
                section.material_name,
                truncate_chars(&section.heading, 80)
            );
            if !heading_hits.contains(&item) {
                heading_hits.push(item);
            }
        }
    }

    for item in heading_hits {
        if out.len() >= limit {
            break;
        }
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn make_result(
    definition: &ChecklistItem,
    status: MaterialStatus,
    reason: String,
    issue: Option<Issue>,
    recommendation_text: &str,
    priority: Priority,
    evidence: Vec<String>,
) -> AnalysisResult {
    AnalysisResult {
        item_id: definition.id.clone(),
        title: definition.title.clone(),
        category: definition.category.clone(),
        requirement: definition.description.clone(),
        required: definition.required,
        weight: definition.weight,
        status,
        reason,
        issue,
        recommendation: Recommendation {
            text: recommendation_text.to_string(),
            priority,
        },
        priority,
        evidence,
        source: ResultSource::Deterministic,
    }
}

fn missing_without_rule(definition: &ChecklistItem, file_count: usize) -> AnalysisResult {
    let priority = definition.default_priority;
    let impact = "Новая команда не получит необходимых сведений при передаче проекта.";
    let recommendation = "Добавьте материал, раскрывающий это требование.";
    make_result(
        definition,
        MaterialStatus::Missing,
        format!(
            "Для пункта «{}» не настроено правило проверки — сведения считаются отсутствующими.",
            definition.title
        ),
        Some(Issue {
            description: format!("Материал по пункту «{}» отсутствует.", definition.title),
            impact: impact.to_string(),
        }),
        recommendation,
        priority,
        vec![format!(
            "В материалах (файлов: {file_count}) не найдено сведений по теме «{}».",
            definition.title
        )],
    )
}

fn evaluate_rule(
    rule: &Rule,
    definition: &ChecklistItem,
    sections: &[Section],
    file_count: usize,
) -> AnalysisResult {
    let candidate_indices: Vec<usize> = sections
        .iter()
        .enumerate()
        .filter(|(_, section)| {
            rule.aliases
                .iter()
                .any(|alias| section.heading_lower.contains(alias))
        })
        .map(|(index, _)| index)
        .collect();
    let used_fallback = candidate_indices.is_empty();
    let indices: Vec<usize> = if used_fallback {
        (0..sections.len()).collect()
    } else {
        candidate_indices
    };
    let combined = indices
        .iter()
        .map(|&index| sections[index].search_text())
        .collect::<Vec<_>>()
        .join("\n");
    let prefix = if used_fallback {
        "Тематический раздел не найден — проверено всё содержимое материалов. "
    } else {
        ""
    };

    let group_hits: Vec<bool> = rule
        .groups
        .iter()
        .map(|group| group_hit(group, &combined))
        .collect();
    let hit_count = group_hits.iter().filter(|hit| **hit).count();
    let all_hit = !rule.groups.is_empty() && hit_count == rule.groups.len();
    let any_hit = hit_count > 0;

    let hit_labels = || {
        rule.groups
            .iter()
            .zip(&group_hits)
            .filter(|(_, hit)| **hit)
            .map(|(group, _)| group.label)
            .collect::<Vec<_>>()
            .join("; ")
    };
    let missing_labels = || {
        rule.groups
            .iter()
            .zip(&group_hits)
            .filter(|(_, hit)| !**hit)
            .map(|(group, _)| group.label)
            .collect::<Vec<_>>()
            .join("; ")
    };
    let all_labels = || {
        rule.groups
            .iter()
            .map(|group| group.label)
            .collect::<Vec<_>>()
            .join("; ")
    };
    let hit_phrases = || -> Vec<&'static str> {
        rule.groups
            .iter()
            .zip(&group_hits)
            .filter(|(_, hit)| **hit)
            .flat_map(|(group, _)| group.keywords.iter().copied())
            .collect()
    };
    let version_markers = group_hits
        .iter()
        .zip(rule.groups)
        .any(|(hit, group)| *hit && group.version_marker);

    // 1. Явное подтверждение выполнения (например, «незавершённых задач нет»).
    if let Some(phrase) = first_match(&combined, rule.complete_negative) {
        let evidence = collect_evidence(sections, &indices, &[phrase], false, 3);
        if all_hit && rule.groups.len() > 1 {
            let mut phrases = hit_phrases();
            phrases.push(phrase);
            let evidence = collect_evidence(sections, &indices, &phrases, version_markers, 3);
            return make_result(
                definition,
                MaterialStatus::Unclear,
                format!(
                    "{prefix}Обнаружено противоречие: в материалах одновременно указано «{}» и приведены конкретные сведения по теме «{}».",
                    truncate_chars(phrase, 120),
                    definition.title
                ),
                Some(Issue {
                    description: format!(
                        "Противоречие в сведениях по пункту «{}»: взаимоисключающие утверждения в материалах.",
                        definition.title
                    ),
                    impact: rule.impact.to_string(),
                }),
                rule.recommendation,
                definition.default_priority,
                evidence,
            );
        }
        return make_result(
            definition,
            MaterialStatus::Present,
            format!(
                "{prefix}В материалах явно указано: «{}».",
                truncate_chars(phrase, 120)
            ),
            None,
            "Сведения подтверждены. Поддерживайте их в актуальном состоянии при изменениях проекта.",
            Priority::Low,
            if evidence.is_empty() {
                vec![format!(
                    "{}: раздел «{}»",
                    sections.first().map(|s| s.material_name.as_str()).unwrap_or("материалы"),
                    definition.title
                )]
            } else {
                evidence
            },
        );
    }

    // 2. Оговорка об отсутствии данных (или противоречие с содержательными сведениями).
    if let Some(phrase) = first_match(&combined, rule.negative) {
        // Противоречие фиксируем, когда одновременно есть оговорка и все
        // содержательные признаки пункта. Для правил с positive_result
        // (тестирование) дополнительно нужен положительный результат, чтобы
        // фраза «результаты не сохранились» сама по себе не считалась
        // противоречием.
        let positive_result_hit = first_match(&combined, rule.positive_result).is_some();
        let contradiction = all_hit && (rule.positive_result.is_empty() || positive_result_hit);
        let (reason, problem) = if contradiction {
            (
                format!(
                    "{prefix}Обнаружено противоречие: в материалах одновременно есть сведения по пункту «{}» и оговорка «{}».",
                    definition.title,
                    truncate_chars(phrase, 120)
                ),
                format!(
                    "Противоречие в сведениях по пункту «{}»: взаимоисключающие утверждения в материалах.",
                    definition.title
                ),
            )
        } else {
            (
                format!(
                    "{prefix}В материалах есть оговорка, которая не позволяет считать требование выполненным: «{}».",
                    truncate_chars(phrase, 120)
                ),
                format!(
                    "Сведения по пункту «{}» не подтверждены: в материалах указано, что данные отсутствуют или неполные.",
                    definition.title
                ),
            )
        };
        let evidence = collect_evidence(sections, &indices, &[phrase], false, 3);
        return make_result(
            definition,
            MaterialStatus::Unclear,
            reason,
            Some(Issue {
                description: problem,
                impact: rule.impact.to_string(),
            }),
            rule.recommendation,
            definition.default_priority,
            if evidence.is_empty() {
                vec![format!(
                    "Совпадение с оговоркой «{}» найдено в разделе «{}».",
                    truncate_chars(phrase, 80),
                    definition.title
                )]
            } else {
                evidence
            },
        );
    }

    // 3. Все обязательные группы признаков найдены.
    if all_hit {
        let evidence = collect_evidence(sections, &indices, &hit_phrases(), version_markers, 3);
        return make_result(
            definition,
            MaterialStatus::Present,
            format!(
                "{prefix}В содержимом материалов найдены все обязательные признаки: {}.",
                hit_labels()
            ),
            None,
            "Рисков не обнаружено. Поддерживайте сведения в актуальном состоянии при изменениях проекта.",
            Priority::Low,
            if evidence.is_empty() {
                vec![format!(
                    "Признаки найдены в разделах: {}.",
                    indices
                        .iter()
                        .map(|&i| sections[i].heading.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )]
            } else {
                evidence
            },
        );
    }

    // 4. Часть сведений есть — требуется уточнение.
    if any_hit {
        let evidence = collect_evidence(sections, &indices, &hit_phrases(), version_markers, 3);
        return make_result(
            definition,
            MaterialStatus::Unclear,
            format!(
                "{prefix}Сведения неполные: подтверждено — {}; не хватает — {}.",
                hit_labels(),
                missing_labels()
            ),
            Some(Issue {
                description: format!(
                    "По пункту «{}» отсутствуют обязательные сведения: {}.",
                    definition.title,
                    missing_labels()
                ),
                impact: rule.impact.to_string(),
            }),
            rule.recommendation,
            definition.default_priority,
            if evidence.is_empty() {
                vec![format!(
                    "Признаки найдены в разделах: {}.",
                    indices
                        .iter()
                        .map(|&i| sections[i].heading.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )]
            } else {
                evidence
            },
        );
    }

    // 5. Сведений нет совсем.
    make_result(
        definition,
        MaterialStatus::Missing,
        format!(
            "{prefix}В материалах не найдено сведений по теме «{}» (ожидались признаки: {}).",
            definition.title,
            all_labels()
        ),
        Some(Issue {
            description: format!(
                "Материал по пункту «{}» отсутствует или не содержит требуемых сведений.",
                definition.title
            ),
            impact: rule.impact.to_string(),
        }),
        rule.recommendation,
        definition.default_priority,
        vec![format!(
            "В материалах (файлов: {file_count}) не найдено признаков по теме «{}».",
            definition.title
        )],
    )
}
