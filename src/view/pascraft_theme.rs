//! View: cores da IDE.

use eframe::egui::{self, Color32, Stroke};

pub const BACKGROUND: Color32 = Color32::from_rgb(0x2D, 0x2F, 0x32);
pub const PANEL: Color32 = Color32::from_rgb(0x25, 0x27, 0x2A);
pub const FIELD: Color32 = Color32::from_rgb(0x1E, 0x20, 0x22);
pub const BORDER: Color32 = Color32::from_rgb(0x43, 0x47, 0x4C);
pub const TEXT: Color32 = Color32::from_rgb(0xDC, 0xDF, 0xE4);
pub const WEAK_TEXT: Color32 = Color32::from_rgb(0xA0, 0xA4, 0xAA);
pub const ACCENT: Color32 = Color32::from_rgb(0x4D, 0x9C, 0xB3);
pub const WARNING: Color32 = Color32::from_rgb(0xE5, 0xC0, 0x7B);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = FIELD;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = Color32::from_rgb(0x2F, 0x5F, 0x6E);
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, visuals);
}
