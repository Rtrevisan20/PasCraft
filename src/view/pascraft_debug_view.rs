//! View: os painéis da depuração, com as variáveis em árvore, a pilha e as expressões.
//!
//! Entre um passo e outro o programa roda por um instante. Os painéis continuam com o que mostravam
//! até a resposta nova chegar inteira, para nada piscar nem sair do lugar.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Rect, Response, RichText, Sense, Ui, pos2, vec2};

use super::pascraft_theme as theme;
use crate::controller::pascraft_debugger::{DebugStatus, Frame, PasCraftDebugger, Variable};
use crate::controller::pascraft_workspace::Command;

/// Rodando há mais tempo que isto, o que está na tela já não vale.
const STEP: Duration = Duration::from_millis(300);
const ROW: f32 = 20.0;
const INDENT: f32 = 14.0;
/// Do valor, o que cabe em uma linha. Inteiro, só com o mouse em cima.
const LONGEST: usize = 400;

/// Uma linha da árvore.
struct Row {
    depth: usize,
    /// O caminho pelos nomes: o mesmo em todas as paradas.
    key: String,
    variable: Variable,
    changed: bool,
}

/// O último valor visto de uma variável, e em qual parada ele mudou.
struct Seen {
    value: String,
    changed: u32,
}

/// Uma rotina na pilha, contada a partir da primeira: o mesmo nome pode estar em outra chamada.
type Scope = (usize, String);

pub struct PasCraftDebugView {
    expression: String,
    /// O que a pessoa abriu na árvore.
    open: HashSet<String>,
    seen: HashMap<(Scope, String), Seen>,
    rows: Vec<Row>,
    stack: Vec<Frame>,
    frame: usize,
    /// O valor de cada expressão, e se ele mudou.
    values: HashMap<String, (Result<String, String>, bool)>,
    /// A parada e a versão que estão na tela.
    pauses: u32,
    revision: Option<u64>,
    /// Desde quando o programa roda.
    running: Option<Instant>,
    /// Onde a coluna do nome termina, de 0 a 1.
    split: f32,
}

impl Default for PasCraftDebugView {
    fn default() -> Self {
        Self {
            expression: String::new(),
            open: HashSet::new(),
            seen: HashMap::new(),
            rows: Vec::new(),
            stack: Vec::new(),
            frame: 0,
            values: HashMap::new(),
            pauses: 0,
            revision: None,
            running: None,
            split: 0.4,
        }
    }
}

/// Guarda o valor e diz se ele mudou na parada atual.
fn note(
    seen: &mut HashMap<(Scope, String), Seen>,
    scope: &Scope,
    key: &str,
    value: &str,
    pause: u32,
) -> bool {
    match seen.get_mut(&(scope.clone(), key.to_owned())) {
        Some(old) => {
            if old.value != value {
                (old.value, old.changed) = (value.to_owned(), pause);
            }
            old.changed == pause
        }
        None => {
            let new = Seen { value: value.to_owned(), changed: 0 };
            seen.insert((scope.clone(), key.to_owned()), new);
            false
        }
    }
}

