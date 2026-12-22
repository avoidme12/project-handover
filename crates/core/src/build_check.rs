//! Проверка синтаксиса, сборки и компиляции проекта.
//!
//! Модуль запускает только явно разрешённые команды сборки/проверки в
//! выбранном каталоге (без shell-интерпретации), с тайм-аутом и ограничением
//! объёма вывода. Это отдельная от анализа документации операция: она
//! выполняется только по явному запросу (`handover verify`, `handover analyze
//! --project-dir`, Desktop-чекбокс) и никогда не запускается при обычном
//! анализе текстовых материалов.
//!
//! Поддерживаются:
//! - синтаксис JSON (встроенный парсер), JavaScript (`node --check`), Python
//!   (`compile`), shell (`bash -n`);
//! - Rust / Cargo (`cargo build --workspace --all-targets`);
//! - Node.js / Next.js (JSON, JS-синтаксис, `tsc --noEmit` при наличии,
//!   `npm run build` при установленных зависимостях);
//! - CMake / C++ (конфигурация во временном каталоге и `cmake --build`);
//! - Go (`go build ./...`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// Тайм-аут команды по умолчанию (секунды).
pub const DEFAULT_TIMEOUT_SECS: u64 = 180;
/// Максимальный объём вывода одной проверки (символы).
pub const DEFAULT_MAX_OUTPUT_CHARS: usize = 6000;

const MAX_SCAN_DEPTH: usize = 4;
const MAX_JSON_FILES: usize = 200;
const MAX_SCRIPT_FILES: usize = 100;
const MAX_JSON_BYTES: u64 = 512 * 1024;
const SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "target",
    "build",
    "dist",
    "out",
    ".next",
    ".nuxt",
    ".venv",
    "venv",
    "__pycache__",
    "vendor",
    ".idea",
    ".vscode",
    "coverage",
    ".turbo",
    ".cache",
];

/// Статус проверки (общий для отчёта и отдельных проверок).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildCheckStatus {
    /// Все выполненные проверки пройдены.
    Passed,
    /// Хотя бы одна проверка завершилась ошибкой.
    Failed,
    /// Часть проверок не выполнялась (нет инструмента/зависимостей).
    Incomplete,
    /// Ни одна проверка не выполнялась.
    Skipped,
}

impl BuildCheckStatus {
    /// Короткая подпись для интерфейса и отчётов.
    pub fn label(self) -> &'static str {
        match self {
            BuildCheckStatus::Passed => "Пройдено",
            BuildCheckStatus::Failed => "Ошибка",
            BuildCheckStatus::Incomplete => "Частично",
            BuildCheckStatus::Skipped => "Не проверялось",
        }
    }
}

/// Этап проверки.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildCheckKind {
    /// Проверка синтаксиса.
    Syntax,
    /// Компиляция / проверка типов.
    Compile,
    /// Сборка.
    Build,
    /// Конфигурация сборочной системы.
    Configure,
}

impl BuildCheckKind {
    /// Подпись этапа.
    pub fn label(self) -> &'static str {
        match self {
            BuildCheckKind::Syntax => "Синтаксис",
            BuildCheckKind::Compile => "Компиляция",
            BuildCheckKind::Build => "Сборка",
            BuildCheckKind::Configure => "Конфигурация",
        }
    }
}

/// Результат одной проверки.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildCheck {
    /// Этап проверки.
    pub kind: BuildCheckKind,
    /// Человекочитаемое название проверки.
    pub name: String,
    /// Статус проверки.
    pub status: BuildCheckStatus,
    /// Команда или способ проверки (для прозрачности).
    pub command: String,
    /// Код выхода процесса, если он запускался.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Длительность проверки в миллисекундах.
    pub duration_ms: u64,
    /// Вывод команды (ограниченный по длине); для ошибок содержит детали.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
    /// Пояснение (например, причина пропуска или тайм-аута).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Итоговая проверка синтаксиса, сборки и компиляции проекта.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildCheckReport {
    /// Итоговый статус.
    pub status: BuildCheckStatus,
    /// Определённый тип проекта.
    pub project_kind: String,
    /// Краткий итог; при ошибке содержит первую ошибку.
    pub summary: String,
    /// Общая длительность проверки в миллисекундах.
    pub duration_ms: u64,
    /// Имя проверенного каталога (без полного пути).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
    /// Отдельные проверки.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<BuildCheck>,
}

impl BuildCheckReport {
    /// Была ли проверка неуспешной.
    pub fn is_failed(&self) -> bool {
        self.status == BuildCheckStatus::Failed
    }

