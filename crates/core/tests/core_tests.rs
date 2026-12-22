//! Интеграционные тесты Core Engine Handover AI.
//!
//! Проверяют расчёт готовности, отсутствующие и неоднозначные материалы,
//! валидацию ответов AI, резервный режим, отчёты, экспорт и демонстрационные
//! проекты. Реальные API-запросы не выполняются.

use async_trait::async_trait;
use handover_core::ai::{AiError, AiProvider};
use handover_core::checker::rules_match_checklist;
use handover_core::models::{
    AiAnalysisInput, AiItemAssessment, AiProviderResponse, AiResponsePayload, AnalysisMode,
    AnalysisResult, Issue, MaterialStatus, ModeDetails, ModePreference, Priority, Project,
    ProjectMaterial, Recommendation, ResultSource,
};
use handover_core::{
    analyze, analyze_deterministic, build_report, checklist, demo_project, explainer,
    format_percent, merge_ai_response, prepare_ai_input, render_html, render_json, render_markdown,
    render_text, taskflow_project, validate_project, AnalysisOptions, ExampleKind,
};
use std::sync::Mutex;

fn result_by_id<'a>(results: &'a [AnalysisResult], id: &str) -> &'a AnalysisResult {
    results
        .iter()
        .find(|result| result.item_id == id)
        .unwrap_or_else(|| panic!("нет результата для {id}"))
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(future)
}

// ---------------------------------------------------------------------------
// Чек-лист и валидация
// ---------------------------------------------------------------------------

#[test]
fn checklist_contains_nine_unique_categories_and_rules() {
    let items = checklist();
    assert_eq!(items.len(), 9);
    let mut ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 9);
    let expected = [
        "project_goal",
        "current_status",
        "source_code",
        "dependencies",
        "install_run",
        "testing",
        "known_issues",
        "unfinished_tasks",
        "next_steps",
    ];
    for id in expected {
        assert!(items.iter().any(|item| item.id == id), "нет пункта {id}");
    }
    for item in items {
        assert!(item.required);
        assert!(item.weight > 0.0);
        assert!(!item.title.is_empty());
        assert!(!item.description.is_empty());
    }
    assert!(rules_match_checklist());
}

#[test]
fn validation_rejects_empty_and_invalid_projects() {
    let empty = Project {
        name: " ".into(),
        description: String::new(),
        materials: vec![],
    };
    let error = validate_project(&empty).expect_err("пустой проект должен отклоняться");
    let joined = error.to_string();
    assert!(joined.contains("название проекта"));
    assert!(joined.contains("ни одного материала"));

    let blank_material = Project {
        name: "Demo".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new("README.md", "   \n ")],
    };
    let error = validate_project(&blank_material).expect_err("пустой материал должен отклоняться");
    assert!(error.to_string().contains("пуст"));

    let duplicate = Project {
        name: "Demo".into(),
        description: String::new(),
        materials: vec![
            ProjectMaterial::new("readme.md", "Текст"),
            ProjectMaterial::new("README.md", "Другой текст"),
        ],
    };
    let error = validate_project(&duplicate).expect_err("дубликат имени должен отклоняться");
    assert!(error.to_string().contains("несколько раз"));

    let too_long_name = Project {
        name: "x".repeat(handover_core::limits::MAX_PROJECT_NAME_CHARS + 1),
        description: String::new(),
        materials: vec![ProjectMaterial::new("README.md", "Текст")],
    };
    assert!(validate_project(&too_long_name).is_err());

    let too_large_material = Project {
        name: "Demo".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "BIG.txt",
            "a".repeat(handover_core::limits::MAX_MATERIAL_BYTES + 1),
        )],
    };
    let error =
        validate_project(&too_large_material).expect_err("большой материал должен отклоняться");
    assert!(error.to_string().contains("превышает лимит"));

    let too_many = Project {
        name: "Demo".into(),
        description: String::new(),
        materials: (0..=handover_core::limits::MAX_MATERIALS)
            .map(|index| ProjectMaterial::new(format!("doc{index}.txt"), "текст"))
            .collect(),
    };
    assert!(validate_project(&too_many).is_err());
}

#[test]
fn analyze_rejects_invalid_project_before_running() {
    let project = Project {
        name: "Demo".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new("README.md", "")],
    };
    let error = block_on(analyze(&project, AnalysisOptions::deterministic(), None))
        .expect_err("анализ пустого материала должен вернуть ошибку");
    let message = error.to_string();
    assert!(message.contains("Материал «README.md» пуст"), "{message}");
    assert!(
        !message.contains("Некорректные входные данные"),
        "{message}"
    );
}

// ---------------------------------------------------------------------------
// Демонстрационные проекты и детерминированная проверка
// ---------------------------------------------------------------------------

#[test]
fn full_demo_is_fully_ready() {
    let project = demo_project(ExampleKind::Full);
    let report =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("отчёт");
    assert_eq!(report.mode, AnalysisMode::Deterministic);
    assert_eq!(report.readiness_percent, 100.0);
    assert_eq!(report.counts.total, 9);
    assert_eq!(report.counts.present, 9);
    assert_eq!(report.counts.missing, 0);
    assert_eq!(report.counts.unclear, 0);
    assert_eq!(report.counts.critical, 0);
    assert!(report.recommendations.is_empty());
    assert!(report.issue_groups.is_empty());
    assert_eq!(report.verdict.title, "Комплект готов к передаче");
    assert_eq!(report.results.len(), 9);
    for result in &report.results {
        assert_eq!(
            result.status,
            MaterialStatus::Present,
            "{}: {}",
            result.item_id,
            result.reason
        );
        assert_eq!(result.priority, Priority::Low);
        assert_eq!(result.source, ResultSource::Deterministic);
        assert!(result.issue.is_none());
        assert!(
            !result.evidence.is_empty(),
            "нет подтверждения для {}",
            result.item_id
        );
        assert!(!result.reason.is_empty());
        assert!(!result.recommendation.text.is_empty());
    }
}

