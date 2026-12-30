//! View: a lista de nomes para completar, ao lado do cursor do editor.

use eframe::egui::{
    self, Align2, Color32, Event, FontId, Key, Modifiers, Rect, Sense, Ui, pos2, vec2,
};

use super::pascraft_theme as theme;
use crate::controller::pascraft_workspace::Document;
use crate::model::pascraft_analysis::{Completion, Item};
use crate::model::pascraft_call::{ASSIGN, Tail, tail};
use crate::model::pascraft_highlight::{Kind, Language, State, tokens};
use crate::model::pascraft_parser::SymbolKind;
use crate::model::pascraft_templates::{Template, word_start};
use crate::model::pascraft_text::Pos;

/// O menor e o maior tamanho da lista.
const ROWS: std::ops::RangeInclusive<usize> = 4..=40;
const WIDTHS: std::ops::RangeInclusive<f32> = 280.0..=1600.0;
const FONT: f32 = 13.0;
const ROW: f32 = 21.0;

/// Os tipos que vêm com a linguagem. Os outros são achados pelo lugar em que estão.
const TYPES: &[&str] = &[
    "integer", "cardinal", "longint", "longword", "dword", "word", "byte", "shortint", "smallint", "int64", "uint64",
    "qword", "nativeint", "nativeuint", "ptrint", "ptruint", "sizeint", "boolean", "bytebool", "wordbool", "longbool",
    "char", "widechar", "ansichar", "string", "ansistring", "unicodestring", "widestring", "shortstring",
    "utf8string", "rawbytestring", "pchar", "pansichar", "pwidechar", "pointer", "single", "double", "extended",
    "real", "currency", "comp", "variant", "olevariant", "tobject", "tclass", "tdatetime", "text",
];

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
    /// Depois de uma escolha: a linha e o que ficou depois do cursor.
    pub closing: Option<(usize, String)>,
    /// Depois de uma propriedade: onde o cursor ficou, com o `:=` antes dele.
    pub assigned: Option<Pos>,
    /// A lista é de templates, e o escolhido fica em `chosen`.
    templates: bool,
    pub chosen: Option<String>,
    /// Quantas linhas apareceram no último quadro, e onde.
    pub rows: usize,
    pub area: Rect,
    /// O tamanho enquanto a borda é arrastada, e o que ficou ao soltar.
    dragged: Option<(f32, usize)>,
    pub resized: Option<(f32, usize)>,
}

/// As partes do que vem depois do nome, cada uma com a cor dela, como no editor.
fn colored(detail: &str, kind: SymbolKind) -> Vec<(&str, Color32)> {
    let list = tokens(detail, State::Code, Language::Pascal).0;
    let word = |index: usize| detail[list[index].0.clone()].to_lowercase();
    let mut result = Vec::new();
    let (mut at, mut was_type) = (0, false);
    for (index, (range, token)) in list.iter().enumerate() {
        result.push((&detail[at..range.start], theme::weak_text()));
        let before = index.checked_sub(1).map(word).unwrap_or_default();
        // `System.TObject`, e a lista de `class(TBase, IUm)`
        let follows = was_type && before == "." || before == "(" && index > 1
            && ["class", "interface", "object"].contains(&word(index - 2).as_str());
        let place = [":", "of", "^"].contains(&before.as_str()) || before == "=" && kind == SymbolKind::Type;
        let name = word(index);
        let is_type = TYPES.contains(&name.as_str())
            || *token == Kind::Identifier && (place || follows)
            || was_type && name == ".";
        let color = if is_type && name != "." {
            theme::type_name()
        } else if ["const", "var", "out", "constref"].contains(&name.as_str()) {
            theme::keyword()
        } else if ["true", "false"].contains(&name.as_str()) {
            theme::number()
        } else {
            match token {
                Kind::Identifier => theme::text(),
                Kind::Symbol => theme::weak_text(),
                other => theme::code_color(*other),
            }
        };
        result.push((&detail[range.clone()], color));
        (at, was_type) = (range.end, is_type);
    }
    result.push((&detail[at..], theme::weak_text()));
    result.retain(|(text, _)| !text.is_empty());
    result
}

