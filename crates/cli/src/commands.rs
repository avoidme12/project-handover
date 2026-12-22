//! Команды CLI Handover AI. Вся бизнес-логика вызывается из `handover-core`.

use crate::output::{
    detect_format, format_checklist_html, format_checklist_markdown, format_checklist_text,
    render_report, write_output_file, OutputFormat,
};
use anyhow::{anyhow, bail, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use handover_ai::ProviderKind;
use handover_core::{
    analyze, checklist, demo_project, format_percent, limits, AiError, AnalysisOptions,
    AnalysisReport, ExampleKind, ModePreference, Project,
};
use std::path::{Path, PathBuf};

/// Handover AI — объяснимая проверка готовности проекта к передаче.
#[derive(Parser, Debug)]
#[command(
    name = "handover",
    version,
    about = "Handover AI — объяснимая проверка готовности проекта к передаче",
    long_about = "Анализирует комплект материалов программного проекта и оценивает его готовность к передаче новой команде: статус, причина, обнаруженная проблема, последствия, рекомендация и приоритет по каждому пункту чек-листа."
)]
pub struct Cli {
    /// Подробный вывод в stderr (можно повторять: -v, -vv)
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Проанализировать проект из JSON-файла и сформировать отчёт
    Analyze(AnalyzeArgs),
    /// Показать чек-лист требований
    Checklist(ChecklistArgs),
    /// Вывести демонстрационный проект (full, incomplete, unclear)
    Example(ExampleArgs),
    /// Объяснить алгоритм статического анализа и формулу оценки
    Explain,
}

#[derive(Args, Debug)]
pub struct AnalyzeArgs {
    /// JSON-файл с описанием проекта (name, description, materials)
    #[arg(long, value_name = "FILE")]
    pub input: PathBuf,
    /// Файл для сохранения отчёта (.json, .md, .txt, .html) или "-" для stdout
    #[arg(long, value_name = "FILE")]
    pub output: Option<PathBuf>,
    /// Формат вывода: text, markdown, json, html (по умолчанию — по расширению --output, иначе text)
    #[arg(long, value_enum)]
    pub format: Option<OutputFormat>,
    /// Режим анализа: auto, deterministic, ai (по умолчанию — из настроек, иначе auto)
    #[arg(long, value_enum)]
    pub mode: Option<ModeArg>,
    /// AI-провайдер: deepseek, openai, anthropic, gemini, openrouter, groq, mistral, xai
    /// (по умолчанию — из настроек/окружения или первый с доступным ключом)
    #[arg(long, value_enum)]
    pub provider: Option<ProviderArg>,
    /// Модель AI-провайдера (переопределяет модель из настроек/по умолчанию)
    #[arg(long, value_name = "MODEL")]
    pub model: Option<String>,
}

#[derive(Args, Debug)]
pub struct ChecklistArgs {
    /// Формат вывода: text, markdown, json, html
    #[arg(long, value_enum, default_value = "text")]
    pub format: OutputFormat,
}

#[derive(Args, Debug)]
pub struct ExampleArgs {
    /// Тип примера: full, incomplete, unclear
    #[arg(long = "type", value_enum, default_value = "full")]
    pub kind: ExampleType,
    /// Файл для сохранения JSON-примера (по умолчанию — stdout)
    #[arg(long, value_name = "FILE")]
    pub output: Option<PathBuf>,
}

/// Режим анализа в CLI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ModeArg {
    /// AI-провайдер при наличии ключа, иначе детерминированный режим
    #[value(alias = "default")]
    Auto,
    /// Только детерминированная проверка, без сети
    #[value(alias = "offline", alias = "no-ai")]
    Deterministic,
    /// AI-провайдер; при недоступности — детерминированный резервный режим
    Ai,
}

/// AI-провайдер в CLI (`--provider`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ProviderArg {
    #[value(name = "deepseek", alias = "deep-seek")]
    DeepSeek,
    #[value(name = "openai", alias = "open-ai", alias = "chatgpt")]
    OpenAi,
    #[value(alias = "claude")]
    Anthropic,
    #[value(alias = "google")]
    Gemini,
    #[value(name = "openrouter", alias = "open-router")]
    OpenRouter,
    Groq,
    Mistral,
    #[value(alias = "x-ai", alias = "grok")]
    Xai,
}

