//! View: a janela que põe no `uses` uma unit deste projeto, como o Use Unit do Delphi.

use eframe::egui::{self, Align2, Key, Modifiers, RichText, ScrollArea, Ui, vec2};

use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_uses::{Section, has_sections, used};

pub struct Draft {
    query: String,
    /// O nome e a pasta das que o arquivo ainda não usa.
    units: Vec<(String, String)>,
    /// Falso em um programa, que tem um `uses` só.
    sections: bool,
    chosen: Vec<String>,
    focus: bool,
    scroll: bool,
}

pub struct PasCraftUseUnitView {
    /// None: a janela está fechada.
    pub draft: Option<Draft>,
    /// Continua na última escolha.
    pub section: Section,
}

impl Default for PasCraftUseUnitView {
    fn default() -> Self {
        Self { draft: None, section: Section::Interface }
    }
}

impl PasCraftUseUnitView {
    pub fn open(&mut self, workspace: &mut PasCraftWorkspace) {
        if let Err(problem) = workspace.can_add_unit() {
            workspace.status = problem;
            return;
        }
        let Some(document) = workspace.document().filter(|_| workspace.project.is_some()) else {
            workspace.status = "Abra um projeto para usar as units dele.".into();
            return;
        };
        let code = document.buffer.text();
        let hidden = used(&code);
        let units = workspace.project_units().into_iter().filter_map(|(name, path)| {
            let folder = path.parent()?.display().to_string();
            let is_used = hidden.iter().any(|(h, _)| h.eq_ignore_ascii_case(&name));
            (!is_used && path != document.path).then_some((name, folder))
        });
        let mut units: Vec<_> = units.collect();
        units.sort_by_key(|(name, _)| name.to_lowercase());
        let sections = has_sections(&code);
        self.draft = Some(Draft {
            chosen: units.first().map(|(name, _)| name.clone()).into_iter().collect(),
            query: String::new(),
            units,
            sections,
            focus: true,
            scroll: false,
        });
    }

    pub fn show(&mut self, ctx: &egui::Context, commands: &mut Vec<Command>) {
        let Some(draft) = &mut self.draft else { return };
        let section = &mut self.section;
        let (mut open, mut done) = (true, false);
        let size = ctx.content_rect().size();
        let size = vec2((size.x - 60.0).min(520.0), (size.y - 120.0).min(380.0));
        egui::Window::new("Usar unit do projeto")
            .id(egui::Id::unique("use-unit"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .fixed_size(size)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let mut accept = draft.list(ui);
                ui.horizontal(|ui| {
                    if draft.sections {
                        ui.label("Pôr no uses da");
                        for option in [Section::Interface, Section::Implementation] {
                            ui.radio_value(section, option, option.title());
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        done |= ui.button("Cancelar").clicked();
                        let can = !draft.chosen.is_empty();
                        let button = ui.add_enabled_ui(can, |ui| primary_button(ui, "Adicionar", false));
                        accept |= button.inner.clicked();
                    });
                });
                if accept && !draft.chosen.is_empty() {
                    done = true;
                    let section = if draft.sections { *section } else { Section::Interface };
                    let add = |unit: String| Command::AddUnit { unit, section };
                    commands.extend(draft.chosen.drain(..).map(add));
                }
            });
        if done || !open {
            self.draft = None;
        }
    }
}

impl Draft {
    /// Verdadeiro se a pessoa confirmou com Enter ou dois cliques.
    fn list(&mut self, ui: &mut Ui) -> bool {
        // As teclas da lista, antes que o campo de texto as use
        let (step, enter) = ui.input_mut(|i| {
            let mut count = |key| i.count_and_consume_key(Modifiers::NONE, key) as isize;
            let step = count(Key::ArrowDown) - count(Key::ArrowUp);
            (step + 10 * (count(Key::PageDown) - count(Key::PageUp)), count(Key::Enter) > 0)
        });
        let field = egui::TextEdit::singleline(&mut self.query)
            .hint_text("Procurar")
            .desired_width(f32::INFINITY);
        let field = ui.add(field);
        if std::mem::take(&mut self.focus) {
            field.request_focus();
        }
        let query = self.query.to_lowercase();
        let found = |name: &str| query.split_whitespace().all(|w| name.to_lowercase().contains(w));
        let rows: Vec<&(String, String)> = self.units.iter().filter(|(name, _)| found(name)).collect();
        if field.changed() {
            self.chosen = rows.first().map(|(name, _)| name.clone()).into_iter().collect();
            self.scroll = true;
        }
        if step != 0 && !rows.is_empty() {
            let last = self.chosen.last();
            let at = rows.iter().position(|(name, _)| Some(name) == last).unwrap_or(0);
            self.chosen = vec![rows[at.saturating_add_signed(step).min(rows.len() - 1)].0.clone()];
            self.scroll = true;
        }
        ui.add_space(4.0);
        let mut double = false;
        let height = ui.available_height() - 34.0;
        ScrollArea::vertical().auto_shrink(false).max_height(height).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (name, folder) in &rows {
                let on = self.chosen.contains(name);
                let mut text = egui::text::LayoutJob::default();
                let font = egui::TextStyle::Button.resolve(ui.style());
                let small = egui::TextStyle::Small.resolve(ui.style());
                text.append(name, 0.0, egui::TextFormat::simple(font, theme::text()));
                text.append(folder, 10.0, egui::TextFormat::simple(small, theme::weak_text()));
                let row = egui::Button::selectable(on, text).truncate().min_size(vec2(ui.available_width(), 0.0));
                let row = ui.add(row);
                if on && self.scroll {
                    row.scroll_to_me(None);
                }
                if row.double_clicked() {
                    self.chosen = vec![name.clone()];
                    double = true;
                } else if row.clicked() {
                    // Com Ctrl, várias de uma vez
                    if !ui.input(|i| i.modifiers.command) {
                        self.chosen = vec![name.clone()];
                    } else if on {
                        self.chosen.retain(|c| c != name);
                    } else {
                        self.chosen.push(name.clone());
                    }
                }
            }
            if rows.is_empty() {
                let text = if self.units.is_empty() {
                    "Este arquivo já usa todas as units do projeto."
                } else {
                    "Nenhuma unit do projeto tem este nome."
                };
                ui.label(RichText::new(text).color(theme::weak_text()));
            }
        });
        self.scroll = false;
        ui.add_space(4.0);
        enter || double
    }
}