fn kind_color(kind: SymbolKind) -> Color32 {
    match kind {
        SymbolKind::Type | SymbolKind::Unit => theme::accent(),
        SymbolKind::Property => theme::warning(),
        SymbolKind::Var | SymbolKind::Const => theme::number(),
        SymbolKind::Keyword => theme::keyword(),
        _ => theme::routine(),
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
            closing: None,
            assigned: None,
            templates: false,
            chosen: None,
            rows: *ROWS.start(),
            area: Rect::NOTHING,
            dragged: None,
            resized: None,
        };
        view.update(document).then_some(view)
    }

    /// A lista dos templates, já com o que foi escrito antes do cursor.
    pub fn templates(document: &Document, templates: Vec<Template>) -> Option<Self> {
        let cursor = document.buffer.cursor();
        let start = Pos::new(cursor.line, word_start(&document.buffer.lines()[cursor.line], cursor.byte));
        let item = |t: Template| Item { name: t.name, detail: t.description, kind: SymbolKind::Keyword, rank: 0, assigns: false };
        let items: Vec<Item> = templates.into_iter().map(item).collect();
        let list = |start| {
            let view = Self::new(document, Completion { start, items: items.clone(), ..Default::default() })?;
            Some(Self { templates: true, ..view })
        };
        // Uma palavra que não é o começo de nenhum não impede de ver todos
        list(start).or_else(|| list(cursor))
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

    fn tail(&self, document: &Document) -> Tail {
        let cursor = document.buffer.cursor();
        let end = Pos::new(cursor.line, document.buffer.word_at(cursor).end.max(cursor.byte));
        self.selected().map(|item| tail(item, document.buffer.lines(), self.start, end)).unwrap_or_default()
    }

    fn accept(&mut self, document: &mut Document) {
        let tail = self.tail(document);
        self.put(document, tail);
    }

    fn put(&mut self, document: &mut Document, tail: Tail) {
        let Some(item) = self.selected() else { return };
        if self.templates {
            self.chosen = Some(item.name.clone());
            return;
        }
        let cursor = document.buffer.cursor();
        // O resto da palavra depois do cursor também sai
        let end = Pos::new(cursor.line, document.buffer.word_at(cursor).end.max(cursor.byte));
        let text = format!("{}{}", item.name, tail.before);
        document.buffer.replace(self.start, end, &format!("{text}{}", tail.after));
        if tail.before == ASSIGN {
            self.assigned = Some(document.buffer.cursor());
        }
        if !tail.after.is_empty() {
            document.buffer.move_to(Pos::new(cursor.line, self.start.byte + text.len()), false);
            self.closing = Some((cursor.line, tail.after));
        }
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
            Key::PageDown => (self.selected + self.rows).min(last),
            Key::PageUp => self.selected.saturating_sub(self.rows),
            Key::Escape => return (true, false),
            Key::Enter | Key::Tab => {
                let tail = self.tail(document);
                // A palavra já está inteira: a tecla faz o que sempre faz
                let done = self.selected().is_some_and(|i| i.name.eq_ignore_ascii_case(&self.typed))
                    && tail.after.is_empty() && tail.before != ASSIGN && !self.templates;
                // Nada mais vem depois de um `Free;`: Enter já vai para a linha de baixo
                let ended = tail.before == ";" && tail.after.is_empty();
                self.put(document, tail);
                if (done || ended) && *key == Key::Enter {
                    return (false, false);
                }
                return (!done, false);
            }
            _ => return (false, true),
        };
        self.top = self.top.min(self.selected).max((self.selected + 1).saturating_sub(self.rows));
        (true, true)
    }

    /// Desenha abaixo do cursor, ou acima se não couber. Devolve verdadeiro se um clique
    /// escolheu um nome.
    pub fn show(&mut self, ui: &Ui, caret: Rect, cell: f32, document: &mut Document, size: (f32, usize)) -> bool {
        let row = ROW;
        let screen = ui.ctx().content_rect();
        let (width, most) = self.dragged.unwrap_or(size);
        let width = width.clamp(*WIDTHS.start(), *WIDTHS.end()).min(screen.width() - 8.0);
        // Embaixo do cursor, a menos que só em cima caiba tudo ou haja mais lugar
        let fits = |space: f32| ((space - 12.0) / row).max(1.0) as usize;
        let (under, over) = (fits(screen.bottom() - caret.bottom()), fits(caret.top() - screen.top()));
        let most = most.clamp(*ROWS.start(), *ROWS.end());
        let above = under < self.shown.len().min(most) && over > under;
        let most = most.min(if above { over } else { under });
        // Arrastando, a borda acompanha o mouse mesmo com poucos nomes
        let height = if self.dragged.is_some() { most } else { self.shown.len().min(most) };
        let rows = self.shown.len().min(most);
        self.rows = rows;
        self.top = self.top.min(self.shown.len() - rows);
        let size = vec2(width, height as f32 * row + 8.0);
        let x = caret.left() - self.typed.chars().count() as f32 * cell;
        let x = x.min(screen.right() - size.x - 4.0).max(screen.left());
        let y = if above { caret.top() - size.y - 2.0 } else { caret.bottom() + 2.0 };
        let mut chosen = false;
        egui::Area::new(egui::Id::unique("completion"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(x, y))
            .constrain(false)
            .show(ui.ctx(), |ui| {
                let (area, response) = ui.allocate_exact_size(size, Sense::click());
                self.area = area;
                let painter = ui.painter_at(area);
                painter.rect_filled(area, 4.0, theme::panel());
                let border = egui::Stroke::new(1.0, theme::border());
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
                        painter.rect_filled(band, 3.0, theme::selection());
                    }
                    let text = |x: f32, text: &str, size: f32, color: Color32| {
                        let at = pos2(band.left() + x, band.center().y);
                        let font = FontId::monospace(size);
                        painter.text(at, Align2::LEFT_CENTER, text, font, color).right()
                    };
                    if self.templates {
                        let end = text(6.0, "template", FONT, theme::keyword()) - band.left();
                        let end = text(end + 8.0, &item.name, FONT, theme::text()) - band.left();
                        text(end + 12.0, &item.detail, FONT, theme::comment());
                        continue;
                    }
                    text(6.0, item.kind.word(), FONT - 2.0, kind_color(item.kind));
                    let mut end = text(96.0, &item.name, FONT, theme::text()) - band.left();
                    for (part, color) in colored(&item.detail, item.kind) {
                        end = text(end, part, FONT, color) - band.left();
                    }
                }
                if self.shown.len() > rows {
                    let height = area.height() - 8.0;
                    let part = height / self.shown.len() as f32;
                    let bar = Rect::from_min_size(
                        pos2(area.right() - 5.0, area.top() + 4.0 + self.top as f32 * part),
                        vec2(3.0, (rows as f32 * part).max(12.0)),
                    );
                    painter.rect_filled(bar, 1.5, theme::border());
                }
                self.resize(ui, area, above, (width, most));
            });
        chosen
    }

    /// As bordas que se arrastam: a da direita e a que fica longe do cursor.
    fn resize(&mut self, ui: &Ui, area: Rect, above: bool, now: (f32, usize)) {
        let far = if above { area.top() } else { area.bottom() };
        let corner = pos2(area.right(), far);
        let side = Rect::from_min_max(pos2(area.right() - 4.0, area.top()), pos2(area.right() + 3.0, area.bottom()));
        let edge = Rect::from_min_max(pos2(area.left(), far - 3.0), pos2(area.right(), far + 3.0));
        let both = Rect::from_center_size(corner, vec2(22.0, 22.0));
        let slope = if above { egui::CursorIcon::ResizeNeSw } else { egui::CursorIcon::ResizeNwSe };
        let grips = [
            (side, "side", egui::CursorIcon::ResizeHorizontal, true, false),
            (edge, "edge", egui::CursorIcon::ResizeVertical, false, true),
            (both, "both", slope, true, true),
        ];
        let mut active = false;
        for (rect, name, cursor, wide, tall) in grips {
            let grip = ui.interact(rect, ui.scope_id().with(name), Sense::drag()).on_hover_and_drag_cursor(cursor);
            active |= name == "both" && grip.hovered() || grip.dragged();
            if let Some(pointer) = grip.interact_pointer_pos().filter(|_| grip.dragged()) {
                let (mut width, mut rows) = now;
                if wide {
                    width = (pointer.x - area.left()).clamp(*WIDTHS.start(), *WIDTHS.end());
                }
                if tall {
                    let height = if above { area.bottom() - pointer.y } else { pointer.y - area.top() };
                    rows = (((height - 8.0) / ROW).round().max(0.0) as usize).clamp(*ROWS.start(), *ROWS.end());
                }
                self.dragged = Some((width, rows));
                ui.ctx().request_repaint();
            }
            if grip.drag_stopped() {
                self.resized = self.dragged.take();
            }
        }
        let color = if active { theme::accent() } else { theme::weak_text() };
        let up = if above { 1.0 } else { -1.0 };
        for step in [5.0, 9.0] {
            let ends = [corner + vec2(-step - 2.0, 2.5 * up), corner + vec2(-2.5, (step + 2.0) * up)];
            ui.painter().line_segment(ends, egui::Stroke::new(1.0, color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_each_part_of_the_declaration() {
        let of = |detail: &str, kind: SymbolKind, color: Color32| -> Vec<String> {
            let parts = colored(detail, kind);
            assert_eq!(parts.iter().map(|(text, _)| *text).collect::<String>(), detail);
            parts.into_iter().filter(|(_, c)| *c == color).map(|(text, _)| text.to_owned()).collect()
        };
        let routine = "(const A: Classes.TThread; var B: array of Integer; C: Word = 10): Boolean";
        let types = ["Classes", "TThread", "Integer", "Word", "Boolean"];
        assert_eq!(of(routine, SymbolKind::Function, theme::type_name()), types);
        assert_eq!(of(routine, SymbolKind::Function, theme::number()), ["10"]);
        assert_eq!(of(routine, SymbolKind::Function, theme::text()), ["A", "B", "C"]);
        let words = of(routine, SymbolKind::Function, theme::keyword());
        assert_eq!(words, ["const", "var", "array", "of"]);
        assert_eq!(of(" = class(TBase)", SymbolKind::Type, theme::type_name()), ["TBase"]);
        assert_eq!(of(" = TCor", SymbolKind::Type, theme::type_name()), ["TCor"]);
        assert_eq!(of(" = Maximo", SymbolKind::Const, theme::type_name()), [""; 0]);
    }
}
