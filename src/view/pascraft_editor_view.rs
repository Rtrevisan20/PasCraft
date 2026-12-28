//! View: o editor de código. Desenha só as linhas visíveis.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Event, FontId, Galley, ImeEvent, Key, Modifiers, Pos2, Rect, Sense, Ui, Vec2,
    pos2, text::CCursor, text::LayoutJob, text::TextFormat, vec2,
};

use super::pascraft_completion_view::PasCraftCompletionView;
use super::pascraft_theme as theme;
use crate::controller::pascraft_assistant::Question;
use crate::controller::pascraft_workspace::Document;
use crate::model::pascraft_analysis::Completion;
use crate::model::pascraft_highlight::{State, tokens};
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_text::{Pos, TextBuffer};

const FONT_SIZE: f32 = 14.0;
const GUTTER_PADDING: f32 = 10.0;

#[derive(Default)]
pub struct PasCraftEditorView {
    /// Coluna que as setas para cima e para baixo tentam manter.
    wanted_x: Option<f32>,
    /// A tela precisa ir até o cursor, sem tirar o foco de onde está.
    scroll: bool,
    /// Canto do texto e tamanho de uma letra, no último quadro.
    pub origin: Option<(Pos2, Vec2)>,
    pub completion: Option<PasCraftCompletionView>,
    /// Pergunta feita neste quadro.
    question: Option<Question>,
}

fn layout(ui: &Ui, line: &str, state: State, document: &Document) -> Arc<Galley> {
    let font = FontId::monospace(FONT_SIZE);
    let plain = TextFormat::simple(font.clone(), theme::CARET);
    let mut job = LayoutJob::default();
    let mut at = 0;
    for (range, kind) in tokens(line, state, document.language).0 {
        job.append(&line[at..range.start], 0.0, plain.clone());
        let color = theme::code_color(kind);
        job.append(&line[range.clone()], 0.0, TextFormat::simple(font.clone(), color));
        at = range.end;
    }
    job.append(&line[at..], 0.0, plain);
    job.wrap.max_width = f32::INFINITY;
    ui.fonts_mut(|f| f.layout_job(job))
}

fn x_of(galley: &Galley, line: &str, byte: usize) -> f32 {
    galley.pos_from_cursor(CCursor::new(line[..byte].chars().count())).min.x
}

fn byte_at(galley: &Galley, line: &str, x: f32) -> usize {
    let index: usize = galley.cursor_from_pos(vec2(x.max(0.0), 1.0)).index.into();
    line.char_indices().nth(index).map_or(line.len(), |(byte, _)| byte)
}

impl PasCraftEditorView {
    pub fn scroll_to_cursor(&mut self) {
        self.scroll = true;
    }

