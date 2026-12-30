//! View: o editor de código. Desenha só as linhas visíveis.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{
    self, Align2, Event, FontId, Galley, ImeEvent, Key, Modifiers, Pos2, Rect, Sense, Ui, Vec2,
    pos2, text::CCursor, text::LayoutJob, text::TextFormat, vec2,
};

use super::pascraft_completion_view::PasCraftCompletionView;
use super::pascraft_edit_menu as menu;
use super::{pascraft_minimap_view as minimap, pascraft_theme as theme};
use crate::controller::pascraft_assistant::Question;
use crate::controller::pascraft_workspace::{Command, Document};
use crate::model::pascraft_analysis::Completion;
use crate::model::pascraft_highlight::{Kind, State, tokens};
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_missing::Fix;
use crate::model::pascraft_options::EditorOptions;
use crate::model::pascraft_search::Query;
use crate::model::pascraft_shortcuts::{Shortcut, Shortcuts};
use crate::model::pascraft_text::{Pos, TextBuffer};
use crate::model::pascraft_wrap::{Rows, Segment, segment_of, segments};

const GUTTER_PADDING: f32 = 10.0;
/// Espaço dos pontos de parada, à esquerda dos números.
const GUTTER_MARKS: f32 = 10.0;

/// O que a depuração mostra no editor.
#[derive(Default)]
pub struct EditorMarks<'a> {
    /// Linhas com ponto de parada, a partir de 0, e se há código nelas.
    pub breakpoints: Vec<(usize, bool)>,
    /// A linha em que o programa está parado.
    pub execution: Option<usize>,
    /// Os valores do que já esteve sob o mouse, com o programa parado.
    pub values: Option<&'a HashMap<String, Option<Result<String, String>>>>,
    pub line_changes: bool,
    /// Para mostrar as teclas no menu do botão direito.
    pub shortcuts: Option<&'a Shortcuts>,
    /// O texto procurado, para destacar.
    pub search: Option<&'a Query>,
    /// As units que resolvem os erros.
    pub fixes: &'a [Fix],
}

/// As units que resolvem o erro que está nesta posição.
fn fix_at<'a>(document: &Document, fixes: &'a [Fix], line: usize, byte: usize) -> Option<&'a Fix> {
    let content = document.buffer.lines().get(line)?;
    let here = |fix: &&Fix| {
        let (from, to) = problem_range(&fix.message, content);
        fix.message.line == line + 1 && (from..=to).contains(&byte) && document.problems.contains(&fix.message)
    };
    fixes.iter().find(here)
}

/// O que a pessoa pediu ao editor em um quadro.
#[derive(Debug, Default)]
pub struct EditorRequests {
    pub question: Option<Question>,
    /// Escolhido no menu do botão direito: vale como a tecla.
    pub shortcut: Option<Shortcut>,
    pub command: Option<Command>,
    /// Clique na margem.
    pub breakpoint: Option<usize>,
    /// Expressão sob o mouse, ainda sem valor.
    pub evaluate: Option<String>,
    /// Ctrl e a roda do mouse: quanto o tamanho da letra muda.
    pub font_step: f32,
}

#[derive(Default)]
pub struct PasCraftEditorView {
    /// Coluna que as setas para cima e para baixo tentam manter.
    wanted_x: Option<f32>,
    /// A tela precisa ir até o cursor, sem tirar o foco de onde está.
    scroll: bool,
    /// Canto do texto e tamanho de uma letra, no último quadro.
    pub origin: Option<(Pos2, Vec2)>,
    pub completion: Option<PasCraftCompletionView>,
    /// Pedidos feitos neste quadro.
    requests: EditorRequests,
    font: FontId,
    char_width: f32,
    /// Onde cada linha aparece, com a quebra na margem.
    pub rows: Rows,
    /// Rolagem pedida pelo minimapa.
    jump: Option<f32>,
    /// Giro da roda que ainda não completou um passo.
    wheel: f32,
}