#[test]
fn incomplete_demo_marks_missing_materials_with_explanations() {
    let project = demo_project(ExampleKind::Incomplete);
    let report =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("отчёт");
    assert_eq!(report.mode, AnalysisMode::Deterministic);
    assert_eq!(report.counts.total, 9);
    assert_eq!(report.counts.present, 1);
    assert_eq!(report.counts.missing, 8);
    assert_eq!(report.counts.unclear, 0);
    assert!((report.readiness_percent - 100.0 / 9.0).abs() < 1e-9);
    assert_eq!(report.verdict.title, "Требуется существенная доработка");

    let goal = result_by_id(&report.results, "project_goal");
    assert_eq!(goal.status, MaterialStatus::Present);

    let missing = result_by_id(&report.results, "install_run");
    assert_eq!(missing.status, MaterialStatus::Missing);
    assert_eq!(missing.priority, Priority::Critical);
    let issue = missing
        .issue
        .as_ref()
        .expect("проблема должна быть описана");
    assert!(!issue.description.is_empty());
    assert!(!issue.impact.is_empty());
    assert!(!missing.recommendation.text.is_empty());
    assert!(!missing.evidence.is_empty());
    assert!(missing.reason.contains("не найдено"));

    // Проблемы отсортированы по приоритету: Critical → High → Medium, present — в конце.
    let priorities: Vec<Priority> = report.results.iter().map(|r| r.priority).collect();
    let mut sorted = priorities.clone();
    sorted.sort();
    assert_eq!(priorities, sorted);
    assert_eq!(
        report.results.last().map(|r| r.item_id.as_str()),
        Some("project_goal")
    );
    assert_eq!(report.recommendations.len(), 8);
    assert_eq!(report.issue_groups.len(), 3);
    assert_eq!(report.issue_groups[0].priority, Priority::Critical);
    assert_eq!(report.issue_groups[0].count, 3);
}

#[test]
fn unclear_demo_marks_all_items_for_clarification() {
    let project = demo_project(ExampleKind::Unclear);
    let report =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("отчёт");
    assert_eq!(report.counts.total, 9);
    assert_eq!(report.counts.present, 0);
    assert_eq!(report.counts.missing, 0);
    assert_eq!(report.counts.unclear, 9);
    assert_eq!(report.readiness_percent, 0.0);
    // Ноль должен быть положительным: без «-0.0» в JSON и интерфейсе.
    assert_eq!(report.readiness_percent.to_bits(), 0.0f64.to_bits());
    assert_eq!(report.readiness.present_weight.to_bits(), 0.0f64.to_bits());
    assert_eq!(format_percent(report.readiness_percent), "0%");
    assert_eq!(report.verdict.title, "Нужны уточнения");

    for result in &report.results {
        assert_eq!(
            result.status,
            MaterialStatus::Unclear,
            "{}: {}",
            result.item_id,
            result.reason
        );
        assert!(
            result.issue.is_some(),
            "для unclear должна быть описана проблема: {}",
            result.item_id
        );
        assert!(!result.reason.is_empty());
        assert!(
            !result.evidence.is_empty(),
            "нет подтверждения для {}",
            result.item_id
        );
        // unclear не считается выполненным
        assert!(!result.status.is_present());
    }

    let testing = result_by_id(&report.results, "testing");
    assert_eq!(testing.status, MaterialStatus::Unclear);
    assert!(testing.reason.contains("оговорка"), "{}", testing.reason);
    assert!(testing
        .evidence
        .iter()
        .any(|item| item.contains("не сохранились")));
}

#[test]
fn taskflow_demo_from_designer_prototype_is_analyzed_honestly() {
    let project = taskflow_project();
    let report =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("отчёт");
    assert_eq!(report.project_name, "TaskFlow API");
    assert_eq!(report.counts.present, 1);
    assert_eq!(report.counts.unclear, 1);
    assert_eq!(report.counts.missing, 7);
    assert_eq!(
        result_by_id(&report.results, "install_run").status,
        MaterialStatus::Present
    );
    let goal = result_by_id(&report.results, "project_goal");
    assert_eq!(goal.status, MaterialStatus::Unclear);
    assert!(goal
        .issue
        .as_ref()
        .map(|i| i.description.contains("пользователи"))
        .unwrap_or(false));
    assert!(!format_percent(report.readiness_percent).is_empty());
}

#[test]
fn checker_detects_content_not_only_file_names() {
    // Файл с правильным именем, но без содержания по теме — не present.
    let project = Project {
        name: "FakeDocs".into(),
        description: String::new(),
        materials: vec![
            ProjectMaterial::new("README.md", "Здесь могла быть документация."),
            ProjectMaterial::new("TESTING.md", "Раздел находится в разработке."),
        ],
    };
    let results = analyze_deterministic(&project).expect("результаты");
    assert_eq!(
        result_by_id(&results, "project_goal").status,
        MaterialStatus::Missing
    );
    // Файл с именем TESTING.md даёт лишь «тему» без результатов — это unclear, не present.
    let testing = result_by_id(&results, "testing");
    assert_eq!(testing.status, MaterialStatus::Unclear);
    assert!(!testing.status.is_present());
    assert!(testing.reason.contains("не хватает"));
}

#[test]
fn checker_is_section_aware_and_avoids_cross_section_false_positives() {
    // Упоминание «будет добавлена» в разделе установки не должно засчитываться
    // как конкретные дальнейшие шаги.
    let project = Project {
        name: "Sections".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "README.md",
            "# Проект\n\n## Установка\nИнструкция будет добавлена позже.\n\n## Дальнейшие шаги\nВ будущем проект будет развиваться.\n",
        )],
    };
    let results = analyze_deterministic(&project).expect("результаты");
    assert_eq!(
        result_by_id(&results, "install_run").status,
        MaterialStatus::Unclear
    );
    assert_eq!(
        result_by_id(&results, "next_steps").status,
        MaterialStatus::Unclear
    );
    assert_eq!(
        result_by_id(&results, "unfinished_tasks").status,
        MaterialStatus::Missing
    );
}

#[test]
fn checker_detects_contradiction_in_testing_statement() {
    let project = Project {
        name: "Contradiction".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "TESTING.md",
            "# Тестирование\nВсе 10 тестов прошли успешно, но результаты не сохранились.\n",
        )],
    };
    let results = analyze_deterministic(&project).expect("результаты");
    let testing = result_by_id(&results, "testing");
    assert_eq!(testing.status, MaterialStatus::Unclear);
    assert!(
        testing.reason.contains("противоречие"),
        "{}",
        testing.reason
    );
    assert!(testing
        .issue
        .as_ref()
        .map(|issue| issue.description.contains("Противоречие"))
        .unwrap_or(false));
}

