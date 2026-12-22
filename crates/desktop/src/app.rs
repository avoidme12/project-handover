use crate::{theme::*, views};
use eframe::egui::{self, RichText};
use handover_ai::{ApiKeySource, ProviderKind};
use handover_core::models::{
    AnalysisReport, MaterialStatus, ModePreference, Priority, Project, ProjectMaterial,
};
use handover_core::{analyze, validate_project, AiError, AnalysisOptions};
use handover_platform::AppSettings;
use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

#[derive(PartialEq, Clone, Copy)]
pub enum Screen {
    New,
    Report,
    Checklist,
    Settings,
    Help,
}

/// Формат экспорта отчёта, выбираемый в интерфейсе.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Markdown,
    Html,
    Json,
    Text,
}

impl ExportFormat {
    /// Все форматы в порядке отображения.
    pub const ALL: [ExportFormat; 4] = [
        ExportFormat::Html,
        ExportFormat::Markdown,
        ExportFormat::Json,
        ExportFormat::Text,
    ];

    /// Подпись для выпадающего списка.
    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Markdown => "Markdown (.md)",
            ExportFormat::Html => "HTML (.html)",
            ExportFormat::Json => "JSON (.json)",
            ExportFormat::Text => "Текст (.txt)",
        }
    }

    /// Расширение файла по умолчанию.
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Markdown => "md",
            ExportFormat::Html => "html",
            ExportFormat::Json => "json",
            ExportFormat::Text => "txt",
        }
    }

    /// Имя файла, предлагаемое в диалоге сохранения.
    pub fn file_name(self) -> &'static str {
        match self {
            ExportFormat::Markdown => "handover-report.md",
            ExportFormat::Html => "handover-report.html",
            ExportFormat::Json => "handover-report.json",
            ExportFormat::Text => "handover-report.txt",
        }
    }
}

#[derive(Clone)]
pub struct Doc {
    pub name: String,
    pub text: String,
}

/// Запущенная фоновая задача анализа. Результат приходит через канал;
/// UI-поток только неблокирующе опрашивает его в `update()`.
struct AnalysisTask {
    receiver: Receiver<Result<AnalysisReport, String>>,
    started: Instant,
    mode_label: String,
}

