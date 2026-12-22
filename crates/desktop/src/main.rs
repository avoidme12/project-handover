mod app;
mod components;
mod markdown;
mod theme;
mod views;

fn main() -> Result<(), eframe::Error> {
    // Загружаем .env (если есть) до создания приложения. Ключ в UI не передаётся.
    handover_ai::load_dotenv();

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1100.0, 680.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Handover AI",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            Box::new(app::App::new())
        }),
    )
}