/// A cor de um trecho. Mais apagada, se um `{$IFDEF}` o deixa fora do programa.
pub fn code_color(document: &Document, line: usize, byte: usize, kind: Kind) -> egui::Color32 {
    let (color, at) = (theme::code_color(kind), Pos::new(line, byte));
    match document.inactive.iter().any(|(from, to)| *from <= at && at < *to) {
        true => color.lerp_to_gamma(theme::background(), 0.6),
        false => color,
    }
}

fn layout(
    ui: &Ui,
    font: &FontId,
    index: usize,
    line: &str,
    state: State,
    document: &Document,
) -> Arc<Galley> {
    let plain = TextFormat::simple(font.clone(), theme::caret());
    let mut job = LayoutJob::default();
    let mut at = 0;
    for (range, kind) in tokens(line, state, document.language).0 {
        job.append(&line[at..range.start], 0.0, plain.clone());
        let color = code_color(document, index, range.start, kind);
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

/// O estado das cores no começo de uma linha.
pub fn state_at(document: &mut Document, index: usize) -> State {
    let Document { buffer, states, language, .. } = document;
    let mut dirty = std::mem::replace(&mut buffer.dirty_from, usize::MAX);
    states.at(buffer.lines(), index, &mut dirty, *language)
}

/// O que está em um ponto da tela.
struct Hit {
    pos: Pos,
    /// Sobre o texto, e não depois do fim dele.
    near: bool,
}

impl PasCraftEditorView {
    fn update_rows(&mut self, document: &Document) {
        let limit = self.rows.limit();
        self.rows.update((document.id, document.buffer.revision), document.buffer.lines(), limit);
    }

    /// Quanto uma parte da linha anda para o lado, em relação à linha inteira.
    fn shift(&self, galley: &Galley, line: &str, part: &Segment) -> f32 {
        part.indent as f32 * self.char_width - x_of(galley, line, part.from)
    }

    /// Distância do começo do texto e linha da tela em que uma posição aparece.
    fn place(&self, ui: &Ui, document: &Document, pos: Pos) -> (f32, usize) {
        let line = &document.buffer.lines()[pos.line];
        let galley = layout(ui, &self.font, pos.line, line, State::Code, document);
        let parts = segments(line, self.rows.limit());
        let part = segment_of(&parts, pos.byte);
        let x = self.shift(&galley, line, &parts[part]) + x_of(&galley, line, pos.byte);
        (x, self.rows.first(pos.line) + part)
    }

    /// O contrário de `place`.
    fn hit(&self, ui: &Ui, document: &Document, x: f32, row: usize) -> Hit {
        let (index, part) = self.rows.line_at(row);
        let line = &document.buffer.lines()[index];
        let galley = layout(ui, &self.font, index, line, State::Code, document);
        let parts = segments(line, self.rows.limit());
        let last = part + 1 >= parts.len();
        let part = parts[part.min(parts.len() - 1)];
        let x = x - self.shift(&galley, line, &part);
        let mut byte = byte_at(&galley, line, x).max(part.from);
        if !last && byte >= part.to {
            // O fim desta parte já é o começo da próxima
            byte = line[..part.to].char_indices().next_back().map_or(part.from, |(at, _)| at);
        }
        Hit { pos: Pos::new(index, byte), near: x <= x_of(&galley, line, part.to) + self.font.size }
    }

    pub fn scroll_to_cursor(&mut self) {
        self.scroll = true;
    }

    /// `completion`: a resposta de um pedido anterior. Devolve o que a pessoa pediu agora.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        document: &mut Document,
        completion: Option<Completion>,
        reveal: &mut bool,
        marks: &EditorMarks,
        options: &EditorOptions,
    ) -> EditorRequests {
        if let Some(completion) = completion {
            self.completion = PasCraftCompletionView::new(document, completion);
        }
        self.font = FontId::monospace(options.font_size);
        let (char_width, row) = ui.fonts_mut(|f| {
            let height = f.row_height(&self.font) * options.line_height;
            (f.glyph_width(&self.font, '0'), height.round())
        });
        self.char_width = char_width;
        let limit = options.wrap.then_some(options.margin);
        self.rows.update(
            (document.id, document.buffer.revision),
            document.buffer.lines(),
            limit,
        );
        let digits = document.buffer.lines().len().to_string().len().max(3);
        let digits = if options.line_numbers { digits } else { 0 };
        let gutter = GUTTER_MARKS + digits as f32 * char_width + GUTTER_PADDING * 2.0;
        if ui.rect_contains_pointer(ui.max_rect()) {
            self.wheel += ui.input(|i| i.zoom_delta()).ln();
            let steps = (self.wheel / 0.1).trunc();
            self.wheel -= steps * 0.1;
            self.requests.font_step = steps;
        }
        // Estimativa barata; uma linha com muitos tabs só ganha rolagem a mais
        let widest = document.buffer.lines().iter().map(String::len).max().unwrap_or(0);
        let widest = limit.map_or(widest, |l| widest.min(l));
        let full = ui.available_rect_before_wrap();
        let mut code = full;
        if options.minimap {
            code.max.x -= options.minimap_width.min(full.width() * 0.4);
        }

        let id = ui.make_persistent_id(("editor", document.id));
        let mut scroll_area = egui::ScrollArea::both().id_salt(document.id).auto_shrink(false);
        if let Some(offset) = self.jump.take() {
            scroll_area = scroll_area.vertical_scroll_offset(offset);
        }
        let mut code_ui = ui.new_child(egui::UiBuilder::new().max_rect(code));
        code_ui.set_clip_rect(code.intersect(ui.clip_rect()));
        theme::scroll_over(&mut code_ui);
        let output = scroll_area.show_viewport(
            &mut code_ui,
            |ui, viewport| {
                let lines = self.rows.total();
                let size = vec2(
                    gutter + (widest + 4) as f32 * char_width,
                    lines as f32 * row + (viewport.height() - row).max(0.0),
                );
                let (area, _) = ui.allocate_exact_size(size.max(viewport.size()), Sense::hover());
                let clip = ui.clip_rect();
                let text = pos2(area.left() + gutter, area.top());
                self.origin = Some((text, vec2(char_width, row)));

                let response = ui.interact(area.intersect(clip), id, Sense::click_and_drag());
                let in_gutter = |pos: Pos2| pos.x < clip.left() + gutter - GUTTER_PADDING / 2.0;
                if response.hovered() && !response.hover_pos().is_some_and(in_gutter) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
                }
                // Um clique na margem não move o cursor
                let on_gutter = ui.input(|i| i.pointer.press_origin()).is_some_and(in_gutter);
                if response.clicked()
                    && let Some(pos) = response.interact_pointer_pos().filter(|p| in_gutter(*p))
                {
                    let row = ((pos.y - text.y) / row).max(0.0) as usize;
                    self.requests.breakpoint = Some(self.rows.line_at(row).0);
                }
                let mut moved = std::mem::take(reveal);
                if moved {
                    response.request_focus();
                }
                moved |= std::mem::take(&mut self.scroll);
                moved |= !on_gutter && self.mouse(ui, &response, document, text, row);
                if let Some(shortcuts) = marks.shortcuts {
                    let unused = document.unused_at(document.buffer.cursor()).map(str::to_owned);
                    // Uma que roda ao iniciar não sai com as outras: o menu dela não fala nas outras
                    let alone = unused.as_ref().is_some_and(|unit| document.acting.contains(unit));
                    let count = if alone { 0 } else { document.unused.len() };
                    let cursor = document.buffer.cursor();
                    let fix = fix_at(document, marks.fixes, cursor.line, cursor.byte);
                    response.context_menu(|ui| {
                        if let Some(fix) = fix {
                            self.requests.command = menu::missing(ui, fix);
                            if self.requests.command.is_some() {
                                ui.close();
                            }
                            ui.separator();
                        }
                        let unused = menu::unused(ui, unused.as_deref(), count);
                        self.requests.command = self.requests.command.take().or(unused);
                        let (shortcut, used) = menu::context(ui, &mut document.buffer, shortcuts);
                        self.requests.shortcut = shortcut;
                        if used {
                            response.request_focus();
                            moved = true;
                        }
                    });
                }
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
                    moved |= self.keyboard(ui, document, page, options.indent);
                }

                self.update_rows(document);
                let fixed = self.paint(ui, document, text, row, gutter, response.has_focus(), marks, options);
                if fixed.is_some() {
                    self.requests.command = fixed;
                    response.request_focus();
                }
                if !response.hover_pos().is_some_and(in_gutter) {
                    self.hover(ui, &response, document, text, row, marks);
                }

                let (x, at) = self.place(ui, document, document.buffer.cursor());
                let caret = Rect::from_min_size(text + vec2(x, at as f32 * row), vec2(2.0, row));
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
        ui.advance_cursor_after_rect(full);
        if options.minimap {
            self.update_rows(document);
            let area = Rect::from_min_max(pos2(code.right(), full.top()), full.max);
            let height = output.inner_rect.height();
            let max = output.content_size.y - height;
            let scroll = minimap::Scroll { offset: output.state.clamped_offset().y, max, height, row };
            self.jump = minimap::show(ui, area, document, &self.rows, marks, &scroll);
            if self.jump.is_some() {
                ui.memory_mut(|m| m.request_focus(id));
                ui.ctx().request_repaint();
            }
        }
        std::mem::take(&mut self.requests)
    }

    /// O texto do erro ou, na depuração, o valor do que está sob o mouse.
    fn hover(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        document: &Document,
        text: Pos2,
        row: f32,
        marks: &EditorMarks,
    ) {
        let Some(pointer) = response.hover_pos() else { return };
        let at = ((pointer.y - text.y) / row).max(0.0) as usize;
        if at >= self.rows.total() {
            return;
        }
        let Hit { pos: Pos { line, byte }, near } =
            self.hit(ui, document, pointer.x - text.x, at);
        let content = &document.buffer.lines()[line];
        if let Some(values) = marks.values
            && near
            && let Some(name) = expression_at(content, byte)
        {
            match values.get(name) {
                None => self.requests.evaluate = Some(name.to_owned()),
                Some(Some(Ok(value))) => {
                    let value: String = value.chars().take(600).collect();
                    response.clone().on_hover_text_at_pointer(format!("{name} = {value}"));
                }
                Some(_) => {} // palavras que não são variáveis
            }
            return;
        }
        let here = document.problems.iter().filter(|p| {
            let (from, to) = problem_range(p, content);
            p.line == line + 1 && near && (from..=to).contains(&byte)
        });
        let mut here: Vec<String> = here.map(|p| p.text.clone()).collect();
        if let Some(fix) = fix_at(document, marks.fixes, line, byte).filter(|_| near) {
            let items = menu::missing_items(fix).into_iter().map(|(text, ..)| text);
            here.push(format!("Botão direito: {}.", items.collect::<Vec<_>>().join(" ")));
        }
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
        let at = ((pointer.y - text.y) / row).max(0.0) as usize;
        let pos = self.hit(ui, document, pointer.x - text.x, at).pos;
        let line = pos.line;
        if response.secondary_clicked() {
            response.request_focus();
            self.completion = None;
            // Sobre a seleção, o menu vale para ela
            let inside = |(from, to): (Pos, Pos)| from <= pos && pos <= to;
            if !document.buffer.selection().is_some_and(inside) {
                document.buffer.move_to(pos, false);
            }
            return false;
        }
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
                self.requests.question = Some(Question::Declaration);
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
    fn keyboard(&mut self, ui: &Ui, document: &mut Document, page: usize, indent: usize) -> bool {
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
                        self.requests.question = Some(Question::Complete);
                    }
                    !text.is_empty()
                }
                Event::Paste(text) => {
                    buffer.insert(&text);
                    true
                }
                Event::Copy => {
                    menu::copy(ui, buffer);
                    false
                }
                Event::Cut => {
                    if buffer.selection().is_some() {
                        menu::copy(ui, buffer);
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
                    key_pressed(buffer, key, modifiers, indent)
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
        // Uma tecla anterior deste mesmo quadro pode ter mudado o texto
        self.update_rows(document);
        let (x, row) = self.place(ui, document, document.buffer.cursor());
        let x = *self.wanted_x.get_or_insert(x);
        let last = self.rows.total() - 1;
        let pos = if up && row == 0 {
            Pos::default()
        } else if !up && row == last {
            document.buffer.end()
        } else {
            let row = if up { row.saturating_sub(step) } else { (row + step).min(last) };
            self.hit(ui, document, x, row).pos
        };
        document.buffer.move_to(pos, extend);
    }

    #[expect(clippy::too_many_arguments, reason = "é tudo o que define um quadro")]
    fn paint(
        &self,
        ui: &Ui,
        document: &mut Document,
        text: Pos2,
        row: f32,
        gutter: f32,
        focused: bool,
        marks: &EditorMarks,
        options: &EditorOptions,
    ) -> Option<Command> {
        let mut chosen = None;
        let clip = ui.clip_rect();
        let count = document.buffer.lines().len();
        let visible = |y: f32| ((y - text.y) / row).max(0.0) as usize;
        let first = self.rows.line_at(visible(clip.top())).0;
        let last = self.rows.line_at(visible(clip.bottom())).0.min(count - 1);
        let text_clip = Rect::from_min_max(pos2(clip.left() + gutter, clip.top()), clip.max);
        let painter = ui.painter().with_clip_rect(clip);
        let code = ui.painter().with_clip_rect(text_clip);
        let cursor = document.buffer.cursor();
        let selection = document.buffer.selection();
        let search = marks.search.map(Query::matcher);
        if marks.line_changes {
            let Document { changes, buffer, .. } = document;
            changes.update(buffer.lines(), buffer.revision);
        }

        // As faixas ficam atrás da margem, e a margem atrás do texto
        let bands = painter.add(egui::Shape::Noop);
        if options.show_margin {
            let width = ui.fonts_mut(|f| f.glyph_width(&self.font, '0'));
            let x = text.x + options.margin as f32 * width;
            code.vline(x, clip.y_range(), egui::Stroke::new(1.0, theme::border()));
        }
        let mut shapes = Vec::new();
        for index in first..=last {
            let state = state_at(document, index);
            let line = &document.buffer.lines()[index];
            let parts = segments(line, self.rows.limit());
            let top = text.y + self.rows.first(index) as f32 * row;
            let height = row * parts.len() as f32;
            let band = Rect::from_min_size(pos2(clip.left(), top), vec2(clip.width(), height));
            if marks.execution == Some(index) {
                shapes.push(egui::Shape::rect_filled(band, 0.0, theme::execution()));
            } else if index == cursor.line && selection.is_none() && options.current_line {
                shapes.push(egui::Shape::rect_filled(band, 0.0, theme::current_line()));
            }

            let galley = layout(ui, &self.font, index, line, state, document);
            let offset = (row - galley.size().y) / 2.0;
            let found = search.as_ref().map(|s| s.matches(line)).unwrap_or_default();
            let cursor_part = segment_of(&parts, cursor.byte);
            let mut severity = None;
            for problem in document.problems.iter().filter(|p| p.line == index + 1) {
                if severity.is_none() || severity != Some(Severity::Error) && problem.severity != Severity::Info {
                    severity = Some(problem.severity);
                }
            }
            for (number, part) in parts.iter().enumerate() {
                let top = top + number as f32 * row;
                let left = text.x + self.shift(&galley, line, part);
                let x = |byte: usize| left + x_of(&galley, line, byte.clamp(part.from, part.to));
                let last_part = number + 1 == parts.len();
                for range in &found {
                    let (from, to) = (x(range.start), x(range.end));
                    if to > from {
                        let rect = Rect::from_min_max(pos2(from, top), pos2(to, top + row));
                        code.rect_filled(rect, 2.0, theme::warning().gamma_multiply(0.3));
                    }
                }
                if let Some((from, to)) = selection
                    && (from.line..=to.line).contains(&index)
                {
                    let start = if from.line == index { from.byte } else { 0 };
                    let end = if to.line == index { to.byte } else { line.len() };
                    // Mostra que a quebra de linha do arquivo também está selecionada
                    let more = if to.line > index && last_part { row * 0.4 } else { 0.0 };
                    let rect =
                        Rect::from_min_max(pos2(x(start), top), pos2(x(end) + more, top + row));
                    code.rect_filled(rect, 0.0, theme::selection());
                }
                if index == cursor.line && focused && number == cursor_part {
                    let caret = Rect::from_min_size(pos2(x(cursor.byte), top), vec2(2.0, row));
                    code.rect_filled(caret, 0.0, theme::caret());
                }
                for problem in document.problems.iter().filter(|p| p.line == index + 1) {
                    let (from, to) = problem_range(problem, line);
                    // Só na parte em que a palavra começa
                    if segment_of(&parts, from) == number {
                        let color = theme::severity_color(problem.severity);
                        let end = x(to).max(x(from) + row * 0.4);
                        squiggle(&code, x(from), end, top + row - 2.0, color);
                    }
                }
                // Cada parte é a linha inteira, recortada
                let shown = if parts.len() == 1 {
                    code.clone()
                } else {
                    let cut = Rect::from_min_max(
                        pos2(x(part.from), top),
                        pos2(x(part.to), top + row),
                    );
                    code.with_clip_rect(cut.intersect(text_clip))
                };
                shown.galley(pos2(left, top + offset), galley.clone(), theme::caret());
                if last_part && options.inline_problems {
                    let from = pos2(x(line.len()) + self.char_width * 3.0, top);
                    let place = Rect::from_min_max(from, pos2(clip.right() - 14.0, top + row));
                    let pressed = self.inline_problem(ui, &code, place, index, document, marks.fixes);
                    chosen = pressed.or(chosen);
                }
            }

            if marks.line_changes
                && let Some(color) = theme::line_change(document.changes.of(index))
            {
                let at = pos2(clip.left() + gutter - 6.0, top);
                painter.rect_filled(Rect::from_min_size(at, vec2(3.0, height)), 0.0, color);
            }
            if let Some((_, valid)) = marks.breakpoints.iter().find(|(line, _)| *line == index) {
                let center = pos2(clip.left() + GUTTER_MARKS, top + row / 2.0);
                if *valid {
                    painter.circle_filled(center, 5.0, theme::error());
                } else {
                    painter.circle_stroke(center, 4.5, egui::Stroke::new(1.5, theme::line_number()));
                }
            }
            if !options.line_numbers {
                continue;
            }
            let current = index == cursor.line;
            painter.text(
                pos2(clip.left() + gutter - GUTTER_PADDING, top + row / 2.0),
                Align2::RIGHT_CENTER,
                index + 1,
                FontId::monospace(options.font_size - 1.0),
                match severity {
                    Some(severity) => theme::severity_color(severity),
                    None if current => theme::current_line_number(),
                    None => theme::line_number(),
                },
            );
        }
        painter.set(bands, egui::Shape::Vec(shapes));
        chosen
    }

    /// O erro ou aviso da linha, desenhado depois do código, com os botões que o resolvem.
    fn inline_problem(
        &self,
        ui: &Ui,
        painter: &egui::Painter,
        place: Rect,
        index: usize,
        document: &Document,
        fixes: &[Fix],
    ) -> Option<Command> {
        let here = document.problems.iter().filter(|p| {
            p.line == index + 1 && matches!(p.severity, Severity::Error | Severity::Warning)
        });
        let fix_of = |p: &Message| fixes.iter().find(|fix| fix.message == *p);
        let others = here.clone().count().checked_sub(1)?;
        let problem = here.min_by_key(|p| (p.severity != Severity::Error, fix_of(p).is_none()))?;
        // Sem lugar para ler alguma coisa, o sublinhado e o mouse bastam
        if place.width() < self.char_width * 8.0 {
            return None;
        }
        let font = FontId::proportional(self.font.size - 1.0);
        let items = fix_of(problem).map(menu::missing_items).unwrap_or_default();
        let button = |text: &str| painter.layout_no_wrap(text.to_owned(), font.clone(), theme::accent());
        let buttons: Vec<_> = items.into_iter().map(|(text, hint, command)| (button(&text), hint, command)).collect();
        let reserved: f32 = buttons.first().map_or(0.0, |(text, ..)| text.size().x + 24.0);

        // A cor já diz se é erro ou aviso
        let text = problem.text.strip_prefix("Error: ").or_else(|| problem.text.strip_prefix("Warning: "));
        let text = text.unwrap_or(&problem.text);
        let text = if others > 0 { format!("{text}  (+{others})") } else { text.to_owned() };
        let color = theme::severity_color(problem.severity).gamma_multiply(0.85);
        let mut job = egui::text::LayoutJob::simple_singleline(text, font.clone(), color);
        // O botão vale mais do que o fim da frase
        job.wrap = egui::text::TextWrapping::truncate_at_width((place.width() - reserved).max(self.char_width * 4.0));
        let message = painter.layout_job(job);
        let mut left = place.left() + message.size().x + 12.0;
        painter.galley(pos2(place.left(), place.center().y - message.size().y / 2.0), message, color);

        let mut chosen = None;
        for (number, (text, hint, command)) in buttons.into_iter().enumerate() {
            let size = vec2(text.size().x + 12.0, place.height() - 2.0);
            let rect = Rect::from_min_size(pos2(left, place.top() + 1.0), size);
            if number > 0 && rect.right() > place.right() {
                break;
            }
            left = rect.right() + 4.0;
            let id = ui.scope_id().with(("inline fix", document.id, index, number));
            // Só com o clique, o editor embaixo receberia o arrastar e moveria o cursor
            let response = ui.interact(rect.intersect(painter.clip_rect()), id, Sense::click_and_drag());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text.text()));
            let response = response.on_hover_text(hint).on_hover_cursor(egui::CursorIcon::PointingHand);
            let fill = if response.hovered() { theme::border() } else { theme::raised() };
            painter.rect_filled(rect, 4.0, fill);
            painter.galley(rect.center() - text.size() / 2.0, text, theme::accent());
            if response.clicked() {
                chosen = Some(command);
            }
        }
        chosen
    }
}