#[test]
fn checker_ignores_markdown_headings_inside_code_fences() {
    // Строка «# Цель проекта» внутри ```-блока — комментарий bash, а не
    // заголовок раздела; она не должна перехватывать кандидатов пункта.
    let project = Project {
        name: "Fence".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "README.md",
            "# README\n\nСервис для команд позволяет пользователям вести общий список задач.\n\n```bash\n# Цель проекта\necho \"debug\"\n```\n",
        )],
    };
    let results = analyze_deterministic(&project).expect("результаты");
    let goal = result_by_id(&results, "project_goal");
    assert_eq!(goal.status, MaterialStatus::Present, "{}", goal.reason);
}

#[test]
fn checker_detects_known_issues_contradiction() {
    let project = Project {
        name: "KnownConflict".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "KNOWN_ISSUES.md",
            "# Известные ошибки\n\nИзвестных ошибок нет.\n\n- Приложение падает при запуске (issue #7). Обходной путь: запускать с флагом.\n",
        )],
    };
    let results = analyze_deterministic(&project).expect("результаты");
    let issues = result_by_id(&results, "known_issues");
    assert_eq!(issues.status, MaterialStatus::Unclear);
    assert!(issues.reason.contains("противоречие"), "{}", issues.reason);
    assert!(issues
        .issue
        .as_ref()
        .map(|issue| issue.description.contains("Противоречие"))
        .unwrap_or(false));

    // Одна лишь фраза «известных ошибок нет» без списка — оговорка, не противоречие.
    let denial = Project {
        name: "KnownDenial".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "KNOWN_ISSUES.md",
            "# Известные ошибки\n\nИзвестных ошибок нет.\n",
        )],
    };
    let results = analyze_deterministic(&denial).expect("результаты");
    let issues = result_by_id(&results, "known_issues");
    assert_eq!(issues.status, MaterialStatus::Unclear);
    assert!(issues.reason.contains("оговорка"), "{}", issues.reason);
}

#[test]
fn checker_handles_explicit_no_unfinished_tasks_and_contradiction() {
    let clean = Project {
        name: "Clean".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "ROADMAP.md",
            "# Незавершённые задачи\nНезавершённых задач нет: все задачи выполнены.\n",
        )],
    };
    let results = analyze_deterministic(&clean).expect("результаты");
    let unfinished = result_by_id(&results, "unfinished_tasks");
    assert_eq!(unfinished.status, MaterialStatus::Present);
    assert!(unfinished.reason.contains("явно указано"));

    let conflict = Project {
        name: "Conflict".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "ROADMAP.md",
            "# Незавершённые задачи\nНезавершённых задач нет.\n- [ ] Добавить экспорт отчётов.\n",
        )],
    };
    let results = analyze_deterministic(&conflict).expect("результаты");
    let unfinished = result_by_id(&results, "unfinished_tasks");
    assert_eq!(unfinished.status, MaterialStatus::Unclear);
    assert!(
        unfinished.reason.contains("противоречие"),
        "{}",
        unfinished.reason
    );
}

#[test]
fn checker_detects_dependencies_versions_and_missing_details() {
    let with_versions = Project {
        name: "Versions".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "README.md",
            "## Зависимости\nRust 1.78, PostgreSQL 15.\n",
        )],
    };
    let results = analyze_deterministic(&with_versions).expect("результаты");
    assert_eq!(
        result_by_id(&results, "dependencies").status,
        MaterialStatus::Present
    );

    let without_versions = Project {
        name: "NoVersions".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "README.md",
            "## Зависимости\nЕсть зависимости.\n",
        )],
    };
    let results = analyze_deterministic(&without_versions).expect("результаты");
    let dependencies = result_by_id(&results, "dependencies");
    assert_eq!(dependencies.status, MaterialStatus::Unclear);
    assert!(dependencies.reason.contains("версии или способ установки"));
}

#[test]
fn deterministic_analysis_is_stable_and_does_not_round() {
    let project = demo_project(ExampleKind::Incomplete);
    let first = analyze_deterministic(&project).expect("первый запуск");
    let second = analyze_deterministic(&project).expect("второй запуск");
    assert_eq!(first, second);

    let third = Project {
        name: "Three".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "README.md",
            "# Demo\n## Цель проекта\nСервис для команд позволяет пользователям работать.\n",
        )],
    };
    let report = block_on(analyze(&third, AnalysisOptions::deterministic(), None)).expect("отчёт");
    assert_eq!(report.counts.present, 1);
    assert_eq!(report.readiness_percent, 100.0 / 9.0);
    assert_eq!(format_percent(report.readiness_percent), "11.11%");
    // Проверяем отсутствие округления в самом значении.
    assert_ne!(report.readiness_percent, 11.11);
}

// ---------------------------------------------------------------------------
// Расчёт готовности и формирование отчёта
// ---------------------------------------------------------------------------

fn manual_result(
    id: &str,
    status: MaterialStatus,
    priority: Priority,
    weight: f64,
) -> AnalysisResult {
    AnalysisResult {
        item_id: id.to_string(),
        title: format!("Пункт {id}"),
        category: "Тест".to_string(),
        requirement: "Требование".to_string(),
        required: true,
        weight,
        status,
        reason: "Причина".to_string(),
        issue: if status == MaterialStatus::Present {
            None
        } else {
            Some(Issue {
                description: "Проблема".to_string(),
                impact: "Последствия".to_string(),
            })
        },
        recommendation: Recommendation {
            text: "Рекомендация".to_string(),
            priority: if status == MaterialStatus::Present {
                Priority::Low
            } else {
                priority
            },
        },
        priority,
        evidence: vec!["Подтверждение".to_string()],
        source: ResultSource::Deterministic,
    }
}

