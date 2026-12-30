//! View: a janela que acha em que unit está um nome e a põe no `uses`.

use std::sync::Arc;

use eframe::egui::{self, Align2, Key, Modifiers, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_unit_index::{Found, NameKind, UnitIndex};
use crate::model::pascraft_uses::{Section, has_sections, section_at, used};

const ROW: f32 = 24.0;
const LIMIT: usize = 300;

pub struct Draft {
    /// O arquivo que vai usar a unit: ele mesmo não entra na lista.
    path: std::path::PathBuf,
    query: String,
    section: Section,
    /// Falso em um programa, que tem um `uses` só.
    sections: bool,
    /// O que o código já usa.
    used: Vec<(String, Section)>,
    index: Arc<UnitIndex>,
    results: Vec<Found>,
    /// Há mais do que cabe na lista.
    full: bool,
    /// O que os resultados respondem.
    searched: Option<String>,
    selected: usize,
    scroll: bool,
    focus: bool,
}

#[derive(Default)]
pub struct PasCraftUnitFinderView {
    /// None: a janela está fechada.
    pub draft: Option<Draft>,
}

fn kind_color(kind: NameKind) -> egui::Color32 {
    match kind {
        NameKind::Type => theme::accent(),
        NameKind::Unit => theme::warning(),
        NameKind::Routine => theme::added(),
        NameKind::Const | NameKind::Var => theme::weak_text(),
    }
}

impl PasCraftUnitFinderView {
    /// Começa pelo que está selecionado ou pela palavra no cursor.
    pub fn open(&mut self, workspace: &mut PasCraftWorkspace) {
        if let Err(problem) = workspace.can_add_unit() {
            workspace.status = problem;
            return;
        }
        let Some(document) = workspace.document() else { return };
        let (buffer, code) = (&document.buffer, document.buffer.text());
        let cursor = buffer.cursor();
        let selected = buffer.selected_text();
        let query = if selected.is_empty() || selected.contains('\n') {
            buffer.lines()[cursor.line][buffer.word_at(cursor)].to_owned()
        } else {
            selected
        };
        let is_name = query.starts_with(|c: char| c.is_alphabetic() || c == '_');
        let offset = buffer.lines()[..cursor.line].iter().map(|l| l.len() + 1).sum::<usize>() + cursor.byte;
        self.draft = Some(Draft {
            path: document.path.clone(),
            query: if is_name { query.trim().to_owned() } else { String::new() },
            section: section_at(&code, offset),
            sections: has_sections(&code),
            used: used(&code),
            index: workspace.units.index(),
            results: Vec::new(),
            full: false,
            searched: None,
            selected: 0,
            scroll: false,
            focus: true,
        });
        workspace.refresh_units(true);
    }

    pub fn show(&mut self, ctx: &egui::Context, workspace: &PasCraftWorkspace, commands: &mut Vec<Command>) {
        let Some(draft) = &mut self.draft else { return };
        let index = workspace.units.index();
        if !Arc::ptr_eq(&index, &draft.index) {
            (draft.index, draft.searched) = (index, None);
        }
        let mut open = true;
        let mut chosen = None;
        let size = ctx.content_rect().size();
        let size = vec2((size.x - 60.0).min(640.0), (size.y - 120.0).min(420.0));
        egui::Window::new("Procurar unit")
            .id(egui::Id::unique("find-unit"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .fixed_size(size)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| chosen = draft.contents(ui, workspace));
        if let Some((unit, section)) = chosen {
            commands.push(Command::AddUnit { unit, section });
            open = false;
        }
        if !open {
            self.draft = None;
        }
    }
}

impl Draft {
    fn status(&self, unit: &str) -> Option<Section> {
        self.used.iter().find(|(name, _)| name.eq_ignore_ascii_case(unit)).map(|(_, section)| *section)
    }

    /// O que já vale nesta parte do código não precisa entrar de novo.
    fn is_here(&self, unit: &str, section: Section) -> bool {
        self.status(unit).is_some_and(|old| old == section || old == Section::Interface)
    }

    fn contents(&mut self, ui: &mut Ui, workspace: &PasCraftWorkspace) -> Option<(String, Section)> {
        // As teclas da lista, antes que o campo de texto as use
        let (mut step, mut enter, mut other) = (0, false, false);
        ui.input_mut(|i| {
            for (key, value) in
                [(Key::ArrowDown, 1), (Key::ArrowUp, -1), (Key::PageDown, 10), (Key::PageUp, -10)]
            {
                step += i.count_and_consume_key(Modifiers::NONE, key) as isize * value;
            }
            other = i.consume_key(Modifiers::SHIFT, Key::Enter);
            enter = i.consume_key(Modifiers::NONE, Key::Enter);
        });
        let field = egui::TextEdit::singleline(&mut self.query)
            .hint_text("Classe, rotina, constante ou unit")
            .desired_width(f32::INFINITY)
            .show(ui);
        if std::mem::take(&mut self.focus) {
            field.response.request_focus();
            let mut state = field.state;
            let all = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(self.query.chars().count()),
            );
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), field.response.response.id);
        }
        if self.searched.as_ref() != Some(&self.query) {
            self.results = self.index.search(&self.query, LIMIT);
            self.full = self.results.len() == LIMIT;
            self.results.retain(|found| found.path != self.path);
            if self.searched.is_some() {
                self.selected = 0;
                self.scroll = true;
            }
            self.searched = Some(self.query.clone());
        }
        if step != 0 {
            let last = self.results.len().saturating_sub(1);
            self.selected = self.selected.saturating_add_signed(step).min(last);
            self.scroll = true;
        }
        self.selected = self.selected.min(self.results.len().saturating_sub(1));
        ui.add_space(4.0);

        let footer = 58.0;
        let mut clicked = false;
        let list = vec2(ui.available_width(), ui.available_height() - footer);
        ui.allocate_ui(list, |ui| {
            ui.set_min_size(list);
            clicked = self.list(ui, workspace);
        });
        self.progress(ui, workspace);
        let result = self.results.get(self.selected).map(|f| f.unit.clone());
        let mut section = None;
        ui.horizontal(|ui| {
            if self.sections {
                ui.label("Pôr no uses da");
                for option in [Section::Interface, Section::Implementation] {
                    ui.selectable_value(&mut self.section, option, option.title());
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can = result.as_ref().is_some_and(|unit| !self.is_here(unit, self.section));
                let button = ui.add_enabled_ui(can, |ui| primary_button(ui, "Adicionar", false)).inner;
                let hint = if self.sections {
                    "Enter adiciona nesta parte; Shift+Enter, na outra"
                } else {
                    "Enter"
                };
                if button.on_hover_text(hint).clicked() || enter || clicked {
                    section = Some(self.section);
                } else if other && self.sections {
                    section = Some(self.section.other());
                }
            });
        });
        result.zip(section)
    }

    /// O que está acontecendo, ou por que não há nada na lista.
    fn progress(&self, ui: &mut Ui, workspace: &PasCraftWorkspace) {
        let text = if workspace.units.busy() {
            let (done, total) = workspace.units.progress();
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            if done < total { format!("Lendo as units: {done} de {total}...") } else { "Lendo as units...".into() }
        } else if self.query.trim().is_empty() {
            format!("{} units para procurar", self.index.units())
        } else if self.results.is_empty() {
            "Nada com este nome no projeto, nos pacotes dele nem no FPC.".into()
        } else if self.full {
            format!("Os {LIMIT} mais prováveis. Escreva mais para achar outros.")
        } else {
            let count = self.results.len();
            format!("{count} {}", if count == 1 { "resultado" } else { "resultados" })
        };
        ui.label(RichText::new(text).small().color(theme::weak_text()));
    }

    /// Verdadeiro se uma linha recebeu dois cliques.
    fn list(&mut self, ui: &mut Ui, workspace: &PasCraftWorkspace) -> bool {
        let mut double = false;
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut area = egui::ScrollArea::vertical().auto_shrink(false);
        if std::mem::take(&mut self.scroll) {
            // Só anda se a linha escolhida saiu da tela
            let height = ui.available_height();
            let top = self.selected as f32 * ROW;
            let now = ui.data(|d| d.get_temp::<f32>(egui::Id::unique("found units at"))).unwrap_or(0.0);
            if top < now {
                area = area.vertical_scroll_offset(top);
            } else if top + ROW > now + height {
                area = area.vertical_scroll_offset(top + ROW - height);
            }
        }
        let output = area.id_salt("found units").show_rows(ui, ROW, self.results.len(), |ui, rows| {
            for row in rows {
                let found = &self.results[row];
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                response.widget_info(|| {
                    let text = format!("{} {}", found.name, found.unit);
                    egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, row == self.selected, text)
                });
                let used = self.status(&found.unit).map(|section| match self.sections {
                    true => format!("já na {}", section.title()),
                    false => "já no uses".to_owned(),
                });
                paint(ui, rect, found, row == self.selected, response.hovered(), used);
                if response.clicked() {
                    self.selected = row;
                }
                double |= response.double_clicked();
                response.on_hover_text(found.path.display().to_string());
            }
        });
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("found units at"), output.state.clamped_offset().y));
        if self.results.is_empty() && self.index.is_empty() && workspace.units.busy() {
            ui.painter().text(
                output.inner_rect.center(),
                Align2::CENTER_CENTER,
                "Lendo as units pela primeira vez...",
                egui::TextStyle::Body.resolve(ui.style()),
                theme::weak_text(),
            );
        }
        double
    }
}