impl PasCraftDebugView {
    /// Acompanha o depurador, uma vez por quadro, com os painéis na tela ou não.
    pub fn follow(
        &mut self,
        ctx: &egui::Context,
        debugger: Option<&PasCraftDebugger>,
        watches: &[String],
        commands: &mut Vec<Command>,
    ) {
        let Some(debugger) = debugger else {
            self.forget();
            self.seen.clear();
            self.pauses = 0;
            return;
        };
        if !debugger.is_paused() {
            let since = *self.running.get_or_insert_with(Instant::now);
            match STEP.checked_sub(since.elapsed()) {
                Some(rest) if debugger.status == DebugStatus::Running => ctx.request_repaint_after(rest),
                _ => self.forget(),
            }
            return;
        }
        self.running = None;
        if self.revision == Some(debugger.revision) {
            return;
        }
        // Outra depuração, sem um quadro no meio
        if debugger.pauses < self.pauses {
            self.seen.clear();
        }
        let scope_of = |index: usize| {
            let name = debugger.stack.get(index).map(|f| f.name.clone()).unwrap_or_default();
            (debugger.stack.len() - index.min(debugger.stack.len()), name)
        };
        if debugger.pauses != self.pauses {
            self.pauses = debugger.pauses;
            let live: HashSet<Scope> = (0..debugger.stack.len()).map(scope_of).collect();
            self.seen.retain(|(scope, _), _| live.contains(scope));
        }
        (self.stack, self.frame) = (debugger.stack.clone(), debugger.frame);
        let scope = scope_of(debugger.frame);

        let mut complete = !debugger.choosing;
        self.values.retain(|name, _| watches.contains(name));
        for watch in watches {
            let Some(Some(value)) = debugger.values.get(watch) else {
                continue;
            };
            let (Ok(text) | Err(text)) = value;
            let changed = note(&mut self.seen, &scope, &format!("={watch}"), text, self.pauses);
            self.values.insert(watch.clone(), (value.clone(), changed));
        }

        let mut rows = Vec::new();
        self.add_rows(debugger, &scope, &debugger.locals, (0, ""), &mut rows, &mut complete, commands);
        if complete {
            self.rows = rows;
            self.revision = Some(debugger.revision);
        }
    }

    fn forget(&mut self) {
        self.rows.clear();
        self.stack.clear();
        self.values.clear();
        self.revision = None;
    }

    #[expect(clippy::too_many_arguments)]
    fn add_rows(
        &mut self,
        debugger: &PasCraftDebugger,
        scope: &Scope,
        variables: &[Variable],
        (depth, above): (usize, &str),
        rows: &mut Vec<Row>,
        complete: &mut bool,
        commands: &mut Vec<Command>,
    ) {
        for variable in variables {
            // Uma classe de cima não é um campo, mesmo com o nome de um
            let key = match variable.owner.as_str() {
                "" => format!("{above}/{}", variable.name),
                owner => format!("{above}/:{owner}"),
            };
            let changed = note(&mut self.seen, scope, &key, &variable.value, self.pauses);
            rows.push(Row { depth, key: key.clone(), variable: variable.clone(), changed });
            if !variable.open || !self.open.contains(&key) {
                continue;
            }
            match debugger.members(variable) {
                None => {
                    commands.push(Command::Expand(Box::new(variable.clone())));
                    *complete = false;
                }
                Some(None) => *complete = false,
                Some(Some([])) => {
                    let name = "(sem informação de depuração)".to_owned();
                    let variable = Variable { name, ..Variable::default() };
                    rows.push(Row { depth: depth + 1, key: String::new(), variable, changed: false });
                }
                Some(Some(members)) => {
                    let below = (depth + 1, key.as_str());
                    self.add_rows(debugger, scope, members, below, rows, complete, commands);
                }
            }
        }
    }