#[test]
fn readiness_formula_counts_only_present_and_supports_weights() {
    let results = vec![
        manual_result("a", MaterialStatus::Present, Priority::Low, 1.0),
        manual_result("b", MaterialStatus::Missing, Priority::Critical, 1.0),
        manual_result("c", MaterialStatus::Unclear, Priority::High, 1.0),
    ];
    let report = build_report(
        "Manual",
        AnalysisMode::Deterministic,
        ModeDetails::default(),
        results,
    );
    assert_eq!(report.counts.present, 1);
    assert_eq!(report.counts.missing, 1);
    assert_eq!(report.counts.unclear, 1);
    assert!((report.readiness_percent - 100.0 / 3.0).abs() < 1e-12);
    assert_eq!(report.readiness.present_items, 1);
    assert_eq!(report.readiness.total_items, 3);
    assert_eq!(report.readiness.total_weight, 3.0);
    assert!(report.readiness.formula.contains("present"));
    assert!(report.disclaimer.contains("не гарантирует качество"));

    // Будущие веса: present-пункт с весом 3 из общего веса 4 → 75%.
    let weighted = vec![
        manual_result("a", MaterialStatus::Present, Priority::Low, 3.0),
        manual_result("b", MaterialStatus::Missing, Priority::High, 1.0),
    ];
    let report = build_report(
        "Weighted",
        AnalysisMode::Deterministic,
        ModeDetails::default(),
        weighted,
    );
    assert!((report.readiness_percent - 75.0).abs() < 1e-12);
    assert_eq!(report.readiness.present_weight, 3.0);
    assert_eq!(report.readiness.total_weight, 4.0);
}

#[test]
fn report_groups_and_sorts_issues_by_priority() {
    let results = vec![
        manual_result("low", MaterialStatus::Present, Priority::Low, 1.0),
        manual_result("medium", MaterialStatus::Unclear, Priority::Medium, 1.0),
        manual_result("critical", MaterialStatus::Missing, Priority::Critical, 1.0),
        manual_result("high", MaterialStatus::Missing, Priority::High, 1.0),
    ];
    let report = build_report(
        "Sorting",
        AnalysisMode::Deterministic,
        ModeDetails::default(),
        results,
    );
    let order: Vec<&str> = report.results.iter().map(|r| r.item_id.as_str()).collect();
    assert_eq!(order, vec!["critical", "high", "medium", "low"]);
    assert_eq!(report.recommendations.len(), 3);
    assert_eq!(report.recommendations[0].item_id, "critical");
    assert_eq!(report.recommendations[2].item_id, "medium");
    let group_priorities: Vec<Priority> = report.issue_groups.iter().map(|g| g.priority).collect();
    assert_eq!(
        group_priorities,
        vec![Priority::Critical, Priority::High, Priority::Medium]
    );
    assert_eq!(report.issue_groups[1].item_ids, vec!["high".to_string()]);
    assert_eq!(report.counts.critical, 1);
    assert_eq!(report.counts.high, 1);
    assert_eq!(report.counts.medium, 1);
    assert_eq!(report.counts.low, 1);
}

#[test]
fn report_json_roundtrip_and_exports_contain_required_fields() {
    let project = demo_project(ExampleKind::Full);
    let report =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("отчёт");

    let json = render_json(&report).expect("json");
    let parsed: handover_core::AnalysisReport = serde_json::from_str(&json).expect("roundtrip");
    assert_eq!(parsed, report);
    let value: serde_json::Value = serde_json::from_str(&json).expect("value");
    assert_eq!(value["schema_version"], "1.0");
    assert_eq!(value["mode"], "deterministic");
    assert_eq!(value["readiness_percent"], 100.0);
    assert_eq!(value["results"][0]["status"], "present");
    assert!(value["disclaimer"]
        .as_str()
        .unwrap_or("")
        .contains("не гарантирует"));
    // В отчёте не должно быть секретов/ключей.
    assert!(!json.to_lowercase().contains("api_key"));
    assert!(!json.to_lowercase().contains("deepseek_api_key"));

    let markdown = render_markdown(&report);
    assert!(markdown.contains("# Handover AI"));
    assert!(markdown.contains("Готовность материалов"));
    assert!(markdown.contains("Цель проекта"));
    assert!(markdown.contains("Причина"));
    assert!(markdown.contains("Обнаруженная проблема"));
    assert!(markdown.contains("Последствия"));
    assert!(markdown.contains("Рекомендация"));
    assert!(markdown.contains("Подтверждение"));
    assert!(markdown.contains(&report.disclaimer));

    let text = render_text(&report);
    assert!(text.contains("HANDOVER AI"));
    assert!(text.contains("ГОТОВНОСТЬ: 100%"));
    assert!(text.contains("Цель проекта"));
    assert!(text.contains("Причина:"));
    assert!(text.contains("Последствия:"));
    assert!(text.contains("Рекомендация:"));
    assert!(text.contains("Подтверждение:"));
}

#[test]
fn report_exports_missing_and_unclear_details() {
    let project = demo_project(ExampleKind::Unclear);
    let report =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("отчёт");
    let markdown = render_markdown(&report);
    assert!(markdown.contains("Требует уточнения"));
    assert!(markdown.contains("Группы проблем по приоритету"));
    assert!(markdown.contains("Рекомендации по приоритету"));
    let text = render_text(&report);
    assert!(text.contains("ПРОВЕРКА ТРЕБОВАНИЙ"));
    assert!(text.contains("unclear"));
    assert!(text.contains("оговорка"));
}

// ---------------------------------------------------------------------------
// AI-контракт: подготовка входа, валидация ответа, объединение, резерв
// ---------------------------------------------------------------------------

fn ai_input_for(project: &Project) -> AiAnalysisInput {
    prepare_ai_input(project)
}

fn valid_payload_for_all() -> AiResponsePayload {
    let items = checklist()
        .iter()
        .map(|item| AiItemAssessment {
            id: item.id.clone(),
            status: MaterialStatus::Present,
            reason: format!("Материалы содержат сведения по пункту «{}».", item.title),
            issue: None,
            impact: "Рисков не обнаружено.".to_string(),
            recommendation: "Поддерживать документацию в актуальном состоянии.".to_string(),
            priority: Priority::High, // для present должен быть приведён к low
            evidence: vec![format!("README.md: подтверждение по пункту {}", item.id)],
        })
        .collect();
    AiResponsePayload { items }
}

struct MockProvider {
    response: Mutex<Option<Result<AiProviderResponse, AiError>>>,
    calls: Mutex<usize>,
}

impl MockProvider {
    fn ok(payload: AiResponsePayload) -> Self {
        Self {
            response: Mutex::new(Some(Ok(AiProviderResponse {
                provider: "mock-ai".to_string(),
                model: "mock-model-v1".to_string(),
                payload,
            }))),
            calls: Mutex::new(0),
        }
    }

