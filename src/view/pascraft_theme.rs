//! View: cores da IDE.

use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Stroke};

use crate::model::pascraft_changes::LineChange;
use crate::model::pascraft_fonts::{font_info, is_light};
use crate::model::pascraft_highlight::Kind;
use crate::model::pascraft_messages::Severity;
use crate::model::pascraft_options::{Palette, Rgb};

thread_local! {
    /// As cores em uso. Só a thread da janela desenha.
    static COLORS: Cell<Palette> = const { Cell::new(Palette::DARK) };
    static LIGHT_FONT: Cell<bool> = const { Cell::new(false) };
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
    panel field border text weak_text accent primary warning error
}

/// A família em negrito da interface.
pub const BOLD: &str = "bold";

/// O fundo da janela, atrás dos painéis.
pub fn chrome() -> Color32 {
    panel().lerp_to_gamma(Color32::BLACK, if is_dark() { 0.35 } else { 0.07 })
}

/// Um botão, ou o que está embaixo do mouse.
pub fn raised() -> Color32 {
    panel().lerp_to_gamma(text(), 0.08)
}

pub fn selected() -> Color32 {
    panel().lerp_to_gamma(accent(), 0.24)
}

/// O texto sobre a cor da ação principal, que a pessoa pode ter trocado.
pub fn on_primary() -> Color32 {
    let [r, g, b, _] = primary().to_array().map(u32::from);
    if r * 299 + g * 587 + b * 114 > 128_000 { Color32::from_rgb(24, 20, 10) } else { Color32::WHITE }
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

/// O nome de um tipo, na lista do autocompletar.
pub fn type_name() -> Color32 {
    if is_dark() { Color32::from_rgb(130, 160, 255) } else { Color32::from_rgb(45, 80, 200) }
}

pub fn severity_color(severity: Severity) -> Color32 {
    match severity {
        Severity::Error => error(),
        Severity::Warning => warning(),
        Severity::Hint => accent(),
        Severity::Info => weak_text(),
    }
}

/// Uma linha que entrou, em uma comparação.
pub fn added() -> Color32 {
    if is_dark() { Color32::from_rgb(92, 166, 92) } else { Color32::from_rgb(64, 145, 64) }
}

/// A barra ao lado de uma linha que mudou.
/// A linha que liga um begin ao end. Cada nível tem uma cor.
pub fn guide(level: usize) -> Color32 {
    let color = match level % 5 {
        0 => weak_text(),
        1 => accent(),
        2 => added(),
        3 => warning(),
        _ => Color32::from_rgb(190, 120, 215),
    };
    color.gamma_multiply(0.75)
}

pub fn line_change(change: LineChange) -> Option<Color32> {
    match change {
        LineChange::None => None,
        LineChange::Unsaved => Some(warning()),
        LineChange::Saved => Some(added()),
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
    let mut bold = menus.clone();
    menus.insert(0, "IBM Plex Sans".into());
    bold.insert(0, "IBM Plex Sans SemiBold".into());
    fonts.families.insert(FontFamily::Name(BOLD.into()), bold);
    let regular = include_bytes!("../../assets/IBMPlexSans-Regular.ttf");
    let semibold = include_bytes!("../../assets/IBMPlexSans-SemiBold.ttf");
    for (name, data) in
        [("IBM Plex Sans", regular.as_slice()), ("IBM Plex Sans SemiBold", semibold.as_slice())]
    {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    let family = fonts.families.entry(FontFamily::Monospace).or_default();
    family.insert(0, "JetBrains Mono".into());
    // O egui encerra o programa ao receber uma fonte inválida
    let chosen = file.map(|file| (file, std::fs::read(file).ok().filter(|d| font_info(d).is_some())));
    let mut result = Ok(());
    LIGHT_FONT.set(false);
    match chosen {
        Some((_, Some(data))) => {
            LIGHT_FONT.set(is_light(&data));
            fonts.font_data.insert("editor".into(), Arc::new(FontData::from_owned(data)));
            family.insert(0, "editor".into());
        }
        Some((file, None)) => {
            result = Err(format!("A fonte {} não pôde ser usada.", file.display()));
        }
        None => {}
    }
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(set_thickness);
    result
}

/// No tema escuro o egui engrossa as letras, e uma fonte Light ficava igual à normal.
fn set_thickness(style: &mut egui::Style) {
    let usual = if is_dark() { egui::Visuals::dark() } else { egui::Visuals::light() };
    let function = match LIGHT_FONT.get() {
        true => egui::epaint::FontColorTransferFunction::Off,
        false => usual.text_options.color_transfer_function,
    };
    style.visuals.text_options.color_transfer_function = function;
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
    visuals.selection.bg_fill = panel().lerp_to_gamma(accent(), 0.34);
    visuals.window_corner_radius = 8.into();
    visuals.menu_corner_radius = 6.into();
    visuals.selection.stroke = Stroke::new(1.0, text());
    visuals.hyperlink_color = accent();
    visuals.warn_fg_color = warning();
    visuals.error_fg_color = error();
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, border());
    for (widget, amount, edge) in [
        (&mut widgets.inactive, 0.06, border()),
        (&mut widgets.hovered, 0.13, border().lerp_to_gamma(text(), 0.3)),
        (&mut widgets.active, 0.2, accent()),
        (&mut widgets.open, 0.1, accent()),
    ] {
        widget.bg_stroke = Stroke::new(1.0, edge);
        widget.corner_radius = 5.into();
        widget.expansion = 0.0;
        widget.bg_fill = panel().lerp_to_gamma(text(), amount);
        widget.weak_bg_fill = widget.bg_fill;
        widget.fg_stroke.color = text();
    }
    let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    // O egui avisa o Windows, que muda a barra de título
    ctx.set_theme(theme);
    ctx.set_visuals_of(theme, visuals);
    ctx.all_styles_mut(set_thickness);
    ctx.all_styles_mut(|style| {
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
        style.spacing.interact_size.y = 24.0;
        // A barra de rolagem engrossa com o mouse por perto: sem este espaço, cobre os botões da linha
        style.spacing.scroll.floating_allocated_width = style.spacing.scroll.bar_width + 2.0;
        for (name, size) in [
            (egui::TextStyle::Body, 13.0),
            (egui::TextStyle::Button, 13.0),
            (egui::TextStyle::Small, 11.0),
        ] {
            style.text_styles.insert(name, egui::FontId::proportional(size));
        }
    });
}

/// Para o código, o formulário e as abas: a barra passa por cima e não tira espaço.
pub fn scroll_over(ui: &mut egui::Ui) {
    ui.spacing_mut().scroll.floating_allocated_width = 0.0;
}