fn paint(ui: &Ui, rect: Rect, found: &Found, selected: bool, over: bool, used: Option<String>) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if selected {
        painter.rect_filled(rect, 4.0, theme::selected());
        let line = Stroke::new(1.0, theme::accent().gamma_multiply(0.6));
        painter.rect_stroke(rect, 4.0, line, StrokeKind::Inside);
    } else if over {
        painter.rect_filled(rect, 4.0, theme::raised());
    }
    let font = egui::TextStyle::Button.resolve(ui.style());
    let small = egui::TextStyle::Small.resolve(ui.style());
    let y = rect.center().y;
    // Da direita para a esquerda: de onde vem, a unit e o que ela é
    let color = if used.is_some() { theme::added() } else { theme::weak_text() };
    let origin = used.unwrap_or_else(|| found.origin.title().to_owned());
    painter.text(pos2(rect.right() - 8.0, y), Align2::RIGHT_CENTER, origin, small.clone(), color);
    let middle = rect.left() + rect.width() * 0.52;
    painter.text(pos2(middle, y), Align2::LEFT_CENTER, &found.unit, font.clone(), theme::text());
    painter.text(pos2(rect.left() + 8.0, y), Align2::LEFT_CENTER, found.kind.title(), small, kind_color(found.kind));
    let name = painter.with_clip_rect(Rect::from_min_max(rect.min, pos2(middle - 8.0, rect.max.y)).intersect(painter.clip_rect()));
    name.text(pos2(rect.left() + 74.0, y), Align2::LEFT_CENTER, &found.name, font, theme::text());
}