    /// Количество неуспешных проверок.
    pub fn failed_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| check.status == BuildCheckStatus::Failed)
            .count()
    }
}

/// Параметры проверки синтаксиса, сборки и компиляции.
#[derive(Debug, Clone)]
pub struct BuildCheckOptions {
    /// Тайм-аут одной команды.
    pub timeout: Duration,
    /// Максимальный объём вывода одной проверки (символы).
    pub max_output_chars: usize,
}

impl Default for BuildCheckOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECS),
            max_output_chars: DEFAULT_MAX_OUTPUT_CHARS,
        }
    }
}

/// Выполнить проверку синтаксиса, сборки и компиляции с параметрами по умолчанию.
pub fn run_build_check(dir: &Path) -> BuildCheckReport {
    run_build_check_with(dir, &BuildCheckOptions::default())
}

/// Выполнить проверку синтаксиса, сборки и компиляции в каталоге `dir`.
pub fn run_build_check_with(dir: &Path, options: &BuildCheckOptions) -> BuildCheckReport {
    let started = Instant::now();
    let directory = dir
        .file_name()
        .and_then(|name| name.to_str())
        .map(ToString::to_string);
    if !dir.is_dir() {
        return BuildCheckReport {
            status: BuildCheckStatus::Skipped,
            project_kind: "Не определён".to_string(),
            summary: format!("Каталог проекта не найден: {}", dir.display()),
            duration_ms: started.elapsed().as_millis() as u64,
            directory,
            checks: Vec::new(),
        };
    }

    let mut checks: Vec<BuildCheck> = Vec::new();
    let mut kinds: BTreeSet<&'static str> = BTreeSet::new();

    checks.extend(json_syntax_check(dir, options));

    if dir.join("Cargo.toml").is_file() {
        kinds.insert("Rust (Cargo)");
        checks.push(cargo_check(dir, options));
    }

    if dir.join("package.json").is_file() {
        kinds.insert(node_project_kind(dir));
        checks.extend(node_checks(dir, options));
    }

    if dir.join("CMakeLists.txt").is_file() {
        kinds.insert("CMake / C++");
        checks.extend(cmake_checks(dir, options));
    }

    if dir.join("go.mod").is_file() {
        kinds.insert("Go");
        checks.push(go_check(dir, options));
    }

    let python_files = collect_files(dir, &["py"], MAX_SCRIPT_FILES, MAX_SCAN_DEPTH, false);
    if !python_files.is_empty() {
        kinds.insert("Python");
        checks.push(python_check(dir, &python_files, options));
    }

    let shell_files = collect_files(dir, &["sh"], MAX_SCRIPT_FILES, MAX_SCAN_DEPTH, false);
    if !shell_files.is_empty() {
        kinds.insert("Shell");
        checks.push(shell_check(dir, &shell_files, options));
    }

    let project_kind = if kinds.is_empty() {
        "Общие файлы проекта".to_string()
    } else {
        kinds.into_iter().collect::<Vec<_>>().join(" · ")
    };
    let (status, summary) = summarize_checks(&checks);
    BuildCheckReport {
        status,
        project_kind,
        summary,
        duration_ms: started.elapsed().as_millis() as u64,
        directory,
        checks,
    }
}

fn node_project_kind(dir: &Path) -> &'static str {
    let package = read_package_json(dir);
    let is_next = package
        .as_ref()
        .and_then(|value| value.get("dependencies"))
        .and_then(|deps| deps.get("next"))
        .is_some()
        || dir.join("next.config.js").is_file()
        || dir.join("next.config.mjs").is_file()
        || dir.join("next.config.ts").is_file();
    if is_next {
        "Next.js (Node.js)"
    } else {
        "Node.js"
    }
}

fn read_package_json(dir: &Path) -> Option<serde_json::Value> {
    let text = fs::read_to_string(dir.join("package.json")).ok()?;
    serde_json::from_str(&text).ok()
}