/// O nome sob o mouse, com o que vem antes dele: em `Form1.Caption`, sobre Caption, tudo.
fn expression_at(line: &str, byte: usize) -> Option<&str> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let byte = byte.min(line.len());
    let end = byte + line[byte..].find(|c| !word(c)).unwrap_or(line.len() - byte);
    let start = line[..end].trim_end_matches(|c| word(c) || c == '.').len();
    let name = line[start..end].trim_start_matches('.');
    // Dentro de um texto ou de um comentário não há variáveis
    let before = &line[..end - name.len()];
    let inside = before.matches('\'').count() % 2 == 1 || before.contains("//");
    let valid = name.starts_with(|c: char| c.is_alphabetic() || c == '_') && !name.ends_with('.');
    (valid && !inside).then_some(name)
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

fn key_pressed(buffer: &mut TextBuffer, key: Key, modifiers: Modifiers, indent: usize) -> bool {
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
        Key::Tab if !word => buffer.indent(extend, indent),
        Key::A if word => buffer.select_all(),
        Key::Z if word && extend => buffer.redo(),
        Key::Z if word => buffer.undo(),
        Key::Y if word => buffer.redo(),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_expression_under_the_mouse() {
        let line = "  Form1.Caption := 'Texto' + Nome; // Nada";
        assert_eq!(expression_at(line, 10), Some("Form1.Caption"));
        assert_eq!(expression_at(line, 4), Some("Form1"));
        assert_eq!(expression_at(line, 30), Some("Nome"));
        assert_eq!(expression_at(line, 21), None, "dentro de um texto");
        assert_eq!(expression_at(line, 38), None, "dentro de um comentário");
        assert_eq!(expression_at(line, 16), None);
        assert_eq!(expression_at("", 0), None);
    }
}