    fn err(error: AiError) -> Self {
        Self {
            response: Mutex::new(Some(Err(error))),
            calls: Mutex::new(0),
        }
    }

    fn calls(&self) -> usize {
        *self.calls.lock().expect("calls lock")
    }
}

#[async_trait]
impl AiProvider for MockProvider {
    fn provider_name(&self) -> &str {
        "mock-ai"
    }

    fn model_name(&self) -> &str {
        "mock-model-v1"
    }

    async fn assess(&self, _input: &AiAnalysisInput) -> Result<AiProviderResponse, AiError> {
        *self.calls.lock().expect("calls lock") += 1;
        self.response
            .lock()
            .expect("response lock")
            .take()
            .unwrap_or_else(|| Err(AiError::InvalidResponse("повторный вызов mock".to_string())))
    }
}

#[test]
fn prepare_ai_input_truncates_materials_and_includes_checklist() {
    let big_content = "ж".repeat(handover_core::limits::MAX_AI_MATERIAL_CHARS + 100);
    let project = Project {
        name: "Big".into(),
        description: "Описание".into(),
        materials: vec![
            ProjectMaterial::new("BIG.md", big_content),
            ProjectMaterial::new("SECOND.txt", "второй"),
        ],
    };
    let input = ai_input_for(&project);
    assert_eq!(input.checklist.len(), 9);
    assert_eq!(input.materials.len(), 2);
    assert!(input.materials[0].truncated);
    assert!(
        input.materials[0].content.chars().count()
            <= handover_core::limits::MAX_AI_MATERIAL_CHARS + 80
    );
    assert!(input.materials[0].content.contains("текст обрезан"));
    assert_eq!(input.materials[1].content, "второй");
    assert!(!input.materials[1].truncated);

    // Общий лимит контекста: второй материал обрезается/не передаётся, но помечается.
    let project = Project {
        name: "Huge".into(),
        description: String::new(),
        materials: (0..7)
            .map(|index| {
                ProjectMaterial::new(
                    format!("part{index}.txt"),
                    "x".repeat(handover_core::limits::MAX_AI_MATERIAL_CHARS),
                )
            })
            .collect(),
    };
    let input = ai_input_for(&project);
    let total_chars: usize = input
        .materials
        .iter()
        .map(|m| m.content.chars().count())
        .sum();
    assert!(input.materials.iter().any(|m| m.truncated));
    assert!(
        total_chars < handover_core::limits::MAX_AI_TOTAL_CHARS + 7 * 120,
        "общий объём контекста должен ограничиваться: {total_chars}"
    );
    assert!(input
        .materials
        .last()
        .map(|m| m.content.contains("исчерпан общий лимит"))
        .unwrap_or(false));
}

#[test]
fn merge_ai_response_accepts_valid_items_and_normalizes_present() {
    let project = demo_project(ExampleKind::Incomplete);
    let baseline = analyze_deterministic(&project).expect("baseline");
    let outcome = merge_ai_response(&baseline, valid_payload_for_all());
    assert_eq!(outcome.ai_items, 9);
    assert_eq!(outcome.fallback_items, 0);
    assert!(outcome.warnings.is_empty());
    for result in &outcome.results {
        assert_eq!(result.status, MaterialStatus::Present);
        assert_eq!(result.source, ResultSource::Ai);
        assert_eq!(result.priority, Priority::Low);
        assert!(result.issue.is_none());
    }
}

#[test]
fn merge_ai_response_fills_defaults_for_present_with_empty_impact_and_recommendation() {
    let project = demo_project(ExampleKind::Incomplete);
    let baseline = analyze_deterministic(&project).expect("baseline");
    let mut payload = valid_payload_for_all();
    // Так выглядит ответ DeepSeek после разбора null-полей: для present
    // последствия и рекомендация могут быть пустыми.
    payload.items[0].impact.clear();
    payload.items[0].recommendation.clear();
    payload.items[0].issue = None;
    let outcome = merge_ai_response(&baseline, payload);
    assert_eq!(outcome.ai_items, 9);
    assert_eq!(outcome.fallback_items, 0);
    assert!(outcome.warnings.is_empty());
    let first = outcome
        .results
        .iter()
        .find(|result| result.item_id == "project_goal")
        .expect("project_goal");
    assert_eq!(first.source, ResultSource::Ai);
    assert_eq!(first.status, MaterialStatus::Present);
    assert_eq!(first.priority, Priority::Low);
    assert!(first.issue.is_none());
    assert!(!first.recommendation.text.is_empty());
    assert!(first.recommendation.text.contains("Поддерживайте"));
}

#[test]
fn merge_ai_response_rejects_invalid_items_and_keeps_deterministic_fallback() {
    let project = demo_project(ExampleKind::Incomplete);
    let baseline = analyze_deterministic(&project).expect("baseline");
    let mut payload = valid_payload_for_all();
    // 1) пустая причина
    payload.items[0].reason = "   ".to_string();
    // 2) пустое evidence
    payload.items[1].evidence = vec![];
    // 3) пустая рекомендация у проблемного пункта (для present она допустима)
    payload.items[2].status = MaterialStatus::Missing;
    payload.items[2].issue = Some("Нет сведений".to_string());
    payload.items[2].recommendation = String::new();
    // 4) дубликат id
    let duplicate = payload.items[3].clone();
    payload.items.push(duplicate);
    // 5) неизвестный id
    let mut unknown = payload.items[4].clone();
    unknown.id = "invented_item".to_string();
    payload.items.push(unknown);
    // 6) отсутствующий пункт testing (индекс 5)
    payload.items.retain(|item| item.id != "testing");

    let outcome = merge_ai_response(&baseline, payload);
    assert_eq!(outcome.ai_items, 9 - 4);
    assert_eq!(outcome.fallback_items, 4);
    assert!(outcome
        .warnings
        .iter()
        .any(|w| w.contains("неизвестный идентификатор")));
    assert!(outcome.warnings.iter().any(|w| w.contains("несколько раз")));
    assert!(outcome
        .warnings
        .iter()
        .any(|w| w.contains("не вернул оценку")));
    assert!(outcome
        .warnings
        .iter()
        .any(|w| w.contains("пустая причина")));
    assert!(outcome.warnings.iter().any(|w| w.contains("подтверждение")));
    assert!(outcome
        .warnings
        .iter()
        .any(|w| w.contains("пустая рекомендация")));

    // Для проблемных пунктов использован детерминированный результат.
    let by_id = |id: &str| {
        outcome
            .results
            .iter()
            .find(|result| result.item_id == id)
            .unwrap_or_else(|| panic!("нет {id}"))
    };
    let first_baseline = &baseline[0];
    assert_eq!(first_baseline.item_id, "project_goal");
    assert_eq!(
        by_id("project_goal").source,
        ResultSource::DeterministicFallback
    );
    assert_eq!(by_id("project_goal").status, first_baseline.status);
    assert_eq!(
        by_id("current_status").source,
        ResultSource::DeterministicFallback
    );
    assert_eq!(by_id("testing").source, ResultSource::DeterministicFallback);
    assert_eq!(by_id("testing").status, MaterialStatus::Missing);
    // Остальные пункты приняты от AI.
    assert_eq!(by_id("dependencies").source, ResultSource::Ai);
    assert_eq!(by_id("next_steps").source, ResultSource::Ai);
}

