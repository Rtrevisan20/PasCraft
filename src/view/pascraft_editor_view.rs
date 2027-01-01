//! View: o editor de código. Desenha só as linhas visíveis.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{
    self, Align2, Event, FontId, Galley, ImeEvent, Key, Modifiers, Pos2, Rect, Sense, Ui, Vec2,
    pos2, text::CCursor, text::LayoutJob, text::TextFormat, vec2,
};

use super::pascraft_completion_view::PasCraftCompletionView;
use crate::model::pascraft_call::ASSIGN;
use super::pascraft_edit_menu as menu;
use super::pascraft_icons::{self as icons, Tool};
use super::{pascraft_minimap_view as minimap, pascraft_name_view as name_view, pascraft_theme as theme};
use crate::controller::pascraft_assistant::{FoundInfo, Question};
use crate::controller::pascraft_workspace::{Command, Document};
use crate::model::pascraft_analysis::Completion;
use crate::model::pascraft_blocks::{Blocks, JumpKind};
use crate::model::pascraft_highlight::{Kind, Language, State, tokens};
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_missing::Fix;
use crate::model::pascraft_options::EditorOptions;
use crate::model::pascraft_search::Query;
use crate::model::pascraft_shortcuts::{Shortcut, Shortcuts};
use crate::model::pascraft_sync::SyncEdit;
use crate::model::pascraft_templates::{Expansion, Template, all, expand, insert, word_start};
use crate::model::pascraft_text::{Pos, TextBuffer};
use crate::model::pascraft_wrap::{Rows, Segment, segment_of, segments};

const GUTTER_PADDING: f32 = 10.0;
/// Espaço dos pontos de parada, à esquerda dos números.
const GUTTER_MARKS: f32 = 10.0;
/// Espaço da caixa que recolhe, entre os números e o texto.
const GUTTER_FOLDS: f32 = 13.0;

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
    /// Os templates da pessoa.
    pub templates: &'a [Template],
    /// As units que resolvem os erros.
    pub fixes: &'a [Fix],
    /// O que se sabe do último nome em que o mouse parou.
    pub info: Option<&'a FoundInfo>,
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
    /// A lista do autocompletar ganhou outro tamanho: a largura e as linhas.
    pub list_size: Option<(f32, usize)>,
}

/// Uma posição que continua certa enquanto se escreve antes ou depois dela.
#[derive(Debug, Clone, Copy)]
enum Place {
    FromStart(Pos),
    /// Quantas linhas faltam para o fim do arquivo, e bytes para o fim da linha.
    FromEnd(usize, usize),
}

impl Place {
    fn from_end(pos: Pos, lines: &[String]) -> Self {
        Self::FromEnd(lines.len() - pos.line, lines[pos.line].len() - pos.byte)
    }

    fn pos(self, lines: &[String]) -> Option<Pos> {
        match self {
            Self::FromStart(pos) => Some(pos),
            Self::FromEnd(line, byte) => {
                let line = lines.len().checked_sub(line)?;
                Some(Pos::new(line, lines.get(line)?.len().checked_sub(byte)?))
            }
        }
    }
}

struct Fields {
    /// O campo de agora: o texto que ele tinha e onde começa.
    now: Option<(String, Pos)>,
    /// O que foi escrito em cada um que já passou. Outro com o mesmo texto recebe o mesmo.
    filled: Vec<(String, String)>,
    /// Os próximos: onde estão e o texto de cada um.
    next: Vec<(Place, String)>,
    last: Place,
    /// A linha do campo de agora. Sair dela desiste.
    line: usize,
}