    /// `completion`: a resposta de um pedido anterior. Devolve a pergunta que a pessoa fez agora.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        document: &mut Document,
        completion: Option<Completion>,
        reveal: &mut bool,
    ) -> Option<Question> {
        if let Some(completion) = completion {
            self.completion = PasCraftCompletionView::new(document, completion);
        }
        let font = FontId::monospace(FONT_SIZE);
        let (char_width, row) = ui.fonts_mut(|f| {
            (f.glyph_width(&font, '0'), (f.row_height(&font) * 1.15).round())
        });
        let digits = document.buffer.lines().len().to_string().len().max(3);
        let gutter = digits as f32 * char_width + GUTTER_PADDING * 2.0;
        // Estimativa barata; uma linha com muitos tabs só ganha rolagem a mais
        let widest = document.buffer.lines().iter().map(String::len).max().unwrap_or(0);

        let id = ui.make_persistent_id(("editor", document.id));
        egui::ScrollArea::both().id_salt(document.id).auto_shrink(false).show_viewport(
            ui,
            |ui, viewport| {
                let lines = document.buffer.lines().len();
                let size = vec2(
                    gutter + (widest + 4) as f32 * char_width,
                    lines as f32 * row + (viewport.height() - row).max(0.0),
                );
                let (area, _) = ui.allocate_exact_size(size.max(viewport.size()), Sense::hover());
                let clip = ui.clip_rect();
                let text = pos2(area.left() + gutter, area.top());
                self.origin = Some((text, vec2(char_width, row)));

                let response = ui.interact(area.intersect(clip), id, Sense::click_and_drag());
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
                }
                let mut moved = std::mem::take(reveal);
                if moved {
                    response.request_focus();
                }
                moved |= std::mem::take(&mut self.scroll);
                moved |= self.mouse(ui, &response, document, text, row);
                if response.has_focus() {
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            id,
                            egui::EventFilter {
                                tab: true,
                                horizontal_arrows: true,
                                vertical_arrows: true,
                                escape: self.completion.is_some(),
                            },
                        );
                    });
                    let page = ((clip.height() / row) as usize).saturating_sub(1).max(1);
                    moved |= self.keyboard(ui, document, page);
                }

                self.paint(ui, document, text, row, gutter, response.has_focus());
                self.hover(ui, &response, document, text, row);

                let cursor = document.buffer.cursor();
                let line = &document.buffer.lines()[cursor.line];
                let galley = layout(ui, line, State::Code, document);
                let caret = Rect::from_min_size(
                    text + vec2(x_of(&galley, line, cursor.byte), cursor.line as f32 * row),
                    vec2(2.0, row),
                );
                if self.completion.as_mut().is_some_and(|list| !list.update(document)) {
                    self.completion = None;
                }
                if let Some(list) = &mut self.completion
                    && list.show(ui, caret, char_width, document)
                {
                    self.completion = None;
                    response.request_focus();
                    ui.ctx().request_repaint();
                }
                if moved {
                    // A calha cobre o começo da área visível
                    let margin = vec2(gutter + char_width * 2.0, row * 2.0);
                    ui.scroll_to_rect(caret.expand2(margin), None);
                    ui.ctx().request_repaint();
                }
                if response.has_focus() {
                    ui.output_mut(|o| {
                        o.ime = Some(egui::output::IMEOutput {
                            purpose: egui::IMEPurpose::Normal,
                            rect: clip,
                            cursor_rect: caret,
                            should_interrupt_composition: false,
                        });
                    });
                }
            },
        );
        self.question.take()
    }

    /// O texto do erro, com o mouse parado sobre ele.
    fn hover(&self, ui: &Ui, response: &egui::Response, document: &Document, text: Pos2, row: f32) {
        let Some(pointer) = response.hover_pos() else { return };
        let line = ((pointer.y - text.y) / row).max(0.0) as usize;
        let Some(content) = document.buffer.lines().get(line) else { return };
        let galley = layout(ui, content, State::Code, document);
        let byte = byte_at(&galley, content, pointer.x - text.x);
        let near = pointer.x - text.x <= galley.size().x + row;
        let here = document.problems.iter().filter(|p| {
            let (from, to) = problem_range(p, content);
            p.line == line + 1 && near && (from..=to).contains(&byte)
        });
        let here: Vec<&str> = here.map(|p| p.text.as_str()).collect();
        if !here.is_empty() {
            response.clone().on_hover_text_at_pointer(here.join("\n"));
        }
    }

    fn mouse(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        document: &mut Document,
        text: Pos2,
        row: f32,
    ) -> bool {
        let Some(pointer) = response.interact_pointer_pos() else { return false };
        let (pressed, down, shift) = ui.input(|i| {
            (i.pointer.primary_pressed(), i.pointer.primary_down(), i.modifiers.shift)
        });
        let lines = document.buffer.lines();
        let line = (((pointer.y - text.y) / row).max(0.0) as usize).min(lines.len() - 1);
        let galley = layout(ui, &lines[line], State::Code, document);
        let pos = Pos::new(line, byte_at(&galley, &lines[line], pointer.x - text.x));
        if response.triple_clicked() {
            let next = Pos::new(line + 1, 0);
            let end = if line + 1 < lines.len() { next } else { document.buffer.end() };
            document.buffer.select(Pos::new(line, 0), end);
        } else if response.double_clicked() {
            document.buffer.select_word(pos);
        } else if pressed && response.is_pointer_button_down_on() {
            response.request_focus();
            document.buffer.move_to(pos, shift);
            if ui.input(|i| i.modifiers.command) {
                self.question = Some(Question::Declaration);
            }
        } else if down && response.dragged() {
            if document.buffer.cursor() == pos {
                return false;
            }
            document.buffer.move_to(pos, true);
        } else {
            return false;
        }
        self.wanted_x = None;
        true
    }

    /// Devolve verdadeiro se a tela precisa acompanhar o cursor.
    fn keyboard(&mut self, ui: &Ui, document: &mut Document, page: usize) -> bool {
        let mut moved = false;
        for event in ui.input(|i| i.events.clone()) {
            if let Some(list) = &mut self.completion {
                let (used, open) = list.key(&event, document);
                if !open {
                    self.completion = None;
                }
                if used {
                    moved = true;
                    continue;
                }
            }
            let buffer = &mut document.buffer;
            let mut keep_x = false;
            let handled = match event {
                Event::Text(text) | Event::Ime(ImeEvent::Commit(text)) => {
                    // O egui também manda Enter e Tab como teclas
                    let text: String = text.chars().filter(|c| !c.is_control()).collect();
                    buffer.type_text(&text);
                    // 1..2 e o fim do programa não pedem nomes
                    let before = &buffer.lines()[buffer.cursor().line][..buffer.cursor().byte];
                    let before = before.strip_suffix('.').unwrap_or_default();
                    let word = |c: char| c.is_alphanumeric() || c == '_';
                    let name = &before[before.trim_end_matches(word).len()..];
                    let number = name.starts_with(|c: char| c.is_ascii_digit());
                    let ends = before.ends_with([')', ']', '^', '\'']) || !name.is_empty();
                    if text == "." && ends && !number {
                        self.question = Some(Question::Complete);
                    }
                    !text.is_empty()
                }
                Event::Paste(text) => {
                    buffer.insert(&text);
                    true
                }
                Event::Copy => {
                    if buffer.selection().is_some() {
                        ui.ctx().copy_text(buffer.selected_text().replace('\n', "\r\n"));
                    }
                    false
                }
                Event::Cut => {
                    if buffer.selection().is_some() {
                        ui.ctx().copy_text(buffer.selected_text().replace('\n', "\r\n"));
                        buffer.insert("");
                    }
                    true
                }
                Event::Key { key: key @ (Key::ArrowUp | Key::ArrowDown | Key::PageUp
                    | Key::PageDown), pressed: true, modifiers, .. } => {
                    let step = if matches!(key, Key::PageUp | Key::PageDown) { page } else { 1 };
                    let up = matches!(key, Key::ArrowUp | Key::PageUp);
                    self.vertical(ui, document, step, up, modifiers.shift);
                    keep_x = true;
                    true
                }
                Event::Key { key, pressed: true, modifiers, .. } => {
                    key_pressed(buffer, key, modifiers)
                }
                _ => false,
            };
            if handled && !keep_x {
                self.wanted_x = None;
            }
            moved |= handled;
        }
        moved
    }

    fn vertical(&mut self, ui: &Ui, document: &mut Document, step: usize, up: bool, extend: bool) {
        let cursor = document.buffer.cursor();
        let lines = document.buffer.lines();
        let current = layout(ui, &lines[cursor.line], State::Code, document);
        let x = *self.wanted_x.get_or_insert(x_of(&current, &lines[cursor.line], cursor.byte));
        let last = lines.len() - 1;
        let pos = if up && cursor.line == 0 {
            Pos::default()
        } else if !up && cursor.line == last {
            document.buffer.end()
        } else {
            let line =
                if up { cursor.line.saturating_sub(step) } else { (cursor.line + step).min(last) };
            let galley = layout(ui, &lines[line], State::Code, document);
            Pos::new(line, byte_at(&galley, &lines[line], x))
        };
        document.buffer.move_to(pos, extend);
    }

    fn paint(
        &self,
        ui: &Ui,
        document: &mut Document,
        text: Pos2,
        row: f32,
        gutter: f32,
        focused: bool,
    ) {
        let clip = ui.clip_rect();
        let count = document.buffer.lines().len();
        let first = (((clip.top() - text.y) / row).max(0.0) as usize).min(count - 1);
        let last = (((clip.bottom() - text.y) / row).max(0.0) as usize).min(count - 1);
        let text_clip = Rect::from_min_max(pos2(clip.left() + gutter, clip.top()), clip.max);
        let painter = ui.painter().with_clip_rect(clip);
        let code = ui.painter().with_clip_rect(text_clip);
        let cursor = document.buffer.cursor();
        let selection = document.buffer.selection();

        for index in first..=last {
            let top = text.y + index as f32 * row;
            let band = Rect::from_min_size(pos2(clip.left(), top), vec2(clip.width(), row));
            if index == cursor.line && selection.is_none() {
                painter.rect_filled(band, 0.0, theme::CURRENT_LINE);
            }

            let Document { buffer, states, language, .. } = document;
            let mut dirty = std::mem::replace(&mut buffer.dirty_from, usize::MAX);
            let state = states.at(buffer.lines(), index, &mut dirty, *language);
            let line = &document.buffer.lines()[index];
            let galley = layout(ui, line, state, document);
            if let Some((from, to)) = selection
                && (from.line..=to.line).contains(&index)
            {
                let start = if from.line == index { x_of(&galley, line, from.byte) } else { 0.0 };
                let end = if to.line == index {
                    x_of(&galley, line, to.byte)
                } else {
                    galley.size().x + row * 0.4 // mostra que a quebra também está selecionada
                };
                let rect = Rect::from_min_max(
                    pos2(text.x + start, top),
                    pos2(text.x + end, top + row),
                );
                code.rect_filled(rect, 0.0, theme::SELECTION);
            }
            let offset = (row - galley.size().y) / 2.0;
            if index == cursor.line && focused {
                let x = text.x + x_of(&galley, line, cursor.byte);
                let caret = Rect::from_min_size(pos2(x, top), vec2(2.0, row));
                code.rect_filled(caret, 0.0, theme::CARET);
            }
            let mut severity = None;
            for problem in document.problems.iter().filter(|p| p.line == index + 1) {
                let (from, to) = problem_range(problem, line);
                let color = theme::severity_color(problem.severity);
                let start = text.x + x_of(&galley, line, from);
                let end = (text.x + x_of(&galley, line, to)).max(start + row * 0.4);
                squiggle(&code, start, end, top + row - 2.0, color);
                if severity != Some(Severity::Error) {
                    severity = Some(problem.severity);
                }
            }
            code.galley(pos2(text.x, top + offset), galley, theme::CARET);

            let current = index == cursor.line;
            painter.text(
                pos2(clip.left() + gutter - GUTTER_PADDING, top + row / 2.0),
                Align2::RIGHT_CENTER,
                index + 1,
                FontId::monospace(FONT_SIZE - 1.0),
                match severity {
                    Some(severity) => theme::severity_color(severity),
                    None if current => theme::CURRENT_LINE_NUMBER,
                    None => theme::LINE_NUMBER,
                },
            );
        }
    }
}

