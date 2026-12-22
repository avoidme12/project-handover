use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle,
};

/// Запасной шрифт для символов, которых нет в шрифтах egui по умолчанию
/// (⇄, ✔, ✖, ⏷, ⏵ из дизайнерского прототипа). Основная типографика
/// (Ubuntu-Light в egui 0.27) остаётся без изменений.
const SYMBOL_FALLBACK_FONT: &str = "symbols-dejavu-sans";

fn install_symbol_fallback(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        SYMBOL_FALLBACK_FONT.to_owned(),
        FontData::from_static(include_bytes!("../../../assets/fonts/DejaVuSans.ttf")),
    );
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.push(SYMBOL_FALLBACK_FONT.to_owned());
    }
    if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
        family.push(SYMBOL_FALLBACK_FONT.to_owned());
    }
    ctx.set_fonts(fonts);
}

pub const BG: Color32 = Color32::from_gray(0x08);
pub const PANEL: Color32 = Color32::from_gray(0x12);
pub const SURFACE: Color32 = Color32::from_gray(0x1C);
pub const TEXT: Color32 = Color32::from_gray(0xEE);
pub const MUTED: Color32 = Color32::from_gray(0x8F);
pub const BORDER: Color32 = Color32::from_gray(0x30);
pub const RADIUS: f32 = 4.0;
pub const GAP: f32 = 12.0;

pub fn apply(ctx: &egui::Context) {
    install_symbol_fallback(ctx);
    let mut s = (*ctx.style()).clone();
    s.visuals = egui::Visuals::dark();
    s.visuals.panel_fill = BG;
    s.visuals.override_text_color = Some(TEXT);
    s.visuals.selection.bg_fill = BORDER;
    s.visuals.selection.stroke = Stroke::new(1.0_f32, TEXT);
    s.visuals.extreme_bg_color = Color32::BLACK;
    s.visuals.window_fill = PANEL;
    w_hover(&mut s);
    let w = &mut s.visuals.widgets;
    for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        v.rounding = Rounding::same(RADIUS);
        v.bg_stroke = Stroke::new(1.0_f32, BORDER);
        v.weak_bg_fill = SURFACE;
        v.bg_fill = SURFACE;
        v.fg_stroke = Stroke::new(1.0_f32, TEXT);
    }
    s.spacing.item_spacing = egui::vec2(GAP, GAP);
    s.spacing.button_padding = egui::vec2(14.0, 8.0);
    s.text_styles
        .insert(TextStyle::Heading, FontId::proportional(24.0));
    s.text_styles
        .insert(TextStyle::Body, FontId::proportional(14.0));
    s.text_styles
        .insert(TextStyle::Button, FontId::proportional(14.0));
    s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, TEXT);
    ctx.set_style(s);
}
fn w_hover(s: &mut egui::Style) {
    s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
}