fn summarize_checks(checks: &[BuildCheck]) -> (BuildCheckStatus, String) {
    if checks.is_empty() {
        return (
            BuildCheckStatus::Skipped,
            "Не найдено файлов и инструментов, подходящих для проверки.".to_string(),
        );
    }
    let failed: Vec<&BuildCheck> = checks
        .iter()
        .filter(|check| check.status == BuildCheckStatus::Failed)
        .collect();
    if !failed.is_empty() {
        let first = failed[0];
        let detail = error_excerpt(first);
        return (
            BuildCheckStatus::Failed,
            format!(
                "Обнаружены ошибки: не пройдено {} из {} проверок. {} — {}",
                failed.len(),
                checks.len(),
                first.name,
                detail
            ),
        );
    }
    let skipped: Vec<&BuildCheck> = checks
        .iter()
        .filter(|check| check.status == BuildCheckStatus::Skipped)
        .collect();
    let passed = checks
        .iter()
        .filter(|check| check.status == BuildCheckStatus::Passed)
        .count();
    if skipped.is_empty() {
        return (
            BuildCheckStatus::Passed,
            format!("Все проверки пройдены ({}).", checks.len()),
        );
    }
    let first_skipped = skipped[0];
    let reason = first_skipped
        .note
        .clone()
        .unwrap_or_else(|| "проверка пропущена".to_string());
    if passed == 0 {
        return (
            BuildCheckStatus::Skipped,
            format!(
                "Проверка не выполнялась: {} — {}.",
                first_skipped.name, reason
            ),
        );
    }
    (
        BuildCheckStatus::Incomplete,
        format!(
            "Проверено частично: пройдено {}, пропущено {} из {}. {} — {}",
            passed,
            skipped.len(),
            checks.len(),
            first_skipped.name,
            reason
        ),
    )
}

fn error_excerpt(check: &BuildCheck) -> String {
    if let Some(line) = check.output.lines().find(|line| {
        let lower = line.to_lowercase();
        lower.contains("error")
            || lower.contains("fatal")
            || lower.contains("ошибка")
            || lower.contains("failed")
            || lower.contains("not found")
            || lower.contains("exception")
    }) {
        return truncate_chars(line.trim(), 220);
    }
    if let Some(line) = check.output.lines().find(|line| !line.trim().is_empty()) {
        return truncate_chars(line.trim(), 220);
    }
    if let Some(note) = &check.note {
        return truncate_chars(note, 220);
    }
    "без подробностей".to_string()
}

// ---------------------------------------------------------------------------
// Отдельные проверки
// ---------------------------------------------------------------------------

fn json_syntax_check(dir: &Path, options: &BuildCheckOptions) -> Vec<BuildCheck> {
    let started = Instant::now();
    let files = collect_files(dir, &["json"], MAX_JSON_FILES, 3, true);
    if files.is_empty() {
        return Vec::new();
    }
    let mut checked = 0usize;
    let mut errors = Vec::new();
    for path in &files {
        let relative = relative_display(dir, path);
        let metadata = match fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(error) => {
                errors.push(format!("{relative}: не удалось прочитать файл ({error})"));
                continue;
            }
        };
        if metadata.len() > MAX_JSON_BYTES {
            continue;
        }
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) => {
                errors.push(format!("{relative}: не удалось прочитать UTF-8 ({error})"));
                continue;
            }
        };
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(_) => checked += 1,
            Err(error) => errors.push(format!(
                "{relative}:{}:{}: {}",
                error.line(),
                error.column(),
                error
            )),
        }
    }
    if checked == 0 && errors.is_empty() {
        return Vec::new();
    }
    let failed = !errors.is_empty();
    vec![BuildCheck {
        kind: BuildCheckKind::Syntax,
        name: "Синтаксис JSON".to_string(),
        status: if failed {
            BuildCheckStatus::Failed
        } else {
            BuildCheckStatus::Passed
        },
        command: "встроенный парсер JSON".to_string(),
        exit_code: None,
        duration_ms: started.elapsed().as_millis() as u64,
        output: truncate_output(&errors.join("\n"), options.max_output_chars),
        note: Some(format!(
            "Проверено JSON-файлов: {checked}; ошибок: {}.",
            errors.len()
        )),
    }]
}

fn cargo_check(dir: &Path, options: &BuildCheckOptions) -> BuildCheck {
    let name = "Компиляция и сборка Rust (Cargo)".to_string();
    let display = "cargo build --workspace --all-targets --message-format=short".to_string();
    let Some(cargo) = find_tool(&["cargo"]) else {
        return skipped_check(
            BuildCheckKind::Compile,
            name,
            display,
            "cargo не найден в PATH (проверьте установку Rust/Cargo).",
        );
    };
    let args = vec![
        "build".to_string(),
        "--workspace".to_string(),
        "--all-targets".to_string(),
        "--message-format=short".to_string(),
    ];
    let outcome = run_command(
        &cargo,
        &args,
        dir,
        options.timeout,
        options.max_output_chars,
    );
    check_from_outcome(BuildCheckKind::Compile, name, display, outcome, options)
}

