//! View: a lista de nomes para completar, ao lado do cursor do editor.

use eframe::egui::{
    self, Align2, Color32, Event, FontId, Key, Modifiers, Rect, Sense, Ui, pos2, vec2,
};

use super::pascraft_theme as theme;
use crate::controller::pascraft_workspace::Document;
use crate::model::pascraft_analysis::{Completion, Item};
use crate::model::pascraft_parser::SymbolKind;
use crate::model::pascraft_text::Pos;

const ROWS: usize = 10;
const WIDTH: f32 = 560.0;
const FONT: f32 = 13.0;

pub struct PasCraftCompletionView {
    pub document: u64,
    start: Pos,
    items: Vec<Item>,
    /// O que já foi escrito, e os itens que combinam.
    typed: String,
    shown: Vec<usize>,
    selected: usize,
    /// Primeira linha visível da lista.
    top: usize,
}

fn kind_color(kind: SymbolKind) -> Color32 {
    match kind {
        SymbolKind::Type | SymbolKind::Unit => theme::ACCENT,
        SymbolKind::Property => theme::WARNING,
        SymbolKind::Var | SymbolKind::Const => Color32::from_rgb(0xB5, 0xCE, 0xA8),
        SymbolKind::Keyword => Color32::from_rgb(0x66, 0xCD, 0xFF),
        _ => Color32::from_rgb(0xC5, 0x9A, 0xE0),
    }
}

impl PasCraftCompletionView {
    /// None se não há o que mostrar no lugar onde o cursor está agora.
    pub fn new(document: &Document, completion: Completion) -> Option<Self> {
        let mut view = Self {
            document: document.id,
            start: completion.start,
            items: completion.items,
            typed: "\0".into(),
            shown: Vec::new(),
            selected: 0,
            top: 0,
        };
        view.update(document).then_some(view)
    }

    pub fn selected(&self) -> Option<&Item> {
        self.items.get(*self.shown.get(self.selected)?)
    }

