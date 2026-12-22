//! Handover AI Core Engine.
//!
//! Единственный источник бизнес-логики для CLI и Desktop:
//! чек-лист, детерминированная проверка, AI-контракт, координация анализа,
//! расчёт готовности и экспорт отчётов. Крейт не зависит от GUI, CLI
//! и конкретного AI-провайдера.

pub mod ai;
pub mod analyzer;
pub mod build_check;
pub mod checker;
pub mod checklist;
pub mod demo;
pub mod explain;
pub mod limits;
pub mod markdown;
pub mod models;
pub mod report;

pub use ai::{AiError, AiProvider};
pub use analyzer::{
    analyze, merge_ai_response, prepare_ai_input, AnalysisError, AnalysisOptions, MergeOutcome,
};
pub use build_check::{
    run_build_check, run_build_check_with, BuildCheck, BuildCheckKind, BuildCheckOptions,
    BuildCheckReport, BuildCheckStatus,
};
pub use checker::{analyze_deterministic, validate_project, ValidationError};
pub use checklist::{checklist, checklist_item};
pub use demo::{demo_project, taskflow_project, ExampleKind};
pub use explain::explainer;
pub use markdown::{parse_markdown, render_inline_html, render_markdown_html};
pub use models::*;
pub use report::{
    build_report, count_results, format_percent, format_weight, render_build_check_text,
    render_html, render_json, render_markdown, render_text,
};

/// Версия Core Engine (совпадает с версией workspace).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Текущее время в UTC в формате RFC 3339 (секундная точность).
pub fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}