fn node_checks(dir: &Path, options: &BuildCheckOptions) -> Vec<BuildCheck> {
    let mut checks = Vec::new();
    let package = read_package_json(dir);
    let has_build_script = package
        .as_ref()
        .and_then(|value| value.get("scripts"))
        .and_then(|scripts| scripts.get("build"))
        .and_then(|script| script.as_str())
        .map(|script| !script.trim().is_empty())
        .unwrap_or(false);

    let js_files = collect_files(dir, &["js", "mjs", "cjs"], 60, MAX_SCAN_DEPTH, false);
    if !js_files.is_empty() {
        checks.push(js_syntax_check(dir, &js_files, options));
    }

    let ts_files = collect_files(dir, &["ts", "tsx"], 1, MAX_SCAN_DEPTH, false);
    if dir.join("tsconfig.json").is_file() || !ts_files.is_empty() {
        checks.push(typescript_check(dir, options));
    }

    if has_build_script {
        let name = "Сборка Node.js (npm run build)".to_string();
        let display = "npm run build".to_string();
        if !dir.join("node_modules").is_dir() {
            checks.push(skipped_check(
                BuildCheckKind::Build,
                name,
                display,
                "Зависимости не установлены (нет node_modules) — сборка не запускалась.",
            ));
        } else if let Some(npm) = find_tool(&["npm", "npm.cmd"]) {
            let args = vec!["run".to_string(), "build".to_string()];
            let outcome = run_command(&npm, &args, dir, options.timeout, options.max_output_chars);
            checks.push(check_from_outcome(
                BuildCheckKind::Build,
                name,
                display,
                outcome,
                options,
            ));
        } else {
            checks.push(skipped_check(
                BuildCheckKind::Build,
                name,
                display,
                "npm не найден в PATH — сборка не запускалась.",
            ));
        }
    } else if package.is_some() {
        checks.push(skipped_check(
            BuildCheckKind::Build,
            "Сборка Node.js".to_string(),
            "npm run build".to_string(),
            "В package.json нет скрипта build — сборка не запускалась.",
        ));
    }

    checks
}

fn js_syntax_check(dir: &Path, files: &[PathBuf], options: &BuildCheckOptions) -> BuildCheck {
    let name = "Синтаксис JavaScript / Node.js".to_string();
    let display = format!("node --check <{} файлов>", files.len());
    let Some(node) = find_tool(&["node", "node.exe"]) else {
        return skipped_check(
            BuildCheckKind::Syntax,
            name,
            display,
            "node не найден в PATH — JS-файлы не проверялись.",
        );
    };
    let started = Instant::now();
    let mut errors = Vec::new();
    let mut checked = 0usize;
    for file in files {
        let relative = relative_display(dir, file);
        let args = vec![OsString::from("--check"), OsString::from(relative.as_str())];
        let outcome = run_command_raw(
            &node,
            &args,
            dir,
            options.timeout.min(Duration::from_secs(30)),
            options.max_output_chars,
        );
        if let Some(error) = outcome.spawn_error {
            return skipped_check(
                BuildCheckKind::Syntax,
                name,
                display,
                &format!("node не запустился: {error}"),
            );
        }
        if outcome.timed_out || outcome.exit_code != Some(0) {
            let detail = if outcome.timed_out {
                "превышен тайм-аут".to_string()
            } else {
                truncate_chars(outcome.output.trim(), 400)
            };
            errors.push(format!("{relative}: {detail}"));
            if errors.len() >= 10 {
                break;
            }
        } else {
            checked += 1;
        }
    }
    let failed = !errors.is_empty();
    BuildCheck {
        kind: BuildCheckKind::Syntax,
        name,
        status: if failed {
            BuildCheckStatus::Failed
        } else {
            BuildCheckStatus::Passed
        },
        command: display,
        exit_code: if failed { Some(1) } else { Some(0) },
        duration_ms: started.elapsed().as_millis() as u64,
        output: truncate_output(&errors.join("\n"), options.max_output_chars),
        note: Some(format!(
            "Проверено JS-файлов: {checked}; ошибок: {}.",
            errors.len()
        )),
    }
}

