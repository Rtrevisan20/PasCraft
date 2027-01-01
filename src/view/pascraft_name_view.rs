//! View: a janelinha com a declaração do nome em que o mouse parou.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, FontId, Label, Rect, RichText, Shape, Stroke, Ui, vec2};

use super::pascraft_theme as theme;
use crate::model::pascraft_highlight::{Language, State, tokens};
use crate::model::pascraft_name_info::NameInfo;

const WIDTH: f32 = 560.0;

/// `word`: onde o nome está na tela.
pub fn show(ui: &Ui, word: Rect, info: &NameInfo, size: f32) {
    let id = egui::Id::unique("name-info");
    egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id, word).gap(4.0).width(WIDTH).show(|ui| {
        ui.set_max_width(WIDTH);
        ui.add(Label::new(colored(&info.declaration, size)).wrap());
        if !info.comment.is_empty() {
            dots(ui);
            ui.add(Label::new(&info.comment).wrap());
        }
        dots(ui);
        let place = match &info.file {
            None => "Faz parte do compilador".to_owned(),
            Some(file) => {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                if info.line == 0 { name.into_owned() } else { format!("{name} ({})", info.line) }
            }
        };
        ui.label(RichText::new(place).color(theme::weak_text()));
    });
}

fn colored(code: &str, size: f32) -> LayoutJob {
    let format = |color| TextFormat::simple(FontId::monospace(size), color);
    let mut job = LayoutJob::default();
    let mut at = 0;
    for (range, kind) in tokens(code, State::Code, Language::Pascal).0 {
        job.append(&code[at..range.start], 0.0, format(theme::caret()));
        job.append(&code[range.clone()], 0.0, format(theme::code_color(kind)));
        at = range.end;
    }
    job.append(&code[at..], 0.0, format(theme::caret()));
    job
}

/// Uma linha pontilhada da largura do que já está escrito.
fn dots(ui: &mut Ui) {
    let width = ui.min_rect().width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 5.0), egui::Sense::hover());
    let line = [rect.left_center(), rect.right_center()];
    ui.painter().extend(Shape::dashed_line(&line, Stroke::new(1.0, theme::weak_text()), 1.5, 3.0));
}