/// A palavra a que uma mensagem se refere, em bytes.
fn problem_range(problem: &Message, line: &str) -> (usize, usize) {
    let mut start = problem.column.saturating_sub(1).min(line.len());
    while !line.is_char_boundary(start) {
        start -= 1;
    }
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let rest = &line[start..];
    let length = rest.find(|c| !word(c)).unwrap_or(rest.len());
    let single = rest.chars().next().map_or(0, char::len_utf8);
    // O FPC às vezes aponta para o fim da palavra
    if length == 0 && start == line.trim_end().len() {
        start = line[..start].trim_end_matches(word).len();
        return (start, line.trim_end().len());
    }
    (start, start + length.max(single))
}

fn squiggle(painter: &egui::Painter, from: f32, to: f32, y: f32, color: egui::Color32) {
    let count = ((to - from) / 2.5).ceil().max(2.0) as usize;
    let points = (0..=count.min(400)).map(|i| {
        pos2(from + i as f32 * 2.5, if i % 2 == 0 { y + 1.0 } else { y - 1.0 })
    });
    painter.add(egui::Shape::line(points.collect(), egui::Stroke::new(1.0, color)));
}

fn key_pressed(buffer: &mut TextBuffer, key: Key, modifiers: Modifiers) -> bool {
    let (extend, word) = (modifiers.shift, modifiers.command);
    let cursor = buffer.cursor();
    match key {
        Key::ArrowLeft => {
            let pos = match buffer.selection() {
                Some((start, _)) if !extend && !word => start,
                _ if word => buffer.word_left(cursor),
                _ => buffer.left(cursor),
            };
            buffer.move_to(pos, extend);
        }
        Key::ArrowRight => {
            let pos = match buffer.selection() {
                Some((_, end)) if !extend && !word => end,
                _ if word => buffer.word_right(cursor),
                _ => buffer.right(cursor),
            };
            buffer.move_to(pos, extend);
        }
        Key::Home => {
            let pos = if word { Pos::default() } else { buffer.home(cursor) };
            buffer.move_to(pos, extend);
        }
        Key::End => {
            let end = Pos::new(cursor.line, buffer.lines()[cursor.line].len());
            buffer.move_to(if word { buffer.end() } else { end }, extend);
        }
        Key::Backspace => buffer.backspace(word),
        Key::Delete => buffer.delete(word),
        Key::Enter if !word => buffer.new_line(),
        Key::Tab if !word => buffer.indent(extend),
        Key::A if word => buffer.select_all(),
        Key::Z if word && extend => buffer.redo(),
        Key::Z if word => buffer.undo(),
        Key::Y if word => buffer.redo(),
        _ => return false,
    }
    true
}