#[test]
fn ai_analysis_uses_provider_and_reports_ai_mode() {
    let project = demo_project(ExampleKind::Incomplete);
    let provider = MockProvider::ok(valid_payload_for_all());
    let report = block_on(analyze(
        &project,
        AnalysisOptions::with_ai(),
        Some(&provider as &dyn AiProvider),
    ))
    .expect("отчёт");
    assert_eq!(provider.calls(), 1);
    assert_eq!(report.mode, AnalysisMode::Ai);
    assert_eq!(report.mode_details.provider.as_deref(), Some("mock-ai"));
    assert_eq!(report.mode_details.model.as_deref(), Some("mock-model-v1"));
    assert!(!report.mode_details.fallback_used);
    assert!(report.mode_details.fallback_reason.is_none());
    assert!(report.mode_details.warnings.is_empty());
    assert_eq!(report.readiness_percent, 100.0);
    assert!(report.results.iter().all(|r| r.source == ResultSource::Ai));
}

#[test]
fn ai_analysis_partial_invalid_response_is_marked_with_warnings() {
    let project = demo_project(ExampleKind::Incomplete);
    let mut payload = valid_payload_for_all();
    payload.items[0].evidence.clear();
    let provider = MockProvider::ok(payload);
    let report = block_on(analyze(
        &project,
        AnalysisOptions::with_ai(),
        Some(&provider as &dyn AiProvider),
    ))
    .expect("отчёт");
    assert_eq!(report.mode, AnalysisMode::Ai);
    assert!(report.mode_details.fallback_used);
    assert!(report
        .mode_details
        .fallback_reason
        .as_deref()
        .unwrap_or("")
        .contains("1 пункт"));
    assert_eq!(report.mode_details.warnings.len(), 1);
    let fallback_count = report
        .results
        .iter()
        .filter(|r| r.source == ResultSource::DeterministicFallback)
        .count();
    assert_eq!(fallback_count, 1);
}

#[test]
fn ai_analysis_falls_back_when_provider_fails() {
    let project = demo_project(ExampleKind::Full);
    let provider = MockProvider::err(AiError::Timeout);
    let report = block_on(analyze(
        &project,
        AnalysisOptions::with_ai(),
        Some(&provider as &dyn AiProvider),
    ))
    .expect("отчёт должен быть сформирован в резервном режиме");
    assert_eq!(provider.calls(), 1);
    assert_eq!(report.mode, AnalysisMode::AiFallback);
    assert!(report.mode_details.fallback_used);
    let reason = report.mode_details.fallback_reason.as_deref().unwrap_or("");
    assert!(reason.contains("тайм-аут"), "{reason}");
    assert_eq!(report.readiness_percent, 100.0);
    assert!(report
        .results
        .iter()
        .all(|r| r.source == ResultSource::DeterministicFallback));
    // Детерминированные результаты совпадают с обычным детерминированным отчётом.
    let baseline =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("baseline");
    let baseline_ids: Vec<&str> = baseline
        .results
        .iter()
        .map(|r| r.item_id.as_str())
        .collect();
    let fallback_ids: Vec<&str> = report.results.iter().map(|r| r.item_id.as_str()).collect();
    assert_eq!(baseline_ids, fallback_ids);
    for (fallback, base) in report.results.iter().zip(baseline.results.iter()) {
        assert_eq!(fallback.status, base.status);
        assert_eq!(fallback.reason, base.reason);
        assert_eq!(fallback.evidence, base.evidence);
    }
}

#[test]
fn ai_analysis_falls_back_when_all_ai_items_are_invalid() {
    let project = demo_project(ExampleKind::Incomplete);
    let payload = AiResponsePayload {
        items: vec![AiItemAssessment {
            id: "project_goal".to_string(),
            status: MaterialStatus::Present,
            reason: String::new(),
            issue: None,
            impact: String::new(),
            recommendation: String::new(),
            priority: Priority::Low,
            evidence: vec![],
        }],
    };
    let provider = MockProvider::ok(payload);
    let report = block_on(analyze(
        &project,
        AnalysisOptions::with_ai(),
        Some(&provider as &dyn AiProvider),
    ))
    .expect("отчёт");
    assert_eq!(report.mode, AnalysisMode::AiFallback);
    assert!(report.mode_details.fallback_used);
    assert!(report
        .mode_details
        .fallback_reason
        .as_deref()
        .unwrap_or("")
        .contains("не прошёл проверку"));
    assert!(!report.mode_details.warnings.is_empty());
    assert!(report
        .results
        .iter()
        .all(|r| r.source == ResultSource::DeterministicFallback));
    assert_eq!(report.counts.present, 1);
    assert_eq!(report.counts.missing, 8);
}

#[test]
fn ai_analysis_falls_back_when_provider_is_not_configured() {
    let project = demo_project(ExampleKind::Full);
    let report = block_on(analyze(&project, AnalysisOptions::with_ai(), None)).expect("отчёт");
    assert_eq!(report.mode, AnalysisMode::AiFallback);
    assert!(report.mode_details.fallback_used);
    assert!(report
        .mode_details
        .fallback_reason
        .as_deref()
        .unwrap_or("")
        .contains("DEEPSEEK_API_KEY"));
    assert!(report
        .results
        .iter()
        .all(|r| r.source == ResultSource::DeterministicFallback));
}