fn typescript_check(dir: &Path, options: &BuildCheckOptions) -> BuildCheck {
    let name = "Компиляция TypeScript (tsc --noEmit)".to_string();
    let display = "tsc --noEmit".to_string();
    let candidate = if cfg!(windows) {
        dir.join("node_modules").join(".bin").join("tsc.cmd")
    } else {
        dir.join("node_modules").join(".bin").join("tsc")
    };
    if !candidate.is_file() {
        return skipped_check(
            BuildCheckKind::Compile,
            name,
            display,
            "TypeScript-компилятор не установлен (нет node_modules/.bin/tsc) — TS/TSX-файлы не проверялись.",
        );
    }
    let args = vec!["--noEmit".to_string()];
    let outcome = run_command(
        &candidate,
        &args,
        dir,
        options.timeout,
        options.max_output_chars,
    );
    check_from_outcome(BuildCheckKind::Compile, name, display, outcome, options)
}

fn cmake_checks(dir: &Path, options: &BuildCheckOptions) -> Vec<BuildCheck> {
    let mut checks = Vec::new();
    let Some(cmake) = find_tool(&["cmake", "cmake.exe"]) else {
        checks.push(skipped_check(
            BuildCheckKind::Build,
            "Сборка CMake".to_string(),
            "cmake --build".to_string(),
            "cmake не найден в PATH — C/C++ сборка не проверялась.",
        ));
        return checks;
    };

    let existing_build = dir.join("build");
    if existing_build.join("CMakeCache.txt").is_file() {
        let args = vec![
            OsString::from("--build"),
            OsString::from(existing_build.as_os_str()),
            OsString::from("--parallel"),
            OsString::from("2"),
        ];
        let outcome = run_command_raw(
            &cmake,
            &args,
            dir,
            options.timeout,
            options.max_output_chars,
        );
        checks.push(check_from_outcome(
            BuildCheckKind::Build,
            "Сборка CMake (cmake --build build)".to_string(),
            "cmake --build build --parallel 2".to_string(),
            outcome,
            options,
        ));
        return checks;
    }

    let temp_dir = TempDir::new("handover-build-check");
    let configure_args = vec![
        OsString::from("-S"),
        OsString::from("."),
        OsString::from("-B"),
        OsString::from(temp_dir.path().as_os_str()),
        OsString::from("-DCMAKE_BUILD_TYPE=Release"),
    ];
    let configure = run_command_raw(
        &cmake,
        &configure_args,
        dir,
        options.timeout,
        options.max_output_chars,
    );
    let configure_check = check_from_outcome(
        BuildCheckKind::Configure,
        "Конфигурация CMake".to_string(),
        "cmake -S . -B <temp> -DCMAKE_BUILD_TYPE=Release".to_string(),
        configure,
        options,
    );
    let configure_ok = configure_check.status == BuildCheckStatus::Passed;
    checks.push(configure_check);

    if configure_ok {
        let build_args = vec![
            OsString::from("--build"),
            OsString::from(temp_dir.path().as_os_str()),
            OsString::from("--parallel"),
            OsString::from("2"),
        ];
        let build = run_command_raw(
            &cmake,
            &build_args,
            dir,
            options.timeout,
            options.max_output_chars,
        );
        checks.push(check_from_outcome(
            BuildCheckKind::Build,
            "Сборка CMake (cmake --build)".to_string(),
            "cmake --build <temp> --parallel 2".to_string(),
            build,
            options,
        ));
    } else {
        checks.push(skipped_check(
            BuildCheckKind::Build,
            "Сборка CMake (cmake --build)".to_string(),
            "cmake --build <temp> --parallel 2".to_string(),
            "Сборка не запускалась из-за ошибки конфигурации CMake.",
        ));
    }
    checks
}

fn go_check(dir: &Path, options: &BuildCheckOptions) -> BuildCheck {
    let name = "Сборка Go (go build ./...)".to_string();
    let display = "go build ./...".to_string();
    let Some(go) = find_tool(&["go", "go.exe"]) else {
        return skipped_check(
            BuildCheckKind::Build,
            name,
            display,
            "go не найден в PATH — сборка Go не проверялась.",
        );
    };
    let args = vec!["build".to_string(), "./...".to_string()];
    let outcome = run_command(&go, &args, dir, options.timeout, options.max_output_chars);
    check_from_outcome(BuildCheckKind::Build, name, display, outcome, options)
}

