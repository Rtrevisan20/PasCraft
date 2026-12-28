//! View: cores da IDE.

use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Stroke};

use crate::model::pascraft_changes::LineChange;
use crate::model::pascraft_fonts::font_info;
use crate::model::pascraft_highlight::Kind;
use crate::model::pascraft_messages::Severity;
use crate::model::pascraft_options::{Palette, Rgb};

thread_local! {
    /// As cores em uso. Só a thread da janela desenha.
    static COLORS: Cell<Palette> = const { Cell::new(Palette::DARK) };
}

fn color(rgb: Rgb) -> Color32 {
    let [r, g, b] = rgb.channels();
    Color32::from_rgb(r, g, b)
}

macro_rules! colors {
    ($($name:ident)*) => {
        $(pub fn $name() -> Color32 {
            color(COLORS.get().$name)
        })*
    };
}

colors! {
    background current_line selection caret line_number current_line_number execution
    code keyword number string comment directive routine
    panel field border text weak_text accent warning error
}

pub fn is_dark() -> bool {
    COLORS.get().is_dark()
}

pub fn code_color(kind: Kind) -> Color32 {
    match kind {
        Kind::Keyword => keyword(),
        Kind::Identifier | Kind::Symbol => code(),
        Kind::Number => number(),
        Kind::String => string(),
        Kind::Comment => comment(),
        Kind::Directive => directive(),
    }
}

pub fn severity_color(severity: Severity) -> Color32 {
    match severity {
        Severity::Error => error(),
        Severity::Warning => warning(),
        Severity::Hint => accent(),
        Severity::Info => weak_text(),
    }
}

/// A barra ao lado de uma linha que mudou.
pub fn line_change(change: LineChange) -> Option<Color32> {
    match change {
        LineChange::None => None,
        LineChange::Unsaved => Some(warning()),
        LineChange::Saved if is_dark() => Some(Color32::from_rgb(92, 166, 92)),
        LineChange::Saved => Some(Color32::from_rgb(64, 145, 64)),
    }
}

/// Devolve o que houve de errado com a fonte escolhida.
pub fn apply_font(ctx: &egui::Context, file: Option<&Path>) -> Result<(), String> {
    let mut fonts = FontDefinitions::default();
    let mono = include_bytes!("../../assets/JetBrainsMono-Regular.ttf");
    fonts.font_data.insert("JetBrains Mono".into(), Arc::new(FontData::from_static(mono)));
    // A fonte dos menus não tem setas
    let menus = fonts.families.entry(FontFamily::Proportional).or_default();
    menus.push("JetBrains Mono".into());
    let family = fonts.families.entry(FontFamily::Monospace).or_default();
    family.insert(0, "JetBrains Mono".into());
    // O egui encerra o programa ao receber uma fonte inválida
    let chosen = file.map(|file| (file, std::fs::read(file).ok().filter(|d| font_info(d).is_some())));
    let mut result = Ok(());
    match chosen {
        Some((_, Some(data))) => {
            fonts.font_data.insert("editor".into(), Arc::new(FontData::from_owned(data)));
            family.insert(0, "editor".into());
        }
        Some((file, None)) => {
            result = Err(format!("A fonte {} não pôde ser usada.", file.display()));
        }
        None => {}
    }
    ctx.set_fonts(fonts);
    result
}

pub fn apply_colors(ctx: &egui::Context, palette: Palette) {
    COLORS.set(palette);
    let dark = is_dark();
    let mut visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.panel_fill = panel();
    visuals.window_fill = panel();
    visuals.window_stroke = Stroke::new(1.0, border());
    visuals.extreme_bg_color = field();
    visuals.faint_bg_color = panel().lerp_to_gamma(text(), 0.04);
    visuals.override_text_color = Some(text());
    visuals.selection.bg_fill = panel().lerp_to_gamma(accent(), 0.4);
    visuals.selection.stroke = Stroke::new(1.0, text());
    visuals.hyperlink_color = accent();
    visuals.warn_fg_color = warning();
    visuals.error_fg_color = error();
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, border());
    for (widget, amount) in [
        (&mut widgets.inactive, 0.12),
        (&mut widgets.hovered, 0.2),
        (&mut widgets.active, 0.28),
        (&mut widgets.open, 0.12),
    ] {
        widget.bg_fill = panel().lerp_to_gamma(text(), amount);
        widget.weak_bg_fill = widget.bg_fill;
        widget.fg_stroke.color = text();
    }
    let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    // O egui avisa o Windows, que muda a barra de título
    ctx.set_theme(theme);
    ctx.set_visuals_of(theme, visuals);
}
