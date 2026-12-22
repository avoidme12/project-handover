//! Интеграционные тесты CLI Handover AI.
//!
//! Запускают собранный бинарник `handover` как внешний процесс. Реальные
//! запросы к DeepSeek не выполняются: переменная DEEPSEEK_API_KEY удалена,
//! а сетевые сценарии проверяются только через резервный режим.

use handover_core::models::{
    AnalysisMode, AnalysisReport, ChecklistItem, ModePreference, Project, ResultSource,
};
use handover_core::{
    analyze, demo_project, render_markdown, render_text, AnalysisOptions, ExampleKind,
};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_handover")
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn example_path(kind: ExampleKind) -> PathBuf {
    workspace_root()
        .join("assets")
        .join("examples")
        .join(format!("{}.json", kind.as_str()))
}

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let number = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "handover-cli-test-{label}-{}-{number}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("создать временный каталог");
    dir
}

/// Изолированный каталог конфигурации, чтобы тесты не зависели от настроек пользователя.
fn isolated_home() -> &'static PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("handover-cli-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("создать изолированный HOME");
        dir
    })
}

/// Каталог конфигурации Handover AI внутри заданного домашнего каталога
/// (повторяет правила handover-platform для текущей ОС).
fn config_dir_in(home: &Path) -> PathBuf {
    if cfg!(target_os = "windows") {
        home.join("HandoverAI")
    } else if cfg!(target_os = "macos") {
        home.join("Library")
            .join("Application Support")
            .join("HandoverAI")
    } else {
        home.join("handover-ai")
    }
}

/// Переменные окружения AI-провайдеров, которые нужно убрать в тестах,
/// чтобы реальные ключи из окружения разработчика не вызывали платные API.
const AI_ENV_VARS: [&str; 16] = [
    "DEEPSEEK_API_KEY",
    "DEEPSEEK_MODEL",
    "DEEPSEEK_BASE_URL",
    "DEEPSEEK_TIMEOUT_SECS",
    "DEEPSEEK_MAX_RETRIES",
    "OPENAI_API_KEY",
    "ANTHROPIC_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "OPENROUTER_API_KEY",
    "GROQ_API_KEY",
    "MISTRAL_API_KEY",
    "XAI_API_KEY",
    "HANDOVER_AI_PROVIDER",
    "HANDOVER_AI_MODEL",
    "HANDOVER_AI_BASE_URL",
];

fn run_in(args: &[&str], home: &Path, extra_env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(binary());
    command
        .args(args)
        // Запускаем вне каталога репозитория: даже если в корне проекта есть
        // .env с реальным ключом, бинарник в тестах его не загрузит и не
        // выполнит платных запросов к AI-провайдерам.
        .current_dir(home)
        .env("XDG_CONFIG_HOME", home)
        .env("XDG_DATA_HOME", home)
        .env("HOME", home)
        .env("APPDATA", home)
        .env("LOCALAPPDATA", home)
        .env("USERPROFILE", home);
    for variable in AI_ENV_VARS {
        command.env_remove(variable);
    }
    for variable in [
        "HANDOVER_AI_TIMEOUT_SECS",
        "HANDOVER_AI_MAX_RETRIES",
        "HANDOVER_AI_BASE_URL",
    ] {
        command.env_remove(variable);
    }
    for (key, value) in extra_env {
        command.env(key, value);
    }
    command.output().expect("запустить handover")
}

fn run(args: &[&str]) -> Output {
    run_in(args, isolated_home(), &[])
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "код выхода: {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        stdout(output),
        stderr(output)
    );
}

fn analyze_deterministic_json(input: &Path) -> AnalysisReport {
    let input_text = input.to_string_lossy().to_string();
    let output = run(&[
        "analyze",
        "--input",
        &input_text,
        "--mode",
        "deterministic",
        "--format",
        "json",
    ]);
    assert_success(&output);
    serde_json::from_str(&stdout(&output)).expect("stdout должен быть корректным JSON-отчётом")
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(future)
}