fn python_check(dir: &Path, files: &[PathBuf], options: &BuildCheckOptions) -> BuildCheck {
    let name = "Синтаксис Python".to_string();
    let display = format!("python3 -B -c \"compile(...)\" <{} файлов>", files.len());
    let Some(python) = find_tool(&["python3", "python", "python.exe"]) else {
        return skipped_check(
            BuildCheckKind::Syntax,
            name,
            display,
            "python не найден в PATH — Python-файлы не проверялись.",
        );
    };
    let script = "import pathlib, sys\n\
errors = 0\n\
for name in sys.argv[1:]:\n\
    try:\n\
        compile(pathlib.Path(name).read_text(encoding='utf-8'), name, 'exec')\n\
    except Exception as exc:\n\
        errors += 1\n\
        print(f'{name}: {exc}')\n\
if errors:\n\
    sys.exit(1)\n\
print(f'Проверено Python-файлов: {len(sys.argv) - 1}')\n";
    let mut args = vec![
        OsString::from("-B"),
        OsString::from("-c"),
        OsString::from(script),
    ];
    for file in files {
        args.push(OsString::from(relative_display(dir, file)));
    }
    let outcome = run_command_raw(
        &python,
        &args,
        dir,
        options.timeout,
        options.max_output_chars,
    );
    check_from_outcome(BuildCheckKind::Syntax, name, display, outcome, options)
}

fn shell_check(dir: &Path, files: &[PathBuf], options: &BuildCheckOptions) -> BuildCheck {
    let name = "Синтаксис shell-скриптов".to_string();
    let display = format!("bash -n <{} файлов>", files.len());
    let Some(bash) = find_tool(&["bash", "bash.exe"]) else {
        return skipped_check(
            BuildCheckKind::Syntax,
            name,
            display,
            "bash не найден в PATH — shell-скрипты не проверялись.",
        );
    };
    let started = Instant::now();
    let mut errors = Vec::new();
    let mut checked = 0usize;
    for file in files {
        let relative = relative_display(dir, file);
        let args = vec![OsString::from("-n"), OsString::from(relative.as_str())];
        let outcome = run_command_raw(
            &bash,
            &args,
            dir,
            options.timeout.min(Duration::from_secs(30)),
            options.max_output_chars,
        );
        if let Some(error) = outcome.spawn_error {
            return skipped_check(
                BuildCheckKind::Syntax,
                name,
                display,
                &format!("bash не запустился: {error}"),
            );
        }
        if outcome.timed_out || outcome.exit_code != Some(0) {
            let detail = if outcome.timed_out {
                "превышен тайм-аут".to_string()
            } else {
                truncate_chars(outcome.output.trim(), 400)
            };
            errors.push(format!("{relative}: {detail}"));
            if errors.len() >= 10 {
                break;
            }
        } else {
            checked += 1;
        }
    }
    let failed = !errors.is_empty();
    BuildCheck {
        kind: BuildCheckKind::Syntax,
        name,
        status: if failed {
            BuildCheckStatus::Failed
        } else {
            BuildCheckStatus::Passed
        },
        command: display,
        exit_code: if failed { Some(1) } else { Some(0) },
        duration_ms: started.elapsed().as_millis() as u64,
        output: truncate_output(&errors.join("\n"), options.max_output_chars),
        note: Some(format!(
            "Проверено shell-файлов: {checked}; ошибок: {}.",
            errors.len()
        )),
    }
}

// ---------------------------------------------------------------------------
// Запуск команд
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct CommandOutcome {
    exit_code: Option<i32>,
    timed_out: bool,
    output: String,
    duration_ms: u64,
    spawn_error: Option<String>,
}

fn skipped_check(kind: BuildCheckKind, name: String, command: String, note: &str) -> BuildCheck {
    BuildCheck {
        kind,
        name,
        status: BuildCheckStatus::Skipped,
        command,
        exit_code: None,
        duration_ms: 0,
        output: String::new(),
        note: Some(note.to_string()),
    }
}

fn check_from_outcome(
    kind: BuildCheckKind,
    name: String,
    command: String,
    outcome: CommandOutcome,
    options: &BuildCheckOptions,
) -> BuildCheck {
    if let Some(error) = outcome.spawn_error {
        return skipped_check(
            kind,
            name,
            command,
            &format!("Команда не запустилась: {error}"),
        );
    }
    let status = if outcome.timed_out {
        BuildCheckStatus::Failed
    } else if outcome.exit_code == Some(0) {
        BuildCheckStatus::Passed
    } else {
        BuildCheckStatus::Failed
    };
    let note = if outcome.timed_out {
        Some(format!(
            "Превышен тайм-аут {} с — процесс остановлен.",
            options.timeout.as_secs()
        ))
    } else {
        None
    };
    BuildCheck {
        kind,
        name,
        status,
        command,
        exit_code: outcome.exit_code,
        duration_ms: outcome.duration_ms,
        output: if status == BuildCheckStatus::Passed {
            String::new()
        } else {
            outcome.output
        },
        note,
    }
}