    pub fn variables(
        &mut self,
        ui: &mut Ui,
        debugger: Option<&PasCraftDebugger>,
        commands: &mut Vec<Command>,
    ) {
        let weak = |ui: &mut Ui, text: &str| {
            ui.label(RichText::new(text).color(theme::weak_text()));
        };
        match debugger.map(|d| (d.status, d.text.as_str())) {
            None => return weak(ui, "Nenhum programa em depuração."),
            Some((DebugStatus::Starting, _)) => return weak(ui, "Abrindo o programa..."),
            Some((DebugStatus::Finished, _)) => return weak(ui, "O programa terminou."),
            Some((DebugStatus::Running, _)) if self.stack.is_empty() => {
                return weak(ui, "O programa está rodando.");
            }
            Some((_, text)) if !text.is_empty() => {
                ui.colored_label(theme::warning(), text);
            }
            _ => {}
        }
        self.header(ui);
        let mut toggled = None;
        let split = self.split;
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("variables").auto_shrink(false).show_rows(
            ui,
            ROW,
            self.rows.len(),
            |ui, range| {
                for row in &self.rows[range] {
                    let Row { depth, key, variable, changed } = row;
                    let is_open = variable.open.then(|| self.open.contains(key));
                    let inherited = !variable.owner.is_empty() || key.is_empty();
                    let name_color = if inherited { theme::weak_text() } else { theme::text() };
                    let value = (variable.value.as_str(), value_color(*changed));
                    let start = *depth as f32 * INDENT;
                    let split = if inherited { 1.0 } else { split };
                    let (response, arrow) =
                        pair(ui, split, (start, is_open), (&variable.name, name_color), value);
                    let on_arrow = response.interact_pointer_pos().is_some_and(|p| arrow.contains(p));
                    if is_open.is_some() && (response.double_clicked() || response.clicked() && on_arrow) {
                        toggled = Some(key.clone());
                    }
                    if inherited {
                        if !key.is_empty() {
                            response.on_hover_text("Campos herdados desta classe");
                        }
                        continue;
                    }
                    let path = if variable.declared.is_empty() { &variable.path } else { &variable.declared };
                    response.context_menu(|ui| {
                        if ui.button("Copiar o valor").clicked() {
                            ui.copy_text(variable.value.clone());
                            ui.close();
                        }
                        if !path.is_empty() && ui.button("Acompanhar em Expressões").clicked() {
                            commands.push(Command::AddWatch(path.clone()));
                            ui.close();
                        }
                    });
                    response.on_hover_ui(|ui| {
                        if !variable.kind.is_empty() {
                            let kind = format!("{}: {}", variable.name, variable.kind);
                            ui.label(RichText::new(kind).monospace().color(theme::weak_text()));
                        }
                        ui.label(RichText::new(&variable.value).monospace());
                    });
                }
            },
        );
        if let Some(key) = toggled {
            if !self.open.remove(&key) {
                self.open.insert(key);
            }
            self.revision = None;
            ui.ctx().request_repaint();
        }
    }

    /// Os títulos das colunas, com a divisão que se arrasta.
    fn header(&mut self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let line = rect.left() + rect.width() * self.split;
        let font = egui::TextStyle::Small.resolve(ui.style());
        for (x, text) in [(rect.left() + 4.0, "Nome"), (line + 6.0, "Valor")] {
            let at = pos2(x, rect.center().y);
            ui.painter().text(at, Align2::LEFT_CENTER, text, font.clone(), theme::weak_text());
        }
        ui.painter().hline(rect.x_range(), rect.bottom(), (1.0, theme::border()));
        let grip = Rect::from_center_size(pos2(line, rect.center().y), vec2(8.0, ROW));
        let grip = ui.interact(grip, ui.scope_id().with("columns"), Sense::drag());
        if let Some(pointer) = grip.interact_pointer_pos().filter(|_| grip.dragged()) {
            self.split = ((pointer.x - rect.left()) / rect.width().max(1.0)).clamp(0.15, 0.85);
        }
        ui.painter().vline(line, rect.y_range().shrink(4.0), (1.0, theme::border()));
        grip.on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
    }

    pub fn stack(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        egui::ScrollArea::vertical().id_salt("stack").auto_shrink(false).show(ui, |ui| {
            for (index, frame) in self.stack.iter().enumerate() {
                // Marcas do compilador, não rotinas
                if frame.name.starts_with("DEBUGEND_") || frame.name.starts_with("DEBUGSTART_") {
                    continue;
                }
                let name = if frame.name == "$main" { "Programa principal" } else { &frame.name };
                let place = match frame.line {
                    0 => String::new(),
                    line => format!("  linha {line}"),
                };
                let text = RichText::new(format!("{name}{place}")).monospace();
                let text = if frame.line == 0 { text.color(theme::weak_text()) } else { text };
                let row = ui.selectable_label(index == self.frame, text);
                if row.on_hover_text(&frame.file).clicked() {
                    commands.push(Command::SelectFrame(index));
                }
            }
        });
    }