/// Заменить строку с датой анализа на константу, чтобы сравнивать рендеры,
/// сформированные в разные моменты времени.
fn normalize_date_line(text: &str, prefix: &str) -> String {
    text.lines()
        .map(|line| {
            if line.starts_with(prefix) {
                format!("{prefix} <дата>")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn version_and_help_are_available() {
    let version = run(&["--version"]);
    assert_success(&version);
    assert!(
        stdout(&version).contains("handover 0.1.0"),
        "{}",
        stdout(&version)
    );

    let help = run(&["--help"]);
    assert_success(&help);
    let text = stdout(&help);
    for needle in [
        "analyze",
        "checklist",
        "example",
        "explain",
        "--help",
        "--version",
    ] {
        assert!(text.contains(needle), "в --help нет {needle}:\n{text}");
    }

    let analyze_help = run(&["analyze", "--help"]);
    assert_success(&analyze_help);
    let text = stdout(&analyze_help);
    for needle in [
        "--input",
        "--output",
        "--format",
        "--mode",
        "--provider",
        "--model",
    ] {
        assert!(text.contains(needle), "в analyze --help нет {needle}");
    }
}

#[test]
fn provider_flag_accepts_documented_ids() {
    let dir = temp_dir("provider-ids");
    let input = example_path(ExampleKind::Full);
    for provider in [
        "deepseek",
        "openai",
        "anthropic",
        "gemini",
        "openrouter",
        "groq",
        "mistral",
        "xai",
    ] {
        let output = run(&[
            "analyze",
            "--input",
            &input.to_string_lossy(),
            "--mode",
            "deterministic",
            "--provider",
            provider,
            "--format",
            "json",
        ]);
        assert_success(&output);
        let report: AnalysisReport = serde_json::from_str(&stdout(&output)).expect("JSON");
        assert_eq!(report.mode, AnalysisMode::Deterministic);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explain_command_prints_algorithm_description() {
    let output = run(&["explain"]);
    assert_success(&output);
    let text = stdout(&output);
    for needle in [
        "СТАТИЧЕСКИЙ АНАЛИЗ",
        "MARKDOWN-ПАРСЕР",
        "Readiness",
        "РЕЗЕРВНЫЙ РЕЖИМ",
    ] {
        assert!(text.contains(needle), "в handover explain нет {needle}");
    }
}

#[test]
fn html_export_works_for_report_and_checklist() {
    let dir = temp_dir("html-export");
    let input = example_path(ExampleKind::Full);
    let html_path = dir.join("report.html");
    let output = run(&[
        "analyze",
        "--input",
        &input.to_string_lossy(),
        "--mode",
        "deterministic",
        "--output",
        &html_path.to_string_lossy(),
    ]);
    assert_success(&output);
    assert!(stdout(&output).contains("Отчёт сохранён"));
    let html = std::fs::read_to_string(&html_path).expect("report.html");
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("<style>"));
    assert!(html.contains("Atlas CRM API"));
    assert!(html.contains("Проверка требований"));
    assert!(!html.contains("<script"));
    assert!(!html.to_lowercase().contains("api_key"));

    // --format html в stdout (без --output).
    let output = run(&[
        "analyze",
        "--input",
        &input.to_string_lossy(),
        "--mode",
        "deterministic",
        "--format",
        "html",
    ]);
    assert_success(&output);
    assert!(stdout(&output).starts_with("<!DOCTYPE html>"));

    // Чек-лист в HTML.
    let output = run(&["checklist", "--format", "html"]);
    assert_success(&output);
    let checklist_html = stdout(&output);
    assert!(checklist_html.starts_with("<!DOCTYPE html>"));
    assert!(checklist_html.contains("Чек-лист Handover AI"));
    assert!(checklist_html.contains("project_goal"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn checklist_command_outputs_all_formats() {
    let text = run(&["checklist"]);
    assert_success(&text);
    let text = stdout(&text);
    assert!(text.contains("Чек-лист Handover AI — 9 пунктов"));
    assert!(text.contains("project_goal"));
    assert!(text.contains("next_steps"));

    let markdown = run(&["checklist", "--format", "markdown"]);
    assert_success(&markdown);
    let markdown = stdout(&markdown);
    assert!(markdown.contains("# Чек-лист Handover AI"));
    assert!(markdown.contains("| `install_run` |"));

    let json = run(&["checklist", "--format", "json"]);
    assert_success(&json);
    let items: Vec<ChecklistItem> = serde_json::from_str(&stdout(&json)).expect("JSON чек-листа");
    assert_eq!(items.len(), 9);
    assert_eq!(items, handover_core::checklist().to_vec());
}

#[test]
fn example_commands_match_assets_and_core_demos() {
    for kind in ExampleKind::ALL {
        let output = run(&["example", "--type", kind.as_str()]);
        assert_success(&output);
        let project: Project = serde_json::from_str(&stdout(&output)).expect("JSON примера");
        assert_eq!(
            project,
            demo_project(kind),
            "пример {} расходится с core",
            kind.as_str()
        );

        let asset_text = std::fs::read_to_string(example_path(kind)).expect("файл assets/examples");
        let asset_project: Project = serde_json::from_str(&asset_text).expect("JSON ассета");
        assert_eq!(
            asset_project,
            project,
            "ассет {} расходится с handover example",
            kind.as_str()
        );
    }

    // Сохранение примера в файл.
    let dir = temp_dir("example-output");
    let path = dir.join("nested").join("incomplete.json");
    let output = run(&[
        "example",
        "--type",
        "incomplete",
        "--output",
        &path.to_string_lossy(),
    ]);
    assert_success(&output);
    assert!(stdout(&output).contains("Пример «incomplete» сохранён"));
    let project: Project =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("файл примера")).expect("JSON");
    assert_eq!(project, demo_project(ExampleKind::Incomplete));
}

#[test]
fn full_example_analyzes_to_same_report_as_core_engine() {
    let input = example_path(ExampleKind::Full);
    let cli_report = analyze_deterministic_json(&input);

    assert_eq!(cli_report.mode, AnalysisMode::Deterministic);
    assert_eq!(cli_report.readiness_percent, 100.0);
    assert_eq!(cli_report.counts.total, 9);
    assert_eq!(cli_report.counts.present, 9);
    assert_eq!(cli_report.counts.missing, 0);
    assert_eq!(cli_report.counts.unclear, 0);
    assert!(cli_report.recommendations.is_empty());
    assert_eq!(cli_report.results.len(), 9);

    // Тот же вход и режим через Core Engine (его же использует Desktop).
    let project: Project =
        serde_json::from_str(&std::fs::read_to_string(&input).expect("full.json")).expect("JSON");
    let core_report =
        block_on(analyze(&project, AnalysisOptions::deterministic(), None)).expect("core");

    let mut cli_normalized = cli_report.clone();
    let mut core_normalized = core_report.clone();
    core_normalized.generated_at = cli_normalized.generated_at.clone();
    assert_eq!(
        cli_normalized.readiness_percent,
        core_normalized.readiness_percent
    );
    assert_eq!(cli_normalized.results, core_normalized.results);
    assert_eq!(cli_normalized.counts, core_normalized.counts);
    assert_eq!(cli_normalized.mode, core_normalized.mode);
    assert_eq!(cli_normalized.verdict, core_normalized.verdict);
    assert_eq!(
        cli_normalized.recommendations,
        core_normalized.recommendations
    );
    cli_normalized.generated_at = core_normalized.generated_at.clone();
    assert_eq!(cli_normalized, core_normalized);
}

#[test]
fn incomplete_and_unclear_examples_have_expected_readiness() {
    let incomplete = analyze_deterministic_json(&example_path(ExampleKind::Incomplete));
    assert_eq!(incomplete.counts.present, 1);
    assert_eq!(incomplete.counts.missing, 8);
    assert_eq!(incomplete.counts.unclear, 0);
    assert_eq!(incomplete.readiness_percent, 100.0 / 9.0);
    assert_eq!(format!("{:.4}", incomplete.readiness_percent), "11.1111");

    let unclear = analyze_deterministic_json(&example_path(ExampleKind::Unclear));
    assert_eq!(unclear.counts.present, 0);
    assert_eq!(unclear.counts.missing, 0);
    assert_eq!(unclear.counts.unclear, 9);
    assert_eq!(unclear.readiness_percent, 0.0);
    assert!(unclear
        .results
        .iter()
        .all(|result| result.status == handover_core::MaterialStatus::Unclear));
}

#[test]
fn analyze_writes_json_markdown_and_text_output_files() {
    let dir = temp_dir("outputs");
    let input = example_path(ExampleKind::Full);
    let input_text = input.to_string_lossy().to_string();

    // JSON определяется по расширению .json (без --format).
    let json_path = dir.join("report.json");
    let output = run(&[
        "analyze",
        "--input",
        &input_text,
        "--mode",
        "deterministic",
        "--output",
        &json_path.to_string_lossy(),
    ]);
    assert_success(&output);
    let message = stdout(&output);
    assert!(message.contains("Отчёт сохранён"), "{message}");
    assert!(message.contains("Готовность: 100%"), "{message}");
    let json_text = std::fs::read_to_string(&json_path).expect("report.json");
    let report: AnalysisReport = serde_json::from_str(&json_text).expect("JSON отчёта");
    assert_eq!(report.readiness_percent, 100.0);
    assert_eq!(report.mode, AnalysisMode::Deterministic);
    let value: serde_json::Value = serde_json::from_str(&json_text).expect("value");
    assert_eq!(value["schema_version"], "1.0");

    // Markdown: содержимое совпадает с рендерером Core Engine.
    let md_path = dir.join("report.md");
    let output = run(&[
        "analyze",
        "--input",
        &input_text,
        "--mode",
        "deterministic",
        "--output",
        &md_path.to_string_lossy(),
    ]);
    assert_success(&output);
    let md_text = std::fs::read_to_string(&md_path).expect("report.md");
    assert!(md_text.contains("# Handover AI — отчёт о готовности к передаче"));
    assert!(md_text.contains("Готовность материалов:** 100%"));
    assert!(md_text.contains("## Проверка требований"));
    assert!(md_text.contains("**Причина:**"));
    assert!(md_text.contains("**Последствия:**"));
    assert!(md_text.contains("**Рекомендация:**"));
    // Сравнение с Core-рендерером (игнорируем только строку с датой анализа).
    let core_report = report.clone();
    let rendered = render_markdown(&core_report);
    assert_eq!(
        normalize_date_line(&md_text, "- **Дата анализа:**"),
        normalize_date_line(&rendered, "- **Дата анализа:**")
    );

    // TXT: содержимое совпадает с рендерером Core Engine (кроме даты).
    let txt_path = dir.join("report.txt");
    let output = run(&[
        "analyze",
        "--input",
        &input_text,
        "--mode",
        "deterministic",
        "--format",
        "text",
        "--output",
        &txt_path.to_string_lossy(),
    ]);
    assert_success(&output);
    let txt_text = std::fs::read_to_string(&txt_path).expect("report.txt");
    assert!(txt_text.contains("HANDOVER AI — ОТЧЁТ О ГОТОВНОСТИ К ПЕРЕДАЧЕ"));
    assert!(txt_text.contains("ГОТОВНОСТЬ: 100%"));
    assert!(txt_text.contains("Причина:"));
    let rendered_text = render_text(&core_report);
    assert_eq!(
        normalize_date_line(&txt_text, "Дата анализа:"),
        normalize_date_line(&rendered_text, "Дата анализа:")
    );
}

#[test]
fn explicit_format_overrides_extension_and_unknown_extension_errors() {
    let dir = temp_dir("format");
    let input = example_path(ExampleKind::Full);
    let input_text = input.to_string_lossy().to_string();

    let out_path = dir.join("report.data");
    let output = run(&[
        "analyze",
        "--input",
        &input_text,
        "--mode",
        "deterministic",
        "--format",
        "json",
        "--output",
        &out_path.to_string_lossy(),
    ]);
    assert_success(&output);
    let report: AnalysisReport =
        serde_json::from_str(&std::fs::read_to_string(&out_path).expect("report.data"))
            .expect("JSON несмотря на расширение");
    assert_eq!(report.readiness_percent, 100.0);

    let bad_path = dir.join("report.unknown");
    let output = run(&[
        "analyze",
        "--input",
        &input_text,
        "--mode",
        "deterministic",
        "--output",
        &bad_path.to_string_lossy(),
    ]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Не удалось определить формат"));
}

#[test]
fn ai_mode_without_key_falls_back_to_deterministic_report() {
    let input = example_path(ExampleKind::Incomplete);
    let input_text = input.to_string_lossy().to_string();
    let output = run(&[
        "analyze",
        "--input",
        &input_text,
        "--mode",
        "ai",
        "--format",
        "json",
    ]);
    assert_success(&output);
    let report: AnalysisReport = serde_json::from_str(&stdout(&output)).expect("JSON отчёта");
    assert_eq!(report.mode, AnalysisMode::AiFallback);
    assert!(report.mode_details.fallback_used);
    let reason = report.mode_details.fallback_reason.as_deref().unwrap_or("");
    assert!(reason.contains("DEEPSEEK_API_KEY"), "{reason}");
    assert_eq!(report.counts.present, 1);
    assert_eq!(report.counts.missing, 8);
    assert!(report
        .results
        .iter()
        .all(|result| result.source == ResultSource::DeterministicFallback));
    // В резервном режиме результаты те же, что в детерминированном.
    let deterministic = analyze_deterministic_json(&input);
    assert_eq!(report.readiness_percent, deterministic.readiness_percent);
    assert_eq!(report.verdict, deterministic.verdict);
    assert_eq!(report.counts, deterministic.counts);
}

#[test]
fn deterministic_mode_works_without_api_key_and_prints_warning_free_json() {
    let input = example_path(ExampleKind::Unclear);
    let input_text = input.to_string_lossy().to_string();
    let output = run(&[
        "analyze",
        "--input",
        &input_text,
        "--mode",
        "deterministic",
        "--format",
        "json",
    ]);
    assert_success(&output);
    // stdout — только валидный JSON (без предупреждений).
    let report: AnalysisReport = serde_json::from_str(&stdout(&output)).expect("чистый JSON");
    assert_eq!(report.mode, AnalysisMode::Deterministic);
    assert_eq!(report.counts.unclear, 9);
    assert!(!stdout(&output).contains("DEEPSEEK_API_KEY"));
}

#[test]
fn invalid_inputs_fail_with_clear_messages_and_nonzero_exit_code() {
    let dir = temp_dir("invalid");
    let missing = dir.join("does-not-exist.json");
    let output = run(&["analyze", "--input", &missing.to_string_lossy()]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Ошибка:"), "{}", stderr(&output));

    let broken = dir.join("broken.json");
    std::fs::write(&broken, "{ это не json").expect("записать");
    let output = run(&["analyze", "--input", &broken.to_string_lossy()]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("Не удалось разобрать JSON проекта"),
        "{}",
        stderr(&output)
    );

    let empty_material = dir.join("empty-material.json");
    std::fs::write(
        &empty_material,
        r#"{"name":"Demo","materials":[{"name":"README.md","content":"   "}]}"#,
    )
    .expect("записать");
    let output = run(&[
        "analyze",
        "--input",
        &empty_material.to_string_lossy(),
        "--mode",
        "deterministic",
    ]);
    assert!(!output.status.success());
    let message = stderr(&output);
    assert!(
        message.contains("не удалось сформировать отчёт"),
        "{message}"
    );
    assert!(message.contains("Материал «README.md» пуст"), "{message}");
    assert_eq!(
        message.matches("Материал «README.md» пуст").count(),
        1,
        "сообщение валидации не должно дублироваться: {message}"
    );

    let not_utf8 = dir.join("binary.json");
    std::fs::write(&not_utf8, [0xff, 0xfe, 0xfd]).expect("записать");
    let output = run(&["analyze", "--input", &not_utf8.to_string_lossy()]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("UTF-8"), "{}", stderr(&output));
}

#[test]
fn duplicate_material_error_is_not_repeated_in_cli_output() {
    let dir = temp_dir("duplicate");
    let input = dir.join("dup.json");
    std::fs::write(
        &input,
        r#"{"name":"Demo","materials":[{"name":"A.md","content":"one"},{"name":"A.md","content":"two"}]}"#,
    )
    .expect("записать");
    let output = run(&[
        "analyze",
        "--input",
        &input.to_string_lossy(),
        "--mode",
        "deterministic",
    ]);
    assert!(!output.status.success());
    let message = stderr(&output);
    assert!(message.contains("добавлен несколько раз"), "{message}");
    assert_eq!(
        message.matches("добавлен несколько раз").count(),
        1,
        "текст ошибки не должен повторяться: {message}"
    );
    assert!(
        !message.contains("Некорректные входные данные"),
        "{message}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stored_openai_key_auto_detected_and_provider_flag_supported() {
    let home = temp_dir("stored-openai-home");
    let config_dir = config_dir_in(&home);
    std::fs::create_dir_all(&config_dir).expect("config dir");
    std::fs::write(
        config_dir.join("credentials.json"),
        "{\n  \"keys\": {\n    \"openai\": \"sk-openai-test-key\"\n  }\n}\n",
    )
    .expect("credentials");

    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    drop(listener);
    let base_url = format!("http://{addr}");
    let input = example_path(ExampleKind::Full);
    let input_text = input.to_string_lossy().to_string();
    let extra_env = [
        ("HANDOVER_AI_BASE_URL", base_url.as_str()),
        ("HANDOVER_AI_TIMEOUT_SECS", "2"),
        ("HANDOVER_AI_MAX_RETRIES", "0"),
    ];

    // Без --provider: единственный сохранённый ключ — OpenAI, автоопределение
    // выбирает его (DeepSeek без ключа пропускается).
    let output = run_in(
        &[
            "analyze",
            "--input",
            &input_text,
            "--mode",
            "ai",
            "--format",
            "json",
        ],
        &home,
        &extra_env,
    );
    assert_success(&output);
    let report: AnalysisReport = serde_json::from_str(&stdout(&output)).expect("JSON");
    assert_eq!(report.mode, AnalysisMode::AiFallback);
    assert_eq!(report.mode_details.provider.as_deref(), Some("openai"));
    assert_eq!(report.mode_details.model.as_deref(), Some("gpt-4o-mini"));
    assert!(!stdout(&output).contains("sk-openai-test-key"));

    // Явные --provider openai --model gpt-test переопределяют выбор и модель.
    let output = run_in(
        &[
            "analyze",
            "--input",
            &input_text,
            "--mode",
            "ai",
            "--provider",
            "openai",
            "--model",
            "gpt-test",
            "--format",
            "json",
        ],
        &home,
        &extra_env,
    );
    assert_success(&output);
    let report: AnalysisReport = serde_json::from_str(&stdout(&output)).expect("JSON");
    assert_eq!(report.mode, AnalysisMode::AiFallback);
    assert_eq!(report.mode_details.provider.as_deref(), Some("openai"));
    assert_eq!(report.mode_details.model.as_deref(), Some("gpt-test"));
    let reason = report.mode_details.fallback_reason.as_deref().unwrap_or("");
    assert!(reason.contains("AI-анализ недоступен"), "{reason}");

    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn oversized_input_file_is_rejected_before_parsing() {
    let dir = temp_dir("oversized");
    let path = dir.join("huge.json");
    let size = handover_core::limits::MAX_INPUT_FILE_BYTES as usize + 1;
    std::fs::write(&path, vec![b' '; size]).expect("записать большой файл");
    let output = run(&[
        "analyze",
        "--input",
        &path.to_string_lossy(),
        "--mode",
        "deterministic",
    ]);
    assert!(!output.status.success());
    let message = stderr(&output);
    assert!(message.contains("слишком большой"), "{message}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saved_settings_define_default_mode_for_cli() {
    // Проверяем, что настройки из платформенного каталога используются,
    // если --mode не указан: сохраняем "ai" и получаем резервный режим без ключа.
    let home = temp_dir("settings-home");
    let config_dir = config_dir_in(&home);
    std::fs::create_dir_all(&config_dir).expect("config dir");
    std::fs::write(
        config_dir.join("settings.json"),
        "{\n  \"default_mode\": \"ai\"\n}\n",
    )
    .expect("settings");
    let input = example_path(ExampleKind::Full);
    let output = run_in(
        &[
            "analyze",
            "--input",
            &input.to_string_lossy(),
            "--format",
            "json",
        ],
        &home,
        &[],
    );
    assert_success(&output);
    let report: AnalysisReport = serde_json::from_str(&stdout(&output)).expect("JSON отчёта");
    assert_eq!(report.mode, AnalysisMode::AiFallback);
    assert!(report.mode_details.fallback_used);
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn stored_api_key_is_used_by_cli_without_environment_variable() {
    // Ключ сохранён в credentials.json (как после «Сохранить ключ» в Desktop),
    // переменной окружения нет. Вместо DeepSeek указываем закрытый локальный
    // порт: если ключ подхвачен, CLI попытается вызвать AI и сформирует
    // резервный отчёт ai_fallback (а не обычный deterministic).
    let home = temp_dir("stored-key-home");
    let config_dir = config_dir_in(&home);
    std::fs::create_dir_all(&config_dir).expect("config dir");
    std::fs::write(
        config_dir.join("credentials.json"),
        "{\n  \"api_key\": \"sk-stored-test-key\"\n}\n",
    )
    .expect("credentials");

    // Закрытый порт: соединение будет отклонено без реального запроса.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    drop(listener);
    let base_url = format!("http://{addr}");

    let input = example_path(ExampleKind::Full);
    let output = run_in(
        &[
            "analyze",
            "--input",
            &input.to_string_lossy(),
            "--format",
            "json",
        ],
        &home,
        &[
            ("DEEPSEEK_BASE_URL", base_url.as_str()),
            ("DEEPSEEK_TIMEOUT_SECS", "2"),
            ("DEEPSEEK_MAX_RETRIES", "0"),
        ],
    );
    assert_success(&output);
    let report: AnalysisReport = serde_json::from_str(&stdout(&output)).expect("JSON отчёта");
    assert_eq!(report.mode, AnalysisMode::AiFallback);
    assert!(report.mode_details.fallback_used);
    assert_eq!(report.mode_details.provider.as_deref(), Some("deepseek"));
    let reason = report.mode_details.fallback_reason.as_deref().unwrap_or("");
    assert!(reason.contains("AI-анализ недоступен"), "{reason}");
    assert_eq!(report.readiness_percent, 100.0);
    assert!(report
        .results
        .iter()
        .all(|result| result.source == ResultSource::DeterministicFallback));
    // Ключ не попадает в отчёт.
    assert!(!stdout(&output).contains("sk-stored-test-key"));
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn mode_preference_default_is_auto() {
    assert_eq!(ModePreference::default(), ModePreference::Auto);
}

#[test]
fn verify_command_reports_syntax_errors_and_exit_code() {
    let broken = temp_dir("verify-broken");
    std::fs::write(broken.join("bad.json"), "{\"broken\": }").expect("записать JSON");
    let output = run(&["verify", &broken.to_string_lossy(), "--format", "json"]);
    assert!(
        !output.status.success(),
        "verify должен вернуть ненулевой код при ошибке: {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        stdout(&output),
        stderr(&output)
    );
    let report: handover_core::build_check::BuildCheckReport =
        serde_json::from_str(&stdout(&output)).expect("JSON проверки сборки");
    assert_eq!(
        report.status,
        handover_core::build_check::BuildCheckStatus::Failed
    );
    assert!(
        report.summary.contains("Синтаксис JSON"),
        "{}",
        report.summary
    );
    let json_check = report
        .checks
        .iter()
        .find(|check| check.name == "Синтаксис JSON")
        .expect("проверка JSON");
    assert!(
        json_check.output.contains("bad.json"),
        "{}",
        json_check.output
    );

    let good = temp_dir("verify-good");
    std::fs::write(good.join("good.json"), "{\"ok\": true}").expect("записать JSON");
    let output = run(&["verify", &good.to_string_lossy(), "--format", "json"]);
    assert_success(&output);
    let report: handover_core::build_check::BuildCheckReport =
        serde_json::from_str(&stdout(&output)).expect("JSON проверки сборки");
    assert_eq!(
        report.status,
        handover_core::build_check::BuildCheckStatus::Passed
    );
    let _ = std::fs::remove_dir_all(&broken);
    let _ = std::fs::remove_dir_all(&good);
}

#[test]
fn analyze_with_project_dir_attaches_build_check() {
    let dir = temp_dir("analyze-build");
    std::fs::write(dir.join("broken.json"), "{\"a\": 1,}").expect("записать JSON");
    let input = example_path(ExampleKind::Full);
    let output = run(&[
        "analyze",
        "--input",
        &input.to_string_lossy(),
        "--mode",
        "deterministic",
        "--project-dir",
        &dir.to_string_lossy(),
        "--format",
        "json",
    ]);
    assert_success(&output);
    let report: AnalysisReport = serde_json::from_str(&stdout(&output)).expect("JSON отчёта");
    let build = report.build_check.expect("секция проверки сборки");
    assert_eq!(
        build.status,
        handover_core::build_check::BuildCheckStatus::Failed
    );
    assert!(
        build.summary.contains("Синтаксис JSON"),
        "{}",
        build.summary
    );
    assert!(stderr(&output).contains("Проверка сборки: ошибка"));

    let html_path = dir.join("report.html");
    let output = run(&[
        "analyze",
        "--input",
        &input.to_string_lossy(),
        "--mode",
        "deterministic",
        "--project-dir",
        &dir.to_string_lossy(),
        "--output",
        &html_path.to_string_lossy(),
    ]);
    assert_success(&output);
    assert!(stdout(&output).contains("Проверка сборки: Ошибка"));
    let html = std::fs::read_to_string(&html_path).expect("report.html");
    assert!(html.contains("Проверка синтаксиса, сборки и компиляции"));
    assert!(html.contains("Синтаксис JSON"));
    assert!(html.contains("broken.json"));
    assert!(!html.contains("<script"));
    let _ = std::fs::remove_dir_all(&dir);
}