fn run_command(
    program: &Path,
    args: &[String],
    cwd: &Path,
    timeout: Duration,
    max_output_chars: usize,
) -> CommandOutcome {
    let raw_args: Vec<OsString> = args.iter().map(OsString::from).collect();
    run_command_raw(program, &raw_args, cwd, timeout, max_output_chars)
}

fn run_command_raw(
    program: &Path,
    args: &[OsString],
    cwd: &Path,
    timeout: Duration,
    max_output_chars: usize,
) -> CommandOutcome {
    let started = Instant::now();
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("NO_COLOR", "1")
        .env("CLICOLOR", "0")
        .env("CARGO_TERM_COLOR", "never")
        .env("GIT_TERMINAL_PROMPT", "0");
    for key in [
        "DEEPSEEK_API_KEY",
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "GEMINI_API_KEY",
        "GOOGLE_API_KEY",
        "OPENROUTER_API_KEY",
        "GROQ_API_KEY",
        "MISTRAL_API_KEY",
        "XAI_API_KEY",
    ] {
        command.env_remove(key);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return CommandOutcome {
                exit_code: None,
                timed_out: false,
                output: String::new(),
                duration_ms: started.elapsed().as_millis() as u64,
                spawn_error: Some(error.to_string()),
            };
        }
    };

    let stdout_handle = child
        .stdout
        .take()
        .map(|stdout| thread::spawn(move || read_capped(stdout, max_output_chars * 4)));
    let stderr_handle = child
        .stderr
        .take()
        .map(|stderr| thread::spawn(move || read_capped(stderr, max_output_chars * 4)));

    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break None;
                }
                thread::sleep(Duration::from_millis(40));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };

    let stdout = join_reader(stdout_handle);
    let stderr = join_reader(stderr_handle);
    let mut raw = String::new();
    if !stdout.is_empty() {
        raw.push_str(&String::from_utf8_lossy(&stdout));
    }
    if !stderr.is_empty() {
        if !raw.is_empty() && !raw.ends_with('\n') {
            raw.push('\n');
        }
        raw.push_str(&String::from_utf8_lossy(&stderr));
    }
    let output = truncate_output(&clean_output(&raw), max_output_chars);
    CommandOutcome {
        exit_code: status.and_then(|status| status.code()),
        timed_out,
        output,
        duration_ms: started.elapsed().as_millis() as u64,
        spawn_error: None,
    }
}

fn read_capped<R: Read>(mut reader: R, limit: usize) -> Vec<u8> {
    let mut stored = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                if stored.len() < limit {
                    let remaining = limit - stored.len();
                    stored.extend_from_slice(&buffer[..read.min(remaining)]);
                }
            }
        }
    }
    stored
}

fn join_reader(handle: Option<thread::JoinHandle<Vec<u8>>>) -> Vec<u8> {
    handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default()
}

fn clean_output(raw: &str) -> String {
    let without_ansi = strip_ansi(raw);
    let normalized = without_ansi.replace("\r\n", "\n").replace('\r', "\n");
    normalized.trim().to_string()
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if ch != '\x1b' {
            out.push(ch);
        }
    }
    out
}