impl From<ProviderArg> for ProviderKind {
    fn from(value: ProviderArg) -> Self {
        match value {
            ProviderArg::DeepSeek => ProviderKind::DeepSeek,
            ProviderArg::OpenAi => ProviderKind::OpenAi,
            ProviderArg::Anthropic => ProviderKind::Anthropic,
            ProviderArg::Gemini => ProviderKind::Gemini,
            ProviderArg::OpenRouter => ProviderKind::OpenRouter,
            ProviderArg::Groq => ProviderKind::Groq,
            ProviderArg::Mistral => ProviderKind::Mistral,
            ProviderArg::Xai => ProviderKind::Xai,
        }
    }
}

/// Тип демонстрационного проекта.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ExampleType {
    Full,
    Incomplete,
    Unclear,
}

impl From<ExampleType> for ExampleKind {
    fn from(value: ExampleType) -> Self {
        match value {
            ExampleType::Full => ExampleKind::Full,
            ExampleType::Incomplete => ExampleKind::Incomplete,
            ExampleType::Unclear => ExampleKind::Unclear,
        }
    }
}

/// Выполнить команду CLI.
pub async fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Analyze(args) => run_analyze(args).await,
        Command::Checklist(args) => run_checklist(args),
        Command::Example(args) => run_example(args),
        Command::Explain => {
            print!("{}", handover_core::explainer());
            Ok(())
        }
    }
}

async fn run_analyze(args: AnalyzeArgs) -> Result<()> {
    let project = load_project(&args.input)?;
    let format = resolve_format(args.format, args.output.as_deref())?;
    let preference = resolve_preference(args.mode)?;
    let provider = args.provider.map(ProviderKind::from);

    let report = execute_analysis(&project, preference, provider, args.model.as_deref()).await?;
    let rendered = render_report(&report, format)?;

    let to_stdout = args
        .output
        .as_deref()
        .map(|path| path == Path::new("-"))
        .unwrap_or(true);

    if to_stdout {
        print!("{rendered}");
        if !rendered.ends_with('\n') {
            println!();
        }
    } else if let Some(path) = args.output.as_deref() {
        write_output_file(path, &rendered)?;
        println!("Отчёт сохранён: {}", path.display());
        println!(
            "Режим: {} · Готовность: {} · present: {} · missing: {} · unclear: {}",
            report.mode.label(),
            format_percent(report.readiness_percent),
            report.counts.present,
            report.counts.missing,
            report.counts.unclear
        );
    }
    Ok(())
}

fn resolve_format(explicit: Option<OutputFormat>, output: Option<&Path>) -> Result<OutputFormat> {
    if let Some(format) = explicit {
        return Ok(format);
    }
    match output {
        Some(path) if path != Path::new("-") => detect_format(path).ok_or_else(|| {
            anyhow!(
                "Не удалось определить формат по расширению файла «{}». Укажите --format text|markdown|json.",
                path.display()
            )
        }),
        _ => Ok(OutputFormat::Text),
    }
}

fn resolve_preference(explicit: Option<ModeArg>) -> Result<ModePreference> {
    if let Some(mode) = explicit {
        return Ok(match mode {
            ModeArg::Auto => ModePreference::Auto,
            ModeArg::Deterministic => ModePreference::Deterministic,
            ModeArg::Ai => ModePreference::Ai,
        });
    }
    match handover_platform::load_settings() {
        Ok(settings) => Ok(settings.default_mode),
        Err(error) => {
            tracing::warn!(
                error = %error,
                "не удалось загрузить пользовательские настройки — используется режим auto"
            );
            Ok(ModePreference::Auto)
        }
    }
}