pub struct App {
    pub screen: Screen,
    pub project: String,
    pub folder: String,
    /// Фактическая папка, из которой загружены документы (для проверки сборки).
    pub project_dir: Option<String>,
    pub manual: String,
    pub docs: Vec<Doc>,
    pub preview: Option<usize>,
    running: Option<AnalysisTask>,
    pub error: Option<String>,
    pub notice: String,
    pub report: Option<AnalysisReport>,
    pub open: HashSet<String>,
    pub status: Option<MaterialStatus>,
    pub priority: Option<Priority>,
    pub settings: AppSettings,
    pub settings_notice: String,
    pub export_format: ExportFormat,
    /// Рендерить Markdown в полях отчёта (включено по умолчанию).
    pub report_markdown: bool,
    /// Проверять синтаксис, сборку и компиляцию в папке проекта.
    pub build_check: bool,
    pub selected_provider: ProviderKind,
    pub ai_model_input: String,
    pub key_present: bool,
    pub key_source: Option<ApiKeySource>,
    pub stored_key_present: bool,
    pub api_key_input: String,
    pub config_path: String,
    pub credentials_path: String,
    pub platform_name: &'static str,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        let (settings, settings_notice) = match handover_platform::load_settings() {
            Ok(settings) => (settings, String::new()),
            Err(error) => (
                AppSettings::default(),
                format!(
                    "Не удалось загрузить настройки ({error}) — используются значения по умолчанию."
                ),
            ),
        };
        let selected_provider = handover_ai::active_provider();
        let ai_model_input = handover_ai::configured_model(selected_provider);
        let key_source = handover_ai::api_key_source_for(selected_provider);
        let stored_key_present = handover_ai::stored_key_present_for(selected_provider);
        Self {
            screen: Screen::New,
            project: String::new(),
            folder: String::new(),
            project_dir: None,
            manual: String::new(),
            docs: Vec::new(),
            preview: None,
            running: None,
            error: None,
            notice: String::new(),
            report: None,
            open: HashSet::new(),
            status: None,
            priority: None,
            settings,
            settings_notice,
            export_format: ExportFormat::Html,
            report_markdown: true,
            build_check: true,
            selected_provider,
            ai_model_input,
            key_present: key_source.is_some(),
            key_source,
            stored_key_present,
            api_key_input: String::new(),
            config_path: handover_platform::config_file().display().to_string(),
            credentials_path: handover_platform::credentials_file().display().to_string(),
            platform_name: handover_platform::platform_name(),
        }
    }

    /// Обновить статус ключа выбранного AI-провайдера (переменная окружения
    /// или локальное хранилище). Сам ключ в поля состояния не копируется.
    pub fn refresh_key_status(&mut self) {
        self.key_source = handover_ai::api_key_source_for(self.selected_provider);
        self.key_present = self.key_source.is_some();
        self.stored_key_present = handover_ai::stored_key_present_for(self.selected_provider);
    }

    /// Выбранная модель с подстановкой значения по умолчанию.
    pub fn selected_model(&self) -> String {
        let model = self.ai_model_input.trim();
        if model.is_empty() {
            self.selected_provider.default_model().to_string()
        } else {
            model.to_string()
        }
    }

    /// Запомнить провайдера и модель в настройках (без записи на диск).
    fn remember_provider_and_model(&mut self) {
        let id = self.selected_provider.id().to_string();
        let model = self.selected_model();
        if model == self.selected_provider.default_model() {
            self.settings.ai_models.remove(&id);
        } else {
            self.settings.ai_models.insert(id, model);
        }
        self.settings.ai_provider = Some(self.selected_provider.id().to_string());
    }

    /// Записать настройки на диск, вернуть текст ошибки при неудаче.
    fn store_settings(&mut self) -> Option<String> {
        match handover_platform::save_settings(&self.settings) {
            Ok(path) => {
                self.config_path = path.display().to_string();
                None
            }
            Err(error) => Some(format!("Не удалось сохранить настройки: {error}")),
        }
    }

    /// Переключить активного AI-провайдера. У каждого провайдера свои ключ,
    /// модель и источник ключа; выбор сохраняется в `settings.json`.
    pub fn select_provider(&mut self, provider: ProviderKind) {
        if provider == self.selected_provider {
            return;
        }
        self.remember_provider_and_model();
        self.selected_provider = provider;
        self.ai_model_input = handover_ai::configured_model(provider);
        self.api_key_input.clear();
        self.refresh_key_status();
        self.settings_notice = match self.store_settings() {
            Some(error) => error,
            None => format!(
                "AI-провайдер: {}. Модель: {}.",
                provider.label(),
                self.selected_model()
            ),
        };
    }

    /// Применить введённую модель (вызывается при потере фокуса полем ввода).
    pub fn apply_model_input(&mut self) {
        self.ai_model_input = self.selected_model();
        let previous = self
            .settings
            .ai_models
            .get(self.selected_provider.id())
            .cloned()
            .unwrap_or_else(|| self.selected_provider.default_model().to_string());
        let provider_changed =
            self.settings.ai_provider.as_deref() != Some(self.selected_provider.id());
        if self.ai_model_input == previous && !provider_changed {
            return;
        }
        self.remember_provider_and_model();
        self.settings_notice = match self.store_settings() {
            Some(error) => error,
            None => format!(
                "Модель для {}: {}.",
                self.selected_provider.label(),
                self.ai_model_input
            ),
        };
    }

    /// Сбросить модель провайдера на значение по умолчанию.
    pub fn reset_model(&mut self) {
        self.ai_model_input = self.selected_provider.default_model().to_string();
        self.remember_provider_and_model();
        self.settings_notice = match self.store_settings() {
            Some(error) => error,
            None => format!(
                "Модель для {} сброшена: {}.",
                self.selected_provider.label(),
                self.ai_model_input
            ),
        };
    }

    /// Сохранить введённый в интерфейсе API-ключ выбранного провайдера
    /// локально (`credentials.json`, права 600 на Unix). После сохранения поле
    /// ввода очищается, ключ больше не отображается.
    pub fn save_api_key(&mut self) {
        let provider = self.selected_provider;
        let key = self.api_key_input.trim().to_string();
        if key.is_empty() {
            self.settings_notice = format!(
                "Введите API-ключ {} в поле выше, затем нажмите «Сохранить ключ».",
                provider.label()
            );
            return;
        }
        self.remember_provider_and_model();
        match handover_platform::save_stored_api_key_for(provider.id(), &key) {
            Ok(path) => {
                self.api_key_input.clear();
                handover_ai::load_dotenv();
                self.refresh_key_status();
                self.credentials_path = path.display().to_string();
                let settings_error = self.store_settings();
                let mut message = format!(
                    "API-ключ {} сохранён локально: {}. Ключ не отображается в интерфейсе и не попадает в отчёты.",
                    provider.label(),
                    path.display()
                );
                if self.key_source == Some(ApiKeySource::Environment) {
                    message.push_str(&format!(
                        " Сейчас используется ключ из переменной окружения {} — он имеет приоритет.",
                        provider.env_var()
                    ));
                }
                if let Some(error) = settings_error {
                    message.push(' ');
                    message.push_str(&error);
                }
                self.settings_notice = message;
            }
            Err(error) => {
                self.settings_notice = format!(
                    "Не удалось сохранить API-ключ {}: {error}",
                    provider.label()
                );
            }
        }
    }

    /// Удалить сохранённый локально ключ выбранного провайдера (переменная
    /// окружения и ключи других провайдеров при этом не затрагиваются).
    pub fn delete_api_key(&mut self) {
        let provider = self.selected_provider;
        match handover_platform::delete_stored_api_key_for(provider.id()) {
            Ok(true) => {
                self.api_key_input.clear();
                self.refresh_key_status();
                self.settings_notice = format!(
                    "Сохранённый локальный API-ключ {} удалён.",
                    provider.label()
                );
            }
            Ok(false) => {
                self.refresh_key_status();
                self.settings_notice = format!(
                    "Сохранённый локальный API-ключ {} не найден.",
                    provider.label()
                );
            }
            Err(error) => {
                self.settings_notice = format!("Не удалось удалить сохранённый API-ключ: {error}");
            }
        }
    }

    /// Демонстрационный проект из дизайнерского прототипа (TaskFlow API).
    pub fn load_demo(&mut self) {
        let demo = handover_core::taskflow_project();
        self.project = demo.name;
        self.docs = demo
            .materials
            .into_iter()
            .map(|material| Doc {
                name: material.name,
                text: material.content,
            })
            .collect();
        self.project_dir = None;
        self.error = None;
        self.notice.clear();
        self.preview = None;
    }

    /// Сохранить настройки в платформенный файл конфигурации.
    pub fn save_settings(&mut self) {
        match handover_platform::save_settings(&self.settings) {
            Ok(path) => {
                self.config_path = path.display().to_string();
                self.settings_notice = format!("Настройки сохранены: {}", path.display());
            }
            Err(error) => {
                self.settings_notice = format!("Не удалось сохранить настройки: {error}");
            }
        }
    }

    /// Человекочитаемое описание режима, который будет использован при запуске.
    pub fn describe_mode(
        &self,
        preference: ModePreference,
        provider: ProviderKind,
        model: &str,
    ) -> String {
        let label = provider.label();
        match preference {
            ModePreference::Deterministic => {
                "детерминированный режим (без обращения к AI)".to_string()
            }
            ModePreference::Auto => {
                if self.key_present {
                    format!(
                        "авто: {label} ({model}), при ошибке — детерминированный резервный режим"
                    )
                } else {
                    format!(
                        "детерминированный режим (ключ {} не задан)",
                        provider.env_var()
                    )
                }
            }
            ModePreference::Ai => {
                if self.key_present {
                    format!("{label} ({model}), при ошибке — детерминированный резервный режим")
                } else {
                    format!(
                        "{label}: ключ {} не задан — будет использован резервный режим",
                        provider.env_var()
                    )
                }
            }
        }
    }

    /// Информация о выполняющемся анализе (режим и реальное прошедшее время).
    pub fn running_info(&self) -> Option<(String, f32)> {
        self.running.as_ref().map(|task| {
            (
                task.mode_label.clone(),
                task.started.elapsed().as_secs_f32(),
            )
        })
    }

    /// Запустить анализ в фоновом потоке. UI-поток не блокируется.
    pub fn start(&mut self) {
        self.error = None;
        self.notice.clear();
        self.screen = Screen::New;
        if self.running.is_some() {
            return;
        }

        let project = Project {
            name: self.project.trim().to_string(),
            description: String::new(),
            materials: self
                .docs
                .iter()
                .map(|doc| ProjectMaterial::new(doc.name.clone(), doc.text.clone()))
                .collect(),
        };
        if let Err(error) = validate_project(&project) {
            self.error = Some(format!("Не удалось проанализировать документы. {error}"));
            return;
        }

        let preference = self.settings.default_mode;
        self.refresh_key_status();
        let provider = self.selected_provider;
        let model = self.selected_model();
        let project_dir = if self.build_check {
            self.project_dir
                .as_ref()
                .map(std::path::PathBuf::from)
                .filter(|path| path.is_dir())
        } else {
            None
        };
        let mut mode_label = self.describe_mode(preference, provider, &model);
        if project_dir.is_some() {
            mode_label.push_str(" · проверка синтаксиса и сборки");
        }
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let result = run_analysis(project, preference, provider, model, project_dir);
            let _ = sender.send(result);
        });
        self.running = Some(AnalysisTask {
            receiver,
            started: Instant::now(),
            mode_label,
        });
    }

    fn poll_analysis(&mut self, ctx: &egui::Context) {
        let Some(task) = self.running.take() else {
            return;
        };
        match task.receiver.try_recv() {
            Ok(Ok(report)) => {
                self.report = Some(report);
                self.screen = Screen::Report;
                self.status = None;
                self.priority = None;
                self.open.clear();
                self.notice.clear();
                self.preview = None;
                self.error = None;
            }
            Ok(Err(error)) => {
                self.error = Some(format!("Не удалось проанализировать документы. {error}"));
            }
            Err(TryRecvError::Empty) => {
                self.running = Some(task);
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.error = Some(
                    "Не удалось проанализировать документы. Фоновая задача анализа завершилась без результата."
                        .to_string(),
                );
            }
        }
    }
}

