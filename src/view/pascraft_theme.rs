//! View: cores da IDE.

use std::sync::Arc;

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Stroke};

use crate::model::pascraft_highlight::Kind;
use crate::model::pascraft_messages::Severity;

pub const BACKGROUND: Color32 = Color32::from_rgb(0x2D, 0x2F, 0x32);
pub const PANEL: Color32 = Color32::from_rgb(0x25, 0x27, 0x2A);
pub const FIELD: Color32 = Color32::from_rgb(0x1E, 0x20, 0x22);
pub const BORDER: Color32 = Color32::from_rgb(0x43, 0x47, 0x4C);
pub const TEXT: Color32 = Color32::from_rgb(0xDC, 0xDF, 0xE4);
pub const WEAK_TEXT: Color32 = Color32::from_rgb(0xA0, 0xA4, 0xAA);
pub const ACCENT: Color32 = Color32::from_rgb(0x4D, 0x9C, 0xB3);
pub const WARNING: Color32 = Color32::from_rgb(0xE5, 0xC0, 0x7B);

pub const ERROR: Color32 = Color32::from_rgb(0xF4, 0x70, 0x67);

// Editor: cores do tema escuro
pub const LINE_NUMBER: Color32 = Color32::from_rgb(0x85, 0x85, 0x85);
pub const CURRENT_LINE_NUMBER: Color32 = Color32::from_rgb(0x66, 0xCD, 0xFF);
pub const CURRENT_LINE: Color32 = Color32::from_rgb(0x35, 0x38, 0x3C);
/// A linha em que o programa está parado.
pub const EXECUTION: Color32 = Color32::from_rgb(0x5A, 0x4E, 0x22);
pub const SELECTION: Color32 = Color32::from_rgb(0x26, 0x4F, 0x78);
pub const CARET: Color32 = Color32::from_rgb(0xFA, 0xFE, 0xFF);

pub fn code_color(kind: Kind) -> Color32 {
    match kind {
        Kind::Keyword => Color32::from_rgb(0x66, 0xCD, 0xFF),
        Kind::Identifier | Kind::Symbol => Color32::from_rgb(0xDB, 0xDB, 0xDB),
        Kind::Number => Color32::from_rgb(0xB5, 0xCE, 0xA8),
        Kind::String => Color32::from_rgb(0xD6, 0x6A, 0x5C),
        Kind::Comment => Color32::from_rgb(0x6A, 0x99, 0x55),
        Kind::Directive => ACCENT,
    }
}

pub fn severity_color(severity: Severity) -> Color32 {
    match severity {
        Severity::Error => ERROR,
        Severity::Warning => WARNING,
        Severity::Hint => ACCENT,
        Severity::Info => WEAK_TEXT,
    }
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mono = include_bytes!("../../assets/JetBrainsMono-Regular.ttf");
    fonts.font_data.insert("JetBrains Mono".into(), Arc::new(FontData::from_static(mono)));
    let family = fonts.families.entry(FontFamily::Monospace).or_default();
    family.insert(0, "JetBrains Mono".into());
    ctx.set_fonts(fonts);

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