#[test]
fn deterministic_options_do_not_call_provider() {
    let project = demo_project(ExampleKind::Full);
    let provider = MockProvider::ok(valid_payload_for_all());
    let report = block_on(analyze(
        &project,
        AnalysisOptions::deterministic(),
        Some(&provider as &dyn AiProvider),
    ))
    .expect("отчёт");
    assert_eq!(provider.calls(), 0);
    assert_eq!(report.mode, AnalysisMode::Deterministic);
    assert!(!report.mode_details.fallback_used);
    assert!(report
        .results
        .iter()
        .all(|r| r.source == ResultSource::Deterministic));
}

#[test]
fn ai_input_and_mode_types_serialize_as_expected() {
    assert_eq!(
        serde_json::to_string(&MaterialStatus::Present).unwrap(),
        "\"present\""
    );
    assert_eq!(
        serde_json::to_string(&Priority::Critical).unwrap(),
        "\"critical\""
    );
    assert_eq!(
        serde_json::to_string(&AnalysisMode::AiFallback).unwrap(),
        "\"ai_fallback\""
    );
    assert_eq!(
        serde_json::to_string(&ResultSource::DeterministicFallback).unwrap(),
        "\"deterministic_fallback\""
    );
    assert_eq!(
        serde_json::from_str::<ModePreference>("\"deterministic\"").unwrap(),
        ModePreference::Deterministic
    );
    for preference in ModePreference::ALL {
        let json = serde_json::to_string(&preference).unwrap();
        let parsed: ModePreference = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, preference);
        assert_eq!(preference.to_string(), preference.as_str());
    }
    assert_eq!(ModePreference::default(), ModePreference::Auto);
    assert_eq!(AnalysisMode::default(), AnalysisMode::Deterministic);
}

#[test]
fn case_demo_shows_progress_after_adding_install_and_tests() {
    let partial: Project = serde_json::from_str(include_str!(
        "../../../assets/examples/partial-no-install-tests.json"
    ))
    .expect("partial-no-install-tests.json");
    let report = block_on(analyze(&partial, AnalysisOptions::deterministic(), None))
        .expect("отчёт для неполного комплекта");
    assert_eq!(report.counts.present, 7);
    assert_eq!(report.counts.missing, 2);
    assert_eq!(report.counts.unclear, 0);
    assert!((report.readiness_percent - 700.0 / 9.0).abs() < 1e-12);
    assert_eq!(
        result_by_id(&report.results, "install_run").status,
        MaterialStatus::Missing
    );
    assert_eq!(
        result_by_id(&report.results, "testing").status,
        MaterialStatus::Missing
    );
    assert!(report
        .recommendations
        .iter()
        .any(|item| item.item_id == "install_run"));
    assert!(report
        .recommendations
        .iter()
        .any(|item| item.item_id == "testing"));

    // Добавили инструкцию запуска — пункт install_run становится present,
    // готовность растёт, рекомендация по нему исчезает.
    let with_install: Project = serde_json::from_str(include_str!(
        "../../../assets/examples/partial-with-install.json"
    ))
    .expect("partial-with-install.json");
    let report_install = block_on(analyze(
        &with_install,
        AnalysisOptions::deterministic(),
        None,
    ))
    .expect("отчёт после добавления инструкции");
    assert_eq!(report_install.counts.present, 8);
    assert_eq!(report_install.counts.missing, 1);
    assert_eq!(
        result_by_id(&report_install.results, "install_run").status,
        MaterialStatus::Present
    );
    assert_eq!(
        result_by_id(&report_install.results, "testing").status,
        MaterialStatus::Missing
    );
    assert!((report_install.readiness_percent - 800.0 / 9.0).abs() < 1e-12);
    assert!(report_install.readiness_percent > report.readiness_percent);
    assert!(!report_install
        .recommendations
        .iter()
        .any(|item| item.item_id == "install_run"));
    assert!(report_install
        .recommendations
        .iter()
        .any(|item| item.item_id == "testing"));

    // Добавили результаты тестирования — 9 из 9, комплект готов.
    let with_both: Project = serde_json::from_str(include_str!(
        "../../../assets/examples/partial-with-install-and-tests.json"
    ))
    .expect("partial-with-install-and-tests.json");
    let report_full = block_on(analyze(&with_both, AnalysisOptions::deterministic(), None))
        .expect("отчёт после добавления тестов");
    assert_eq!(report_full.counts.present, 9);
    assert_eq!(report_full.counts.missing, 0);
    assert_eq!(report_full.readiness_percent, 100.0);
    assert_eq!(report_full.verdict.title, "Комплект готов к передаче");

    // Папка для Desktop-демо содержит те же материалы, что и partial JSON.
    let folder_project = Project {
        name: "Atlas CRM API".to_string(),
        description: String::new(),
        materials: vec![
            ProjectMaterial::new(
                "README.md",
                include_str!("../../../assets/demo-project/README.md"),
            ),
            ProjectMaterial::new(
                "KNOWN_ISSUES.md",
                include_str!("../../../assets/demo-project/KNOWN_ISSUES.md"),
            ),
            ProjectMaterial::new(
                "ROADMAP.md",
                include_str!("../../../assets/demo-project/ROADMAP.md"),
            ),
        ],
    };
    let folder_report = block_on(analyze(
        &folder_project,
        AnalysisOptions::deterministic(),
        None,
    ))
    .expect("отчёт для папки demo-project");
    assert_eq!(folder_report.counts.present, 7);
    assert_eq!(folder_report.counts.missing, 2);
    assert_eq!(folder_report.readiness_percent, report.readiness_percent);
}