fn truncate_output(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(40);
    let mut out: String = text.chars().take(keep).collect();
    out.push_str("\n… вывод обрезан (лимит символов)");
    out
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let mut out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

// ---------------------------------------------------------------------------
// Поиск инструментов и файлов
// ---------------------------------------------------------------------------

fn find_tool(names: &[&str]) -> Option<PathBuf> {
    for name in names {
        if let Some(found) = find_tool_in_path(name) {
            return Some(found);
        }
    }
    None
}

fn find_tool_in_path(name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    let extensions = if cfg!(windows) {
        env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".to_string())
            .split(';')
            .map(|extension| extension.to_ascii_lowercase())
            .collect::<Vec<_>>()
    } else {
        vec![String::new()]
    };
    for dir in env::split_paths(&path_var) {
        for extension in &extensions {
            let file_name =
                if extension.is_empty() || name.to_ascii_lowercase().ends_with(extension) {
                    name.to_string()
                } else {
                    format!("{name}{extension}")
                };
            let candidate = dir.join(file_name);
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    if name == "cargo" {
        for base in [
            env::var_os("CARGO_HOME").map(PathBuf::from),
            env::var_os("HOME").map(|home| PathBuf::from(home).join(".cargo")),
            env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(".cargo")),
        ]
        .into_iter()
        .flatten()
        {
            let candidate =
                base.join("bin")
                    .join(if cfg!(windows) { "cargo.exe" } else { "cargo" });
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn collect_files(
    root: &Path,
    extensions: &[&str],
    max_files: usize,
    max_depth: usize,
    skip_locks: bool,
) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files_recursive(
        root, 0, extensions, max_files, max_depth, skip_locks, &mut files,
    );
    files.sort();
    files
}

fn collect_files_recursive(
    dir: &Path,
    depth: usize,
    extensions: &[&str],
    max_files: usize,
    max_depth: usize,
    skip_locks: bool,
    out: &mut Vec<PathBuf>,
) {
    if depth > max_depth || out.len() >= max_files {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    paths.sort();
    for path in paths {
        if out.len() >= max_files {
            return;
        }
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if metadata.is_dir() {
            if name.starts_with('.') || SKIP_DIRS.contains(&name) {
                continue;
            }
            collect_files_recursive(
                &path,
                depth + 1,
                extensions,
                max_files,
                max_depth,
                skip_locks,
                out,
            );
            continue;
        }
        if !metadata.is_file() {
            continue;
        }
        if skip_locks
            && matches!(
                name.to_ascii_lowercase().as_str(),
                "package-lock.json" | "composer.lock"
            )
        {
            continue;
        }
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !extensions.iter().any(|item| *item == extension) {
            continue;
        }
        if extension == "js" && name.ends_with(".min.js") {
            continue;
        }
        out.push(path);
    }
}

fn relative_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let number = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = env::temp_dir().join(format!("{prefix}-{}-{number}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        let _ = fs::create_dir_all(&path);
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let unique = format!(
            "handover-build-check-test-{label}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        );
        let path = env::temp_dir().join(unique);
        fs::create_dir_all(&path).expect("создать временный каталог");
        path
    }

    #[test]
    fn valid_json_project_passes_syntax_check() {
        let dir = temp_dir("json-ok");
        fs::write(
            dir.join("config.json"),
            "{\"name\": \"demo\", \"ok\": true}",
        )
        .expect("json");
        let report = run_build_check(&dir);
        assert_eq!(report.project_kind, "Общие файлы проекта");
        assert_eq!(
            report.status,
            BuildCheckStatus::Passed,
            "{}",
            report.summary
        );
        let check = report
            .checks
            .iter()
            .find(|check| check.name == "Синтаксис JSON")
            .expect("JSON-проверка");
        assert_eq!(check.status, BuildCheckStatus::Passed);
        assert_eq!(check.kind, BuildCheckKind::Syntax);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_json_project_reports_error_with_location() {
        let dir = temp_dir("json-broken");
        fs::write(dir.join("package.json"), "{\"name\": \"demo\",}").expect("json");
        let report = run_build_check(&dir);
        assert!(report.is_failed(), "{}", report.summary);
        assert_eq!(report.status, BuildCheckStatus::Failed);
        assert!(
            report.summary.contains("Синтаксис JSON"),
            "{}",
            report.summary
        );
        let check = report
            .checks
            .iter()
            .find(|check| check.name == "Синтаксис JSON")
            .expect("JSON-проверка");
        assert_eq!(check.status, BuildCheckStatus::Failed);
        assert!(check.output.contains("package.json:"), "{}", check.output);
        assert!(check.output.contains("line 1"), "{}", check.output);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_directory_is_skipped_with_reason() {
        let dir = temp_dir("missing");
        let missing = dir.join("does-not-exist");
        let report = run_build_check(&missing);
        assert_eq!(report.status, BuildCheckStatus::Skipped);
        assert!(report.summary.contains("не найден"), "{}", report.summary);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn report_round_trips_through_json() {
        let dir = temp_dir("roundtrip");
        fs::write(dir.join("data.json"), "[1, 2, 3]").expect("json");
        let report = run_build_check(&dir);
        let json = serde_json::to_string(&report).expect("serialize");
        let parsed: BuildCheckReport = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, report);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn output_is_truncated_and_ansi_is_stripped() {
        let raw = format!("\x1b[31m{}\x1b[0m", "x".repeat(200));
        let cleaned = clean_output(&raw);
        assert!(!cleaned.contains('\x1b'));
        let truncated = truncate_output(&cleaned, 80);
        assert!(truncated.contains("вывод обрезан"));
        assert!(truncated.chars().count() <= 80);
    }
}
