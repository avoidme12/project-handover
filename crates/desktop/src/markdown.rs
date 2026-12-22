//! egui-рендерер Markdown для предпросмотра материалов и отчёта в Desktop.
//!
//! Парсинг выполняет общий `handover_core::markdown` (тот же парсер
//! используется в HTML-отчёте), а этот модуль только рисует готовое дерево
//! блоков в тёмной теме Desktop.

use crate::theme::{BORDER, MUTED, RADIUS, SURFACE, TEXT};
use eframe::egui::{self, Color32, FontFamily, FontId, Margin, RichText, Stroke, Ui};
use egui::text::{LayoutJob, TextFormat};
pub use handover_core::markdown::is_markdown_name;
use handover_core::markdown::{parse_markdown, Block, Span};

const LINK_COLOR: Color32 = Color32::from_rgb(0x9D, 0xBC, 0xFF);
const CODE_BLOCK_BG: Color32 = Color32::from_gray(0x0E);
const QUOTE_BG: Color32 = Color32::from_gray(0x0F);

/// Отрисовать Markdown-документ в текущем `Ui`.
pub fn render_markdown(ui: &mut Ui, source: &str) {
    let blocks = parse_markdown(source);
    if blocks.is_empty() {
        empty_markdown_hint(ui);
        return;
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
        render_blocks(ui, &blocks);
    });
}

fn render_blocks(ui: &mut Ui, blocks: &[Block]) {
    for block in blocks {
        render_block(ui, block);
    }
}

fn render_block(ui: &mut Ui, block: &Block) {
    match block {
        Block::Heading { level, spans } => {
            let size = match level {
                1 => 24.0,
                2 => 20.0,
                3 => 17.0,
                4 => 15.5,
                5 => 14.5,
                _ => 13.5,
            };
            ui.add_space(if *level <= 2 { 4.0 } else { 1.0 });
            render_inline(ui, spans, size, Color32::WHITE, true);
            if *level <= 2 {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(rect, 0.0, BORDER);
            }
        }
        Block::Paragraph(spans) => {
            render_inline(ui, spans, 14.0, TEXT, false);
        }
        Block::List { items } => {
            for item in items {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if item.level > 0 {
                        ui.add_space(item.level as f32 * 16.0);
                    }
                    let marker_color = if item.checked == Some(true) {
                        MUTED
                    } else {
                        TEXT
                    };
                    ui.add(egui::Label::new(
                        RichText::new(&item.marker).color(marker_color),
                    ));
                    let base_color = if item.checked == Some(true) {
                        MUTED
                    } else {
                        TEXT
                    };
                    let job = spans_job(&item.spans, 14.0, base_color, false);
                    render_job(ui, job, &item.spans);
                });
            }
        }
        Block::Code { language, code } => {
            egui::Frame::none()
                .fill(CODE_BLOCK_BG)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .rounding(egui::Rounding::same(RADIUS))
                .inner_margin(Margin::symmetric(12.0, 10.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(language) = language {
                        ui.label(
                            RichText::new(language.to_uppercase())
                                .size(10.5)
                                .color(MUTED),
                        );
                    }
                    ui.add(
                        egui::Label::new(RichText::new(code).monospace().size(12.5).color(TEXT))
                            .wrap(true),
                    );
                });
        }
        Block::Quote { blocks } => {
            let response = egui::Frame::none()
                .fill(QUOTE_BG)
                .inner_margin(Margin {
                    left: 14.0,
                    right: 10.0,
                    top: 8.0,
                    bottom: 8.0,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 4.0;
                    render_blocks(ui, blocks);
                });
            let rect = response.response.rect;
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
                0.0,
                MUTED,
            );
        }
        Block::Table { headers, rows } => {
            egui::Frame::none()
                .fill(CODE_BLOCK_BG)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .rounding(egui::Rounding::same(RADIUS))
                .inner_margin(Margin::symmetric(10.0, 8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::Grid::new(ui.auto_id_with("md-table"))
                        .striped(true)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            for cell in headers {
                                let job = spans_job(cell, 13.0, Color32::WHITE, true);
                                render_job_wrapped(ui, job, cell, false);
                            }
                            ui.end_row();
                            for row in rows {
                                for cell in row {
                                    let job = spans_job(cell, 13.0, TEXT, false);
                                    render_job_wrapped(ui, job, cell, false);
                                }
                                ui.end_row();
                            }
                        });
                });
        }
        Block::Rule => {
            ui.add(egui::Separator::default().spacing(8.0));
        }
    }
}

fn spans_job(spans: &[Span], size: f32, base_color: Color32, base_bold: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    for span in spans {
        let font = if span.code {
            FontId::new((size * 0.92).max(10.0), FontFamily::Monospace)
        } else {
            FontId::new(size, FontFamily::Proportional)
        };
        let color = if span.link.is_some() {
            LINK_COLOR
        } else if span.code || span.bold || base_bold {
            Color32::WHITE
        } else {
            base_color
        };
        let format = TextFormat {
            font_id: font,
            color,
            background: if span.code {
                SURFACE
            } else {
                Color32::TRANSPARENT
            },
            italics: span.italic,
            underline: if span.link.is_some() {
                Stroke::new(1.0_f32, LINK_COLOR)
            } else {
                Stroke::NONE
            },
            strikethrough: if span.strike {
                Stroke::new(1.0_f32, MUTED)
            } else {
                Stroke::NONE
            },
            ..Default::default()
        };
        job.append(&span.text, 0.0, format);
    }
    job
}

fn render_inline(ui: &mut Ui, spans: &[Span], size: f32, color: Color32, base_bold: bool) {
    let job = spans_job(spans, size, color, base_bold);
    render_job(ui, job, spans);
}

fn render_job(ui: &mut Ui, job: LayoutJob, spans: &[Span]) {
    render_job_wrapped(ui, job, spans, true);
}

fn render_job_wrapped(ui: &mut Ui, job: LayoutJob, spans: &[Span], wrap: bool) {
    let links: Vec<String> = {
        let mut unique = Vec::new();
        for span in spans {
            if let Some(link) = &span.link {
                if !unique.contains(link) {
                    unique.push(link.clone());
                }
            }
        }
        unique
    };
    let response = ui.add(egui::Label::new(job).wrap(wrap));
    if !links.is_empty() {
        response.on_hover_text(links.join("\n"));
    }
}

/// Текст-заглушка для пустого Markdown-документа.
pub fn empty_markdown_hint(ui: &mut Ui) {
    ui.label(RichText::new("Документ не содержит текста.").color(MUTED));
}