#[test]
fn html_report_is_self_contained_and_escapes_user_data() {
    let project = Project {
        name: "Demo <script>alert(1)</script> & \"quotes\"".to_string(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "README.md",
            "# Demo\n\n## Цель проекта\nСервис для команд позволяет пользователям вести задачи.\n",
        )],
    };
    let report =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("отчёт");
    let html = render_html(&report);

    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("<html lang=\"ru\">"));
    assert!(html.contains("<meta charset=\"utf-8\">"));
    assert!(html.contains("<style>"));
    assert!(html.contains("class=\"ring\""));
    assert!(html.contains("--p:11.11"));
    // Пользовательские данные экранированы: сырой <script> не попадает в HTML.
    assert!(!html.contains("<script>"));
    assert!(!html.contains("alert(1)</script>"));
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(html.contains("&amp; &quot;quotes&quot;"));
    // Нет внешних ресурсов и скриптов.
    assert!(!html.contains("<script"));
    assert!(!html.contains("<link"));
    assert!(!html.contains("src=\"http"));
    assert!(!html.contains("href=\"http"));
    // Обязательные смысловые блоки отчёта.
    assert!(html.contains("Цель проекта"));
    assert!(html.contains("Причина"));
    assert!(html.contains("Обнаруженная проблема"));
    assert!(html.contains("Последствия"));
    assert!(html.contains("Рекомендация"));
    assert!(html.contains("Подтверждение"));
    assert!(html.contains("Рекомендации по приоритету"));
    assert!(html.contains(&report.disclaimer));

    // Для unclear-отчёта карточки проблем раскрыты (open) и содержат статус.
    let unclear = demo_project(ExampleKind::Unclear);
    let unclear_report =
        block_on(analyze(&unclear, AnalysisOptions::deterministic(), None)).expect("отчёт");
    let unclear_html = render_html(&unclear_report);
    assert!(unclear_html.contains("<details class=\"item\" open>"));
    assert!(unclear_html.contains("badge warn"));
    assert!(unclear_html.contains("Требует уточнения"));
}

#[test]
fn html_report_renders_markdown_in_fields_and_evidence() {
    let project = Project {
        name: "Markdown Report".to_string(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "README.md",
            "# Markdown Report\n\n## Цель проекта\nСервис для команд **позволяет** пользователям вести `задачи` и читать [документацию](https://example.com/docs).\n\n## Известные ограничения\n- Проблема: на Windows **не работает** импорт, обходной путь — [инструкция](https://example.com/workaround).\n",
        )],
    };
    let report =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("отчёт");
    let html = render_html(&report);

    assert!(html.contains("class=\"md\""), "{html}");
    assert!(html.contains("<strong>позволяет</strong>"), "{html}");
    assert!(html.contains("<code>задачи</code>"), "{html}");
    assert!(html.contains(
        "<a href=\"https://example.com/docs\" rel=\"noopener noreferrer\">документацию</a>"
    ));
    assert!(html.contains("<strong>не работает</strong>"), "{html}");
    assert!(html.contains("<a href=\"https://example.com/workaround\""));
    assert!(!html.contains("<script"));
    assert!(!html.contains("<link"));
}

#[test]
fn report_renders_build_check_failure_in_all_formats() {
    let project = demo_project(ExampleKind::Full);
    let mut report =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("отчёт");
    let temp_dir = std::env::temp_dir().join(format!(
        "handover-core-build-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&temp_dir).expect("temp");
    std::fs::write(temp_dir.join("bad.json"), "{\"x\": }").expect("json");
    report.build_check = Some(handover_core::run_build_check(&temp_dir));
    assert!(report
        .build_check
        .as_ref()
        .is_some_and(|check| check.is_failed()));

    let json = render_json(&report).expect("json");
    assert!(json.contains("\"build_check\""), "{json}");
    assert!(json.contains("\"status\": \"failed\""), "{json}");

    let markdown = render_markdown(&report);
    assert!(markdown.contains("## Проверка синтаксиса, сборки и компиляции"));
    assert!(markdown.contains("**Статус:** Ошибка"));
    assert!(markdown.contains("Синтаксис JSON"));
    assert!(markdown.contains("bad.json"));

    let text = render_text(&report);
    assert!(text.contains("ПРОВЕРКА СИНТАКСИСА, СБОРКИ И КОМПИЛЯЦИИ:"));
    assert!(text.contains("[Ошибка] Синтаксис JSON"));

    let html = render_html(&report);
    assert!(html.contains("Проверка синтаксиса, сборки и компиляции"));
    assert!(html.contains("build-check failed"));
    assert!(html.contains("Синтаксис JSON"));
    assert!(html.contains("bad.json"));
    assert!(!html.contains("<script"));
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn explainer_describes_static_analysis_stages() {
    let text = explainer();
    for needle in [
        "СТАТИЧЕСКИЙ АНАЛИЗ",
        "ВАЛИДАЦИЯ ВХОДА",
        "MARKDOWN-ПАРСЕР",
        "setext",
        "present",
        "unclear",
        "missing",
        "evidence",
        "Readiness",
        "AI-СЛОЙ",
        "РЕЗЕРВНЫЙ РЕЖИМ",
        "HTML",
    ] {
        assert!(text.contains(needle), "в explain нет «{needle}»");
    }
}

#[test]
fn checker_parses_setext_markdown_headings() {
    let project = Project {
        name: "Setext".into(),
        description: String::new(),
        materials: vec![ProjectMaterial::new(
            "README.md",
            "Цель проекта\n============\n\nСервис для команд позволяет пользователям вести общий список задач.\n\nЗависимости\n-----------\n\n- Rust 1.78\n- PostgreSQL 15\n",
        )],
    };
    let results = analyze_deterministic(&project).expect("результаты");
    let goal = result_by_id(&results, "project_goal");
    assert_eq!(goal.status, MaterialStatus::Present, "{}", goal.reason);
    let dependencies = result_by_id(&results, "dependencies");
    assert_eq!(
        dependencies.status,
        MaterialStatus::Present,
        "{}",
        dependencies.reason
    );
    assert!(dependencies
        .evidence
        .iter()
        .any(|item| item.contains("Rust 1.78")));
}

#[test]
fn example_kind_parse_and_labels() {
    assert_eq!(ExampleKind::parse("full"), Some(ExampleKind::Full));
    assert_eq!(
        ExampleKind::parse("INCOMPLETE"),
        Some(ExampleKind::Incomplete)
    );
    assert_eq!(ExampleKind::parse("unclear"), Some(ExampleKind::Unclear));
    assert_eq!(ExampleKind::parse("unknown"), None);
    for kind in ExampleKind::ALL {
        assert!(!kind.label().is_empty());
        assert!(!kind.as_str().is_empty());
        let project = demo_project(kind);
        assert!(validate_project(&project).is_ok());
    }
}