    pub fn watches(&mut self, ui: &mut Ui, watches: &[String], commands: &mut Vec<Command>) {
        self.header(ui);
        egui::ScrollArea::vertical().id_salt("watches").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, watch) in watches.iter().enumerate() {
                let value = match self.values.get(watch) {
                    Some((Ok(value), changed)) => (value.as_str(), value_color(*changed)),
                    Some((Err(error), _)) => (error.as_str(), theme::warning()),
                    None => ("", theme::weak_text()),
                };
                let (response, start) =
                    pair(ui, self.split, (0.0, None), (watch, theme::text()), value);
                let remove = ui.interact(start, ui.scope_id().with(("remove", index)), Sense::click());
                let color = if remove.hovered() { theme::error() } else { theme::weak_text() };
                let font = egui::TextStyle::Body.resolve(ui.style());
                ui.painter().text(start.center(), Align2::CENTER_CENTER, "×", font, color);
                if remove.on_hover_text("Remover").clicked() {
                    commands.push(Command::RemoveWatch(index));
                }
                if !value.0.is_empty() {
                    response.on_hover_text(RichText::new(value.0).monospace());
                }
            }
            ui.add_space(4.0);
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.expression)
                    .hint_text("Nova expressão, como Self.Caption")
                    .desired_width(f32::INFINITY),
            );
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let text = std::mem::take(&mut self.expression);
                if !text.trim().is_empty() {
                    commands.push(Command::AddWatch(text.trim().to_owned()));
                }
                field.request_focus();
            }
        });
    }
}

/// O que mudou desde a última parada fica em outra cor.
fn value_color(changed: bool) -> Color32 {
    if changed { theme::error() } else { theme::text() }
}

/// Nome e valor em colunas. Devolve também o lugar da seta, antes do nome.
fn pair(
    ui: &mut Ui,
    split: f32,
    (start, open): (f32, Option<bool>),
    (name, name_color): (&str, Color32),
    (value, color): (&str, Color32),
) -> (Response, Rect) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let line = rect.left() + rect.width() * split;
    let arrow = Rect::from_min_size(rect.min + vec2(start, 0.0), vec2(18.0, ROW));
    if !ui.is_rect_visible(rect) {
        return (response, arrow);
    }
    if response.hovered() {
        ui.painter().rect_filled(rect, 3.0, theme::raised());
    }
    let column = |from: f32, to: f32| {
        let clip = Rect::from_x_y_ranges(from..=to.max(from), rect.y_range());
        ui.painter().with_clip_rect(clip.intersect(ui.clip_rect()))
    };
    let names = column(rect.left(), line - 2.0);
    if let Some(open) = open {
        let c = arrow.center();
        let points = match open {
            true => vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)],
            false => vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)],
        };
        let stroke = egui::Stroke::NONE;
        names.add(egui::Shape::convex_polygon(points, theme::weak_text(), stroke));
    }
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let at = pos2(arrow.right(), rect.center().y);
    names.text(at, Align2::LEFT_CENTER, name, font.clone(), name_color);
    let short: String = value.chars().take(LONGEST).collect();
    let at = pos2(line + 6.0, rect.center().y);
    column(line + 4.0, rect.right()).text(at, Align2::LEFT_CENTER, short, font, color);
    (response, arrow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_only_what_changed_in_this_pause() {
        let mut seen = HashMap::new();
        let scope = (1, "Roda".to_owned());
        let mut note = |value, pause| note(&mut seen, &scope, "/FConta", value, pause);
        assert!(!note("nil", 1), "a primeira vez não é uma mudança");
        assert!(note("TConta($10)", 2));
        assert!(note("TConta($10)", 2), "desenhar de novo não apaga o destaque");
        assert!(!note("TConta($10)", 3));
    }
}