async fn execute_analysis(
    project: &Project,
    preference: ModePreference,
    provider_override: Option<ProviderKind>,
    model_override: Option<&str>,
) -> Result<AnalysisReport> {
    let deterministic = || async {
        analyze(project, AnalysisOptions::deterministic(), None)
            .await
            .context("не удалось сформировать отчёт")
    };
    let provider = handover_ai::resolve_provider(provider_override);

    match preference {
        ModePreference::Deterministic => deterministic().await,
        ModePreference::Auto => match handover_ai::create_client(provider_override, model_override)
        {
            Ok(client) => analyze(project, AnalysisOptions::with_ai(), Some(client.as_ref()))
                .await
                .context("не удалось сформировать отчёт"),
            Err(AiError::NotConfigured) => {
                tracing::info!(
                    provider = provider.id(),
                    env = provider.env_var(),
                    "API-ключ AI-провайдера не задан — используется детерминированный режим"
                );
                deterministic().await
            }
            Err(error) => {
                tracing::warn!(
                    provider = provider.id(),
                    error = %error,
                    "не удалось настроить AI-провайдера — используется детерминированный режим"
                );
                deterministic().await
            }
        },
        ModePreference::Ai => match handover_ai::create_client(provider_override, model_override) {
            Ok(client) => analyze(project, AnalysisOptions::with_ai(), Some(client.as_ref()))
                .await
                .context("не удалось сформировать отчёт"),
            Err(error) => {
                tracing::warn!(
                    provider = provider.id(),
                    error = %error,
                    "AI-провайдер недоступен — формируется отчёт в резервном детерминированном режиме"
                );
                analyze(project, AnalysisOptions::with_ai(), None)
                    .await
                    .context("не удалось сформировать отчёт")
            }
        },
    }
}

fn load_project(path: &Path) -> Result<Project> {
    let text = read_limited_text(path, limits::MAX_INPUT_FILE_BYTES)?;
    if text.trim().is_empty() {
        bail!("Файл «{}» пуст.", path.display());
    }
    let project: Project = serde_json::from_str(&text).with_context(|| {
        format!(
            "Не удалось разобрать JSON проекта «{}». Ожидаются поля name, description и materials.",
            path.display()
        )
    })?;
    Ok(project)
}

fn read_limited_text(path: &Path, max_bytes: u64) -> Result<String> {
    let metadata = std::fs::metadata(path)
        .with_context(|| format!("Не удалось открыть файл «{}»", path.display()))?;
    if !metadata.is_file() {
        bail!("Путь «{}» не является файлом.", path.display());
    }
    if metadata.len() > max_bytes {
        bail!(
            "Файл «{}» слишком большой: {} байт (лимит {} байт).",
            path.display(),
            metadata.len(),
            max_bytes
        );
    }
    let bytes = std::fs::read(path)
        .with_context(|| format!("Не удалось прочитать файл «{}»", path.display()))?;
    if bytes.len() as u64 > max_bytes {
        bail!(
            "Файл «{}» слишком большой: {} байт (лимит {} байт).",
            path.display(),
            bytes.len(),
            max_bytes
        );
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| anyhow!("Файл «{}» не является корректным UTF-8.", path.display()))?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
}

fn run_checklist(args: ChecklistArgs) -> Result<()> {
    let items = checklist();
    let output = match args.format {
        OutputFormat::Text => format_checklist_text(items),
        OutputFormat::Markdown => format_checklist_markdown(items),
        OutputFormat::Json => {
            let mut json =
                serde_json::to_string_pretty(items).context("не удалось сериализовать чек-лист")?;
            json.push('\n');
            json
        }
        OutputFormat::Html => format_checklist_html(items),
    };
    print!("{output}");
    Ok(())
}

fn run_example(args: ExampleArgs) -> Result<()> {
    let kind: ExampleKind = args.kind.into();
    let project = demo_project(kind);
    let mut json =
        serde_json::to_string_pretty(&project).context("не удалось сериализовать пример")?;
    json.push('\n');
    match args.output {
        Some(path) => {
            write_output_file(&path, &json)?;
            println!("Пример «{}» сохранён: {}", kind.as_str(), path.display());
        }
        None => print!("{json}"),
    }
    Ok(())
}