impl Fields {
    /// Os que ainda estão como foram criados.
    fn waiting(&self, lines: &[String]) -> Vec<(Pos, usize)> {
        let place = |(place, text): &(Place, String)| {
            let pos = place.pos(lines)?;
            let same = lines[pos.line].get(pos.byte..)?.starts_with(text.as_str());
            same.then_some((pos, pos.byte + text.len()))
        };
        self.next.iter().filter_map(place).collect()
    }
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
    /// O que a lista pôs depois do cursor, na linha dele: digitar por cima só anda.
    closing: Option<(usize, String)>,
    /// O `:=` que a lista pôs antes do cursor, e o que falta para quem o escreve de novo.
    assigned: Option<(Pos, &'static str)>,
    /// Os campos de um trecho pronto que ainda faltam preencher.
    fields: Option<Fields>,
    /// Os blocos do arquivo, e a versão dele a que se referem.
    blocks: (Option<(u64, u64)>, Blocks),
    /// Pedidos feitos neste quadro.
    requests: EditorRequests,
    font: FontId,
    char_width: f32,
    /// Onde cada linha aparece, com a quebra na margem.
    pub rows: Rows,
    /// Rolagem pedida pelo minimapa.
    jump: Option<f32>,
    /// Onde o cursor estava e desde quando: ele pisca a partir daí.
    still: (Option<(u64, u64, Pos)>, f64),
    /// Giro da roda que ainda não completou um passo.
    wheel: f32,
    /// As linhas em que mudar um nome muda os iguais, e o arquivo delas.
    sync: Option<(u64, SyncEdit)>,
    /// Ctrl+K foi usado: o próximo número põe um bookmark.
    marking: bool,
    /// O número já foi usado, mas o texto dele ainda vai chegar.
    skip_text: bool,
    /// O nome sobre o qual já se perguntou: a revisão do texto e onde ele começa.
    asked: Option<(u64, u64, Pos)>,
    /// O mouse estava aqui quando a pessoa usou o teclado, um botão ou a roda: só vale parar em um
    /// nome depois de mexer nele.
    resting: Option<Pos2>,
}

/// O número de uma tecla, também no teclado numérico.
fn digit(key: Key) -> Option<u8> {
    let name = key.name().as_bytes();
    (name.len() == 1 && name[0].is_ascii_digit()).then(|| name[0] - b'0')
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

/// Quanto tempo o mouse fica parado em um nome antes de aparecer o que ele é, em segundos.
const NAME_DELAY: f32 = 0.5;

/// O estado das cores no começo de uma linha.
pub fn state_at(document: &mut Document, index: usize) -> State {
    let Document { buffer, states, language, .. } = document;
    let mut dirty = std::mem::replace(&mut buffer.dirty_from, usize::MAX);
    states.at(buffer.lines(), index, &mut dirty, *language)
}

/// De quanto em quanto tempo o cursor pisca, em segundos. None: o Windows está com isso desligado.
fn blink_time() -> Option<f64> {
    #[link(name = "user32")]
    unsafe extern "system" {
        safe fn GetCaretBlinkTime() -> u32;
    }
    match GetCaretBlinkTime() {
        0 => Some(0.53),
        u32::MAX => None,
        time => Some(f64::from(time) / 1000.0),
    }
}

/// A seta depois de um comando que sai de onde está.
fn arrow(painter: &egui::Painter, center: Pos2, size: f32, kind: JumpKind) {
    let (up, color) = match kind {
        JumpKind::Down => (false, theme::added()),
        JumpKind::Back => (true, theme::added()),
        JumpKind::Raise => (true, theme::error()),
    };
    let (half, side) = (size / 2.0, if up { -1.0 } else { 1.0 });
    let at = |x: f32, y: f32| center + vec2(x * half, y * half * side);
    let head = vec![at(-0.85, 0.0), at(0.85, 0.0), at(0.0, 1.0)];
    painter.add(egui::Shape::convex_polygon(head, color, egui::Stroke::NONE));
    painter.rect_filled(Rect::from_two_pos(at(-0.35, 0.1), at(0.35, -1.0)), 0.0, color);
}

/// O que está em um ponto da tela.
struct Hit {
    pos: Pos,
    /// Sobre o texto, e não depois do fim dele.
    near: bool,
}

impl PasCraftEditorView {
    fn update_rows(&mut self, document: &mut Document) {
        self.lay_rows(document, self.rows.limit());
    }

    fn lay_rows(&mut self, document: &mut Document, limit: Option<usize>) {
        let version = (document.id, document.buffer.revision);
        if self.blocks.0 != Some(version) {
            let pascal = document.language == Language::Pascal;
            let blocks = if pascal { Blocks::new(document.buffer.lines()) } else { Blocks::default() };
            self.blocks = (Some(version), blocks);
        }
        let blocks = &self.blocks.1;
        let line = document.buffer.cursor().line;
        self.open_folds(&mut document.buffer, line);
        let folds = document.buffer.folded.iter().filter_map(|line| blocks.fold_at(*line));
        let hidden = folds.map(|f| (f.from + 1, f.to)).collect();
        self.rows.update(version, document.buffer.lines(), limit, hidden);
    }

    /// O cursor e a linha em que o programa parou nunca ficam escondidos.
    fn open_folds(&self, buffer: &mut TextBuffer, line: usize) {
        let hides = |from: &usize| {
            self.blocks.1.fold_at(*from).is_some_and(|f| (f.from + 1..=f.to).contains(&line))
        };
        buffer.folded.retain(|from| !hides(from));
    }

    /// Quanto uma parte da linha anda para o lado, em relação à linha inteira.
    fn shift(&self, galley: &Galley, line: &str, part: &Segment) -> f32 {
        part.indent as f32 * self.char_width - x_of(galley, line, part.from)
    }

    /// O cursor aparece neste instante. Mexer nele ou escrever o deixa aceso por um tempo.
    fn caret_on(&mut self, ui: &Ui, document: &Document) -> bool {
        let (now, focused) = ui.input(|i| (i.time, i.focused));
        let place = Some((document.id, document.buffer.revision, document.buffer.cursor()));
        if self.still.0 != place {
            self.still = (place, now);
        }
        // Com outro programa na frente não há por que redesenhar a janela
        let Some(blink) = blink_time().filter(|_| focused) else { return true };
        let turns = ((now - self.still.1) / blink).max(0.0);
        let left = (1.0 - turns.fract()) * blink;
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.01)));
        (turns as u64).is_multiple_of(2)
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
        if !options.folding {
            document.buffer.folded.clear();
        }
        self.lay_rows(document, limit);
        if let Some(line) = marks.execution.filter(|line| self.rows.is_hidden(*line)) {
            self.open_folds(&mut document.buffer, line);
            self.lay_rows(document, limit);
        }
        let digits = document.buffer.lines().len().to_string().len().max(3);
        let digits = if options.line_numbers { digits } else { 0 };
        let folds = if options.folding { GUTTER_FOLDS } else { 0.0 };
        let gutter = GUTTER_MARKS + digits as f32 * char_width + GUTTER_PADDING * 2.0 + folds;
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
                    let link = response.hover_pos().and_then(|pos| self.link(ui, document, pos - text, row));
                    let icon = if link.is_some() { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Text };
                    ui.ctx().set_cursor_icon(icon);
                }
                // Um clique na margem não move o cursor
                let on_gutter = ui.input(|i| i.pointer.press_origin()).is_some_and(in_gutter);
                if response.clicked()
                    && let Some(pos) = response.interact_pointer_pos().filter(|p| in_gutter(*p))
                {
                    let row = ((pos.y - text.y) / row).max(0.0) as usize;
                    let line = self.rows.line_at(row).0;
                    let on_mark = pos.x < clip.left() + GUTTER_MARKS * 2.0;
                    let on_box = pos.x > clip.left() + gutter - GUTTER_FOLDS - 3.0;
                    if options.folding && on_box && self.blocks.1.fold_at(line).is_some() {
                        self.requests.command = Some(Command::ToggleFold(Some(line)));
                    } else if on_mark && self.sync_line(document) == Some(line) {
                        self.toggle_sync(document);
                        response.request_focus();
                    } else {
                        self.requests.breakpoint = Some(line);
                    }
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
                                escape: self.completion.is_some() || self.sync.is_some(),
                            },
                        );
                    });
                    let page = ((clip.height() / row) as usize).saturating_sub(1).max(1);
                    moved |= self.keyboard(ui, document, page, options, marks.templates);
                }

                if self.sync.as_mut().is_some_and(|(id, sync)| *id != document.id || !sync.update(&mut document.buffer)) {
                    self.sync = None;
                }
                self.update_rows(document);
                let caret_on = response.has_focus() && self.caret_on(ui, document);
                let fixed = self.paint(ui, document, text, row, gutter, caret_on, marks, options);
                if fixed.is_some() {
                    self.requests.command = fixed;
                    response.request_focus();
                }
                let on_sync = |pos: &Pos2| {
                    let line = self.rows.line_at(((pos.y - text.y) / row).max(0.0) as usize).0;
                    pos.x < clip.left() + GUTTER_MARKS * 2.0 && self.sync_line(document) == Some(line)
                };
                if response.hover_pos().filter(on_sync).is_some() {
                    let text = match self.sync {
                        Some(_) => "Terminar a edição conjunta (Esc)",
                        None => "Editar junto os nomes iguais da seleção",
                    };
                    response.clone().on_hover_text_at_pointer(text);
                }
                if !response.hover_pos().is_some_and(in_gutter) {
                    self.hover(ui, &response, document, text, row, marks, options.name_info);
                }

                let (x, at) = self.place(ui, document, document.buffer.cursor());
                let caret = Rect::from_min_size(text + vec2(x, at as f32 * row), vec2(2.0, row));
                if self.completion.as_mut().is_some_and(|list| !list.update(document)) {
                    self.completion = None;
                }
                if let Some(list) = &mut self.completion
                    && list.show(ui, caret, char_width, document, (options.list_width, options.list_rows))
                {
                    self.closing = list.closing.take();
                    self.assigned = list.assigned.take().map(|pos| (pos, ASSIGN));
                    let chosen = list.chosen.take();
                    self.completion = None;
                    if let Some(name) = chosen {
                        self.choose_template(&mut document.buffer, &name, options.indent, marks.templates);
                        moved = true;
                    }
                    response.request_focus();
                    ui.ctx().request_repaint();
                }
                let resized = self.completion.as_mut().and_then(|list| list.resized.take());
                if resized.is_some() {
                    self.requests.list_size = resized;
                    response.request_focus();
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
        name_info: bool,
    ) {
        let asked = self.asked.take();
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
        } else if name_info && near && document.language == Language::Pascal {
            self.explain(ui, document, text, row, Pos::new(line, byte), pointer, marks.info, asked);
        }
    }

    /// A declaração do nome em que o mouse parou.
    #[allow(clippy::too_many_arguments)]
    fn explain(
        &mut self,
        ui: &Ui,
        document: &Document,
        text: Pos2,
        row: f32,
        pos: Pos,
        pointer: Pos2,
        found: Option<&FoundInfo>,
        asked: Option<(u64, u64, Pos)>,
    ) {
        let (busy, still) = ui.input(|i| {
            let used = |e: &Event| matches!(e, Event::Key { .. } | Event::Text(_) | Event::MouseWheel { .. });
            (i.pointer.any_down() || i.events.iter().any(used), i.pointer.time_since_last_movement())
        });
        if busy {
            self.resting = Some(pointer);
        }
        if self.resting == Some(pointer) || self.completion.is_some() || egui::Popup::is_any_open(ui.ctx()) {
            return;
        }
        self.resting = None;
        let word = document.buffer.word_at(pos);
        let name = &document.buffer.lines()[pos.line][word.clone()];
        if !name.starts_with(|c: char| c.is_alphabetic() || c == '_') {
            return;
        }
        let revision = document.buffer.revision;
        let start = Pos::new(pos.line, word.start);
        let key = (document.id, revision, start);
        if asked != Some(key) {
            if still < NAME_DELAY {
                let left = std::time::Duration::from_secs_f32(NAME_DELAY - still);
                ui.ctx().request_repaint_after(left);
                return;
            }
            self.requests.command = Some(Command::Explain { document: document.id, revision, at: start });
        }
        self.asked = Some(key);
        let found = found.filter(|f| f.revision == revision && f.at == start);
        if let Some(info) = found.and_then(|f| f.info.as_ref()) {
            let (left, at) = self.place(ui, document, start);
            let (right, _) = self.place(ui, document, Pos::new(pos.line, word.end));
            let size = vec2((right - left).max(self.char_width), row);
            let rect = Rect::from_min_size(text + vec2(left, at as f32 * row), size);
            name_view::show(ui, rect, info, self.font.size - 1.0);
        }
    }

    /// O nome sob o mouse, com Ctrl apertado: um clique vai até a declaração dele.
    fn link(&self, ui: &Ui, document: &Document, at: Vec2, row: f32) -> Option<(usize, std::ops::Range<usize>)> {
        let line = (at.y / row).max(0.0) as usize;
        let ctrl = ui.input(|i| i.modifiers.command);
        if !ctrl || document.language != Language::Pascal || line >= self.rows.total() {
            return None;
        }
        let Hit { pos, near } = self.hit(ui, document, at.x, line);
        let word = document.buffer.word_at(pos);
        let name = &document.buffer.lines()[pos.line][word.clone()];
        (near && name.starts_with(|c: char| c.is_alphabetic() || c == '_')).then_some((pos.line, word))
    }

    /// Onde fica o botão da edição conjunta: ela está ligada, ou há mais de uma linha selecionada.
    fn sync_line(&self, document: &Document) -> Option<usize> {
        if let Some((_, sync)) = self.sync.as_ref().filter(|(id, _)| *id == document.id) {
            return Some(sync.first);
        }
        let ok = document.language == Language::Pascal && !document.buffer.read_only;
        let (from, to) = document.buffer.selection().filter(|_| ok)?;
        (from.line < to.line).then_some(from.line)
    }

    fn toggle_sync(&mut self, document: &mut Document) {
        if self.sync.take().is_some() {
            return;
        }
        let Some((from, _)) = document.buffer.selection() else { return };
        let state = state_at(document, from.line);
        self.completion = None;
        self.sync = SyncEdit::start(&mut document.buffer, state).map(|sync| (document.id, sync));
    }

    /// Tab, Esc e o desfazer mudam de sentido durante a edição conjunta. Verdadeiro: a tecla foi usada.
    fn sync_key(&mut self, event: &Event, buffer: &mut TextBuffer) -> bool {
        let Some((_, sync)) = &mut self.sync else { return false };
        let Event::Key { key, pressed: true, modifiers, .. } = event else { return false };
        match key {
            // Outra tecla no mesmo quadro pode ter mudado o texto
            Key::Tab if !modifiers.command && sync.update(buffer) => sync.next(buffer, modifiers.shift),
            Key::Escape => {
                self.sync = None;
                buffer.move_to(buffer.cursor(), false);
                true
            }
            Key::Z | Key::Y if modifiers.command => {
                sync.update(buffer);
                self.sync = None;
                false
            }
            _ => false,
        }
    }

    /// Ctrl+K e um número põe um bookmark, e Ctrl e o número vai até ele. Verdadeiro: a tecla foi usada.
    fn bookmark_key(&mut self, event: &Event, buffer: &mut TextBuffer) -> bool {
        match event {
            Event::Text(_) if std::mem::take(&mut self.skip_text) => true,
            Event::Key { key, pressed: true, modifiers, .. } => {
                self.skip_text = false;
                let marking = std::mem::take(&mut self.marking);
                match digit(*key) {
                    Some(number) if marking || modifiers.command && modifiers.shift && !modifiers.alt => {
                        buffer.toggle_bookmark(number);
                        self.skip_text = !modifiers.command;
                        true
                    }
                    Some(number) if modifiers.command && !modifiers.alt => {
                        buffer.go_to_bookmark(number);
                        true
                    }
                    _ => {
                        self.marking = *key == Key::K && modifiers.command && !modifiers.shift && !modifiers.alt;
                        self.marking
                    }
                }
            }
            _ => false,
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
    fn keyboard(
        &mut self,
        ui: &Ui,
        document: &mut Document,
        page: usize,
        options: &EditorOptions,
        own: &[Template],
    ) -> bool {
        let indent = options.indent;
        let mut moved = false;
        for event in ui.input(|i| i.events.clone()) {
            if self.bookmark_key(&event, &mut document.buffer) {
                moved = true;
                continue;
            }
            if let Some(list) = &mut self.completion {
                let (used, open) = list.key(&event, document);
                if !open {
                    self.closing = list.closing.take();
                    self.assigned = list.assigned.take().map(|pos| (pos, ASSIGN));
                    let chosen = list.chosen.take();
                    self.completion = None;
                    if let Some(name) = chosen {
                        self.choose_template(&mut document.buffer, &name, indent, own);
                    }
                }
                if used {
                    moved = true;
                    continue;
                }
            }
            let buffer = &mut document.buffer;
            if self.sync_key(&event, buffer) {
                moved = true;
                continue;
            }
            if self.type_over(&event, buffer) {
                moved = true;
                continue;
            }
            if self.next_field(&event, buffer) || options.templates && self.template(&event, buffer, indent, own) {
                moved = true;
                continue;
            }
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

    /// O `:=` já veio com a propriedade: quem o escreve de novo não o repete, e um ponto o tira.
    fn assign_over(&mut self, event: &Event, buffer: &mut TextBuffer) -> bool {
        let Some((pos, rest)) = self.assigned else { return false };
        let Event::Text(text) = event else { return false };
        self.assigned = None;
        let before = buffer.lines().get(pos.line).and_then(|line| line.get(..pos.byte));
        if buffer.cursor() != pos || buffer.selection().is_some() || !before.is_some_and(|b| b.ends_with(ASSIGN)) {
            return false;
        }
        let left = [rest, rest.trim_start()].into_iter().find_map(|rest| rest.strip_prefix(text.as_str()));
        if let Some(left) = left {
            self.assigned = (!left.is_empty()).then_some((pos, left));
            return true;
        }
        if matches!(text.as_str(), "." | "[") && rest == ASSIGN {
            buffer.replace(Pos::new(pos.line, pos.byte - ASSIGN.len()), pos, "");
        }
        false
    }

    /// `('` e `');` vieram com a lista: escrever o fim, ou Tab, passa por eles em vez de repetir.
    fn type_over(&mut self, event: &Event, buffer: &mut TextBuffer) -> bool {
        if self.assign_over(event, buffer) {
            return true;
        }
        let Some((line, rest)) = &mut self.closing else { return false };
        let cursor = buffer.cursor();
        let after = &buffer.lines()[cursor.line.min(buffer.lines().len() - 1)][cursor.byte..];
        if cursor.line != *line || buffer.selection().is_some() || !after.ends_with(rest.as_str()) {
            self.closing = None;
            return false;
        }
        let steps = match event {
            Event::Text(text) if after == rest.as_str() && rest.starts_with(text.as_str()) => text.len(),
            Event::Key { key: Key::Tab, pressed: true, modifiers: Modifiers::NONE, .. } => after.len(),
            _ => return false,
        };
        if steps == 0 {
            return false;
        }
        buffer.move_to(Pos::new(cursor.line, cursor.byte + steps), false);
        match steps < rest.len() {
            true => drop(rest.drain(..steps)),
            false => self.closing = None,
        }
        true
    }

    /// `try` e Enter ou Tab viram o bloco inteiro.
    fn template(&mut self, event: &Event, buffer: &mut TextBuffer, indent: usize, own: &[Template]) -> bool {
        let Event::Key { key: key @ (Key::Enter | Key::Tab), pressed: true, modifiers: Modifiers::NONE, .. } = event
        else {
            return false;
        };
        if buffer.selection().is_some() || buffer.read_only {
            return false;
        }
        let found = expand(buffer.lines(), buffer.cursor(), indent, *key == Key::Enter, own);
        found.map(|found| self.put_template(buffer, found)).is_some()
    }

    /// O que Ctrl+J faz: um nome já escrito vira o template, e sem ele vem a lista.
    pub fn insert_template(&mut self, document: &mut Document, indent: usize, own: &[Template]) {
        let buffer = &mut document.buffer;
        if buffer.read_only || document.language != Language::Pascal {
            return;
        }
        if let Some((_, to)) = buffer.selection() {
            buffer.move_to(to, false);
        }
        let cursor = buffer.cursor();
        let line = &buffer.lines()[cursor.line];
        let word = line[word_start(line, cursor.byte)..cursor.byte].to_owned();
        match insert(buffer.lines(), cursor, &word, indent, own) {
            Some(found) => {
                self.completion = None;
                self.put_template(buffer, found);
            }
            None => self.completion = PasCraftCompletionView::templates(document, all(own)),
        }
    }

    fn choose_template(&mut self, buffer: &mut TextBuffer, name: &str, indent: usize, own: &[Template]) {
        if let Some(found) = insert(buffer.lines(), buffer.cursor(), name, indent, own) {
            self.put_template(buffer, found);
        }
    }

    fn put_template(&mut self, buffer: &mut TextBuffer, found: Expansion) {
        buffer.replace(found.start, found.end, &found.text);
        let lines = buffer.lines();
        let mut next: Vec<(Place, String)> = Vec::new();
        for (from, to) in &found.fields {
            next.push((Place::from_end(*from, lines), lines[from.line][from.byte..to.byte].to_owned()));
        }
        // Preencher um campo muda só o que vem depois dele
        let after = found.fields.last().is_none_or(|(from, _)| *from < found.last);
        let last = if after { Place::from_end(found.last, lines) } else { Place::FromStart(found.last) };
        buffer.move_to(found.last, false);
        if !next.is_empty() {
            self.fields = Some(Fields { now: None, filled: Vec::new(), next, last, line: found.last.line });
            self.advance(buffer, false);
        }
    }

    /// Tab vai para o próximo campo, e Enter para o fim deles.
    fn next_field(&mut self, event: &Event, buffer: &mut TextBuffer) -> bool {
        let Some(fields) = &self.fields else { return false };
        let Event::Key { key, pressed: true, modifiers: Modifiers::NONE, .. } = event else { return false };
        if *key == Key::Escape || buffer.cursor().line != fields.line {
            self.fields = None;
            return false;
        }
        matches!(key, Key::Tab | Key::Enter) && self.advance(buffer, *key == Key::Enter)
    }

    fn advance(&mut self, buffer: &mut TextBuffer, finish: bool) -> bool {
        let Some(fields) = &mut self.fields else { return false };
        let cursor = buffer.cursor();
        if let Some((text, from)) = fields.now.take()
            && cursor.line == from.line
            && let Some(written) = buffer.lines()[cursor.line].get(from.byte..cursor.byte)
            && written != text
        {
            fields.filled.push((text, written.to_owned()));
        }
        while let Some((pos, end)) = fields.waiting(buffer.lines()).first().copied() {
            // Os que mudaram antes deste ficam para trás
            let lines = buffer.lines();
            let at = fields.next.iter().position(|(place, _)| place.pos(lines) == Some(pos));
            let Some((_, text)) = fields.next.drain(..=at.unwrap_or(0)).next_back() else { break };
            let end = Pos::new(pos.line, end);
            if let Some((_, written)) = fields.filled.iter().find(|(before, _)| *before == text) {
                buffer.replace(pos, end, written);
            } else if !finish {
                fields.line = pos.line;
                fields.now = Some((text, pos));
                buffer.select(pos, end);
                return true;
            }
        }
        let last = fields.last.pos(buffer.lines());
        self.fields = None;
        if let Some(last) = last {
            buffer.move_to(last, false);
        }
        last.is_some()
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
        caret_on: bool,
        marks: &EditorMarks,
        options: &EditorOptions,
    ) -> Option<Command> {
        let mut chosen = None;
        let clip = ui.clip_rect();
        let count = document.buffer.lines().len();
        let visible = |y: f32| ((y - text.y) / row).max(0.0) as usize;
        let first = self.rows.line_at(visible(clip.top())).0;
        let last = self.rows.line_at(visible(clip.bottom())).0.min(count - 1);
        let folds = if options.folding { GUTTER_FOLDS } else { 0.0 };
        // Uma folga para a linha dos blocos que começam na primeira coluna
        let text_clip = Rect::from_min_max(pos2(clip.left() + gutter - 4.0, clip.top()), clip.max);
        let waiting = self.fields.as_ref().map(|f| f.waiting(document.buffer.lines())).unwrap_or_default();
        let painter = ui.painter().with_clip_rect(clip);
        let code = ui.painter().with_clip_rect(text_clip);
        let cursor = document.buffer.cursor();
        let selection = document.buffer.selection();
        let search = marks.search.map(Query::matcher);
        let same = document.buffer.selected_name().map(|name| {
            Query { text: name.to_owned(), whole_word: true, ..Default::default() }.matcher()
        });
        let sync = self.sync.as_ref().map(|(_, sync)| sync);
        let places = sync.map(SyncEdit::places).unwrap_or_default();
        let mouse = ui.input(|i| i.pointer.hover_pos()).filter(|pos| text_clip.contains(*pos));
        let link = mouse.and_then(|pos| self.link(ui, document, pos - text, row));
        let sync_line = self.sync_line(document);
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
        for index in (first..=last).filter(|index| !self.rows.is_hidden(*index)) {
            let state = state_at(document, index);
            let line = &document.buffer.lines()[index];
            let parts = segments(line, self.rows.limit());
            let top = text.y + self.rows.first(index) as f32 * row;
            let height = row * parts.len() as f32;
            let band = Rect::from_min_size(pos2(clip.left(), top), vec2(clip.width(), height));
            if marks.execution == Some(index) {
                shapes.push(egui::Shape::rect_filled(band, 0.0, theme::execution()));
            } else if sync.is_some_and(|s| (s.first..=s.last).contains(&index)) {
                // A faixa delas vem depois do laço, inteira
            } else if index == cursor.line && selection.is_none() && options.current_line {
                shapes.push(egui::Shape::rect_filled(band, 0.0, theme::current_line()));
            }

            let galley = layout(ui, &self.font, index, line, state, document);
            let offset = (row - galley.size().y) / 2.0;
            let found = search.as_ref().map(|s| s.matches(line)).unwrap_or_default();
            let same = same.as_ref().map(|s| s.matches(line)).unwrap_or_default();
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
                for range in &same {
                    let (from, to) = (x(range.start), x(range.end));
                    if to > from {
                        let rect = Rect::from_min_max(pos2(from, top), pos2(to, top + row));
                        code.rect_filled(rect, 0.0, theme::added().gamma_multiply(0.45));
                    }
                }
                for ((_, range), now) in places.iter().filter(|((line, _), _)| *line == index) {
                    let (from, to) = (x(range.start), x(range.end));
                    if to > from {
                        if *now {
                            let rect = Rect::from_min_max(pos2(from, top), pos2(to, top + row));
                            code.rect_filled(rect, 0.0, theme::selection());
                        }
                        code.hline(from..=to, top + row - 1.5, egui::Stroke::new(1.0, theme::accent()));
                    }
                }
                if let Some((_, range)) = link.as_ref().filter(|(line, _)| *line == index) {
                    let stroke = egui::Stroke::new(1.0, theme::accent());
                    code.hline(x(range.start)..=x(range.end), top + row - 1.5, stroke);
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
                for (pos, end) in waiting.iter().filter(|(pos, _)| pos.line == index) {
                    let rect = Rect::from_min_max(pos2(x(pos.byte), top + 1.0), pos2(x(*end), top + row - 1.0));
                    let border = egui::Stroke::new(1.0, theme::accent().gamma_multiply(0.7));
                    code.rect(rect, 2.0, theme::selection().gamma_multiply(0.5), border, egui::StrokeKind::Outside);
                }
                if index == cursor.line && caret_on && number == cursor_part {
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
                let jumps = self.blocks.1.jumps.iter().filter(|j| options.jumps && j.at.line == index);
                let mut after = x(line.len());
                for jump in jumps.filter(|j| segment_of(&parts, j.at.byte.min(line.len())) == number) {
                    // Com mais código ou um comentário depois, vai para o fim da linha
                    let last = line.get(jump.at.byte..).is_none_or(|rest| rest.trim().is_empty());
                    let from = if last { x(jump.at.byte) } else { after + self.char_width * 0.5 };
                    let size = (row * 0.62).round();
                    arrow(&code, pos2(from + 3.0 + size / 2.0, top + row / 2.0), size, jump.kind);
                    after = from + size;
                }
                let folded = last_part && document.buffer.folded.contains(&index)
                    && self.blocks.1.fold_at(index).is_some();
                if folded {
                    let at = pos2(x(line.len()) + self.char_width, top + 2.0);
                    let rect = Rect::from_min_size(at, vec2(self.char_width * 3.0, row - 4.0));
                    let id = ui.scope_id().with(("folded", document.id, index));
                    let more = ui.interact(rect.intersect(text_clip), id, Sense::click_and_drag());
                    let more = more.on_hover_text("Abrir").on_hover_cursor(egui::CursorIcon::PointingHand);
                    let color = if more.hovered() { theme::accent() } else { theme::weak_text() };
                    let border = egui::Stroke::new(1.0, color);
                    code.rect_stroke(rect, 2.0, border, egui::StrokeKind::Inside);
                    code.text(rect.center(), Align2::CENTER_CENTER, "...", self.font.clone(), color);
                    if more.clicked() {
                        chosen = Some(Command::ToggleFold(Some(index)));
                    }
                }
                if last_part && options.inline_problems {
                    let space = if folded { 7.0 } else { 3.0 };
                    let from = pos2(x(line.len()) + self.char_width * space, top);
                    let place = Rect::from_min_max(from, pos2(clip.right() - 14.0, top + row));
                    let pressed = self.inline_problem(ui, &code, place, index, document, marks.fixes);
                    chosen = pressed.or(chosen);
                }
            }

            if marks.line_changes
                && let Some(color) = theme::line_change(document.changes.of(index))
            {
                let at = pos2(clip.left() + gutter - folds - 6.0, top);
                painter.rect_filled(Rect::from_min_size(at, vec2(3.0, height)), 0.0, color);
            }
            if let Some((_, valid)) = marks.breakpoints.iter().find(|(line, _)| *line == index) {
                let center = pos2(clip.left() + GUTTER_MARKS, top + row / 2.0);
                if *valid {
                    let marked = document.buffer.bookmarks.iter().any(|(_, line)| *line == index);
                    painter.circle_filled(center, if marked { 8.0 } else { 5.0 }, theme::error());
                } else {
                    painter.circle_stroke(center, 4.5, egui::Stroke::new(1.5, theme::line_number()));
                }
            }
            let mark = Rect::from_center_size(pos2(clip.left() + GUTTER_MARKS, top + row / 2.0), Vec2::splat(14.0));
            if let Some((number, _)) = document.buffer.bookmarks.iter().find(|(_, line)| *line == index) {
                // Sobre um ponto de parada, a borda vermelha dele continua aparecendo
                painter.rect_filled(mark.shrink(1.5), 2.0, theme::warning());
                let font = FontId::monospace(10.0);
                painter.text(mark.center(), Align2::CENTER_CENTER, number, font, theme::background());
            }
            if sync_line == Some(index) {
                painter.rect_filled(mark, 2.0, theme::background());
                icons::tool(&painter, mark, Tool::SyncEdit);
            }
            if !options.line_numbers {
                continue;
            }
            let current = index == cursor.line;
            painter.text(
                pos2(clip.left() + gutter - folds - GUTTER_PADDING, top + row / 2.0),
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
        if let Some(sync) = sync {
            // Em um retângulo só, para não aparecer um risco entre as linhas
            let y = |line: usize| text.y + self.rows.first(line) as f32 * row;
            let below = if sync.last + 1 < count { y(sync.last + 1) } else { text.y + self.rows.total() as f32 * row };
            let band = Rect::from_x_y_ranges(clip.x_range(), y(sync.first)..=below);
            shapes.insert(0, egui::Shape::rect_filled(band, 0.0, theme::selection().gamma_multiply(0.4)));
        }
        painter.set(bands, egui::Shape::Vec(shapes));
        let middle = |line: usize| text.y + (self.rows.first(line) as f32 + 0.5) * row;
        if options.guides {
            self.paint_guides(&code, document, text.x, first..=last, &middle);
        }
        if options.folding {
            let x = (clip.left() + gutter - 9.0).round() + 0.5;
            let stroke = egui::Stroke::new(1.0, theme::line_number());
            for fold in self.blocks.1.folds.iter().filter(|f| (first..=last).contains(&f.from)) {
                if self.rows.is_hidden(fold.from) {
                    continue;
                }
                let folded = document.buffer.folded.contains(&fold.from);
                let center = pos2(x, middle(fold.from).round() + 0.5);
                let area = Rect::from_center_size(center, Vec2::splat(9.0));
                painter.rect(area, 0.0, theme::background(), stroke, egui::StrokeKind::Middle);
                painter.hline(x - 2.5..=x + 2.5, center.y, egui::Stroke::new(1.0, theme::text()));
                if folded {
                    painter.vline(x, center.y - 2.5..=center.y + 2.5, egui::Stroke::new(1.0, theme::text()));
                }
            }
        }
        chosen
    }

    /// Uma linha de cada begin até o end dele, na coluna em que a linha dele começa.
    fn paint_guides(
        &self,
        painter: &egui::Painter,
        document: &Document,
        left: f32,
        shown: std::ops::RangeInclusive<usize>,
        middle: &dyn Fn(usize) -> f32,
    ) {
        let lines = document.buffer.lines();
        let half = self.origin.map_or(8.0, |(_, cell)| cell.y / 2.0);
        for block in &self.blocks.1.blocks {
            let (from, to) = (block.from.line, block.to.line);
            if from == to || from > *shown.end() || to < *shown.start() || self.rows.is_hidden(from) {
                continue;
            }
            let start = lines[from].len() - lines[from].trim_start().len();
            let tabs = lines[from][..start].matches('\t').count();
            let x = left + (start + tabs * 3) as f32 * self.char_width - 2.5;
            let stroke = egui::Stroke::new(1.0, theme::guide(block.level));
            // Em `if A then begin` o traço começa embaixo da linha
            let first = block.from.byte == start;
            let (top, bottom) = (middle(from) + if first { 3.0 - half } else { half }, middle(to) + half - 3.0);
            painter.vline(x, top..=bottom, stroke);
            painter.hline(x..=x + 4.0, bottom, stroke);
            if first {
                painter.hline(x..=x + 4.0, top, stroke);
            }
        }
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
    // Uma unit com pontos no nome conta inteira
    let full = &rest[..rest.find(|c| !word(c) && c != '.').unwrap_or(rest.len())];
    let full = full.trim_end_matches('.');
    if full.contains('.') && problem.text.contains(full) {
        return (start, start + full.len());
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
    fn underlines_the_whole_unit_name() {
        let line = "  Teste.View.Clientes, Outra;";
        let mut problem = Message::new(Severity::Warning, "A unit Teste.View.Clientes não é usada.");
        problem.column = 3;
        assert_eq!(problem_range(&problem, line), (2, 21));
        problem.text = "Identifier not found \"Teste\"".into();
        assert_eq!(problem_range(&problem, line), (2, 7));
    }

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