/// Выполнить анализ в фоновом потоке: собственный Tokio runtime,
/// тот же Core Engine и тот же выбор AI-провайдера, что и в CLI.
fn run_analysis(
    project: Project,
    preference: ModePreference,
    provider: ProviderKind,
    model: String,
    project_dir: Option<std::path::PathBuf>,
) -> Result<AnalysisReport, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("Не удалось запустить асинхронную среду: {error}"))?;

    runtime.block_on(async move {
        let mut report = match preference {
            ModePreference::Deterministic => {
                analyze(&project, AnalysisOptions::deterministic(), None).await
            }
            ModePreference::Auto => {
                match handover_ai::create_client(Some(provider), Some(&model)) {
                    Ok(client) => {
                        analyze(&project, AnalysisOptions::with_ai(), Some(client.as_ref())).await
                    }
                    Err(AiError::NotConfigured) => {
                        analyze(&project, AnalysisOptions::deterministic(), None).await
                    }
                    Err(_) => analyze(&project, AnalysisOptions::with_ai(), None).await,
                }
            }
            ModePreference::Ai => match handover_ai::create_client(Some(provider), Some(&model)) {
                Ok(client) => {
                    analyze(&project, AnalysisOptions::with_ai(), Some(client.as_ref())).await
                }
                Err(_) => analyze(&project, AnalysisOptions::with_ai(), None).await,
            },
        }
        .map_err(|error| error.to_string())?;
        if let Some(dir) = project_dir {
            let check = handover_core::run_build_check(&dir);
            report.build_check = Some(check);
        }
        Ok(report)
    })
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll_analysis(ctx);

        egui::SidePanel::left("side")
            .exact_width(220.0)
            .resizable(false)
            .frame(egui::Frame::none().fill(PANEL).inner_margin(16.0))
            .show(ctx, |ui| {
                crate::components::logo(ui);
                ui.add_space(4.0);
                ui.label(RichText::new("HANDOVER AI").monospace().strong());
                ui.label(
                    RichText::new("Project Handover Assistant")
                        .size(11.0)
                        .color(MUTED),
                );
                ui.add_space(20.0);
                for (screen, name) in [
                    (Screen::New, "+  Новый анализ"),
                    (Screen::Report, "≡  Отчёт"),
                    (Screen::Checklist, "✓  Чек-лист"),
                    (Screen::Settings, "*  Настройки"),
                    (Screen::Help, "?  Инструкция"),
                ] {
                    let item = egui::SelectableLabel::new(self.screen == screen, name);
                    if ui.add_sized([188.0, 36.0], item).clicked() {
                        self.screen = screen;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    let mode = if self.key_present {
                        format!("● ключ {} задан", self.selected_provider.id())
                    } else {
                        "○ локальный режим".to_string()
                    };
                    ui.label(RichText::new(mode).monospace().size(11.0));
                    ui.label(
                        RichText::new(self.platform_name)
                            .monospace()
                            .size(11.0)
                            .color(MUTED),
                    );
                    crate::components::ascii(ui, "┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄", 11.0, BORDER);
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(32.0))
            .show(ctx, |ui| {
                let area = ui.max_rect().expand(32.0);
                let mut y = area.top() + 12.0;
                while y < area.bottom() {
                    let mut x = area.left() + 12.0;
                    while x < area.right() {
                        ui.painter().circle_filled(egui::pos2(x, y), 0.8, BORDER);
                        x += 24.0;
                    }
                    y += 24.0;
                }
                egui::ScrollArea::vertical()
                    .id_source(self.screen as u8)
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        ui.set_max_width(1040.0);
                        match self.screen {
                            Screen::New => views::upload(self, ui),
                            Screen::Report => views::report(self, ui),
                            Screen::Checklist => views::checklist(self, ui),
                            Screen::Settings => views::settings(self, ui),
                            Screen::Help => views::help(self, ui),
                        }
                    });
            });
    }
}