    /// Filtra pelo que foi escrito. Falso: a lista não serve mais.
    pub fn update(&mut self, document: &Document) -> bool {
        let (buffer, cursor) = (&document.buffer, document.buffer.cursor());
        if document.id != self.document
            || cursor.line != self.start.line
            || cursor.byte < self.start.byte
            || buffer.selection().is_some()
        {
            return false;
        }
        let line = &buffer.lines()[cursor.line];
        let Some(typed) = line.get(self.start.byte..cursor.byte) else { return false };
        if !typed.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return false;
        }
        if typed != self.typed {
            self.typed = typed.to_owned();
            let typed = typed.to_lowercase();
            let mut found: Vec<(u8, usize)> = Vec::new();
            for (index, item) in self.items.iter().enumerate() {
                let name = item.name.to_lowercase();
                if name == typed {
                    found.push((0, index));
                } else if name.starts_with(&typed) {
                    found.push((1, index));
                } else if typed.len() > 1 && name.contains(&typed) {
                    found.push((2, index));
                }
            }
            found.sort_unstable(); // os itens já vêm do mais próximo para o mais distante
            self.shown = found.into_iter().map(|(_, index)| index).collect();
            (self.selected, self.top) = (0, 0);
        }
        !self.shown.is_empty()
    }

    fn accept(&self, document: &mut Document) {
        let Some(item) = self.selected() else { return };
        let cursor = document.buffer.cursor();
        // O resto da palavra depois do cursor também sai
        let end = Pos::new(cursor.line, document.buffer.word_at(cursor).end.max(cursor.byte));
        document.buffer.replace(self.start, end, &item.name);
    }

    /// Trata uma tecla. Devolve se ela era para a lista e se a lista continua aberta.
    pub fn key(&mut self, event: &Event, document: &mut Document) -> (bool, bool) {
        let Event::Key { key, pressed: true, modifiers, .. } = event else { return (false, true) };
        if *modifiers != Modifiers::NONE {
            return (false, true);
        }
        let last = self.shown.len().saturating_sub(1);
        self.selected = match key {
            Key::ArrowDown => if self.selected == last { 0 } else { self.selected + 1 },
            Key::ArrowUp => self.selected.checked_sub(1).unwrap_or(last),
            Key::PageDown => (self.selected + ROWS).min(last),
            Key::PageUp => self.selected.saturating_sub(ROWS),
            Key::Escape => return (true, false),
            Key::Enter | Key::Tab => {
                // A palavra já está inteira: a tecla faz o que sempre faz
                let done = self.selected().is_some_and(|i| i.name.eq_ignore_ascii_case(&self.typed));
                self.accept(document);
                return (!done, false);
            }
            _ => return (false, true),
        };
        self.top = self.top.min(self.selected).max((self.selected + 1).saturating_sub(ROWS));
        (true, true)
    }

    /// Desenha abaixo do cursor, ou acima se não couber. Devolve verdadeiro se um clique
    /// escolheu um nome.
    pub fn show(&mut self, ui: &Ui, caret: Rect, cell: f32, document: &mut Document) -> bool {
        let row = 21.0;
        let rows = self.shown.len().min(ROWS);
        let size = vec2(WIDTH, rows as f32 * row + 8.0);
        let screen = ui.ctx().content_rect();
        let x = caret.left() - self.typed.chars().count() as f32 * cell;
        let x = x.min(screen.right() - size.x - 4.0).max(screen.left());
        let below = caret.bottom() + 2.0;
        let y = if below + size.y > screen.bottom() { caret.top() - size.y - 2.0 } else { below };
        let mut chosen = false;
        egui::Area::new(egui::Id::unique("completion"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(x, y))
            .constrain(false)
            .show(ui.ctx(), |ui| {
                let (area, response) = ui.allocate_exact_size(size, Sense::click());
                let painter = ui.painter_at(area);
                painter.rect_filled(area, 4.0, theme::PANEL);
                let border = egui::Stroke::new(1.0, theme::BORDER);
                painter.rect_stroke(area, 4.0, border, egui::StrokeKind::Inside);
                if response.hovered() {
                    let scroll = ui.input(|i| i.smooth_scroll_delta().y);
                    if scroll != 0.0 {
                        let last = self.shown.len() - rows;
                        let step = (scroll / row).round() as isize;
                        self.top = self.top.saturating_add_signed(-step).min(last);
                        ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
                    }
                }
                let line_at = |y: f32| ((y - area.top() - 4.0) / row).max(0.0) as usize;
                if response.clicked()
                    && let Some(pointer) = response.interact_pointer_pos()
                {
                    self.selected = (self.top + line_at(pointer.y)).min(self.shown.len() - 1);
                    self.accept(document);
                    chosen = true;
                }
                for (line, index) in self.shown.iter().skip(self.top).take(rows).enumerate() {
                    let item = &self.items[*index];
                    let band = Rect::from_min_size(
                        area.min + vec2(4.0, 4.0 + line as f32 * row),
                        vec2(area.width() - 8.0, row),
                    );
                    if self.top + line == self.selected {
                        painter.rect_filled(band, 3.0, theme::SELECTION);
                    }
                    let text = |x: f32, text: &str, size: f32, color: Color32| {
                        let at = pos2(band.left() + x, band.center().y);
                        let font = FontId::monospace(size);
                        painter.text(at, Align2::LEFT_CENTER, text, font, color).right()
                    };
                    text(6.0, item.kind.word(), FONT - 2.0, kind_color(item.kind));
                    let end = text(96.0, &item.name, FONT, theme::TEXT);
                    text(end - band.left(), &item.detail, FONT, theme::WEAK_TEXT);
                }
                if self.shown.len() > rows {
                    let height = area.height() - 8.0;
                    let part = height / self.shown.len() as f32;
                    let bar = Rect::from_min_size(
                        pos2(area.right() - 5.0, area.top() + 4.0 + self.top as f32 * part),
                        vec2(3.0, (rows as f32 * part).max(12.0)),
                    );
                    painter.rect_filled(bar, 1.5, theme::BORDER);
                }
            });
        chosen
    }
}
