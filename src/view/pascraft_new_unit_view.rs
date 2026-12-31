//! View: a janela que cria uma unit ou um formulário no projeto.

use eframe::egui::{self, RichText};

use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_extension::Extension;
use crate::model::pascraft_project::{FormOrigin, LMX_FORM, NewForm, NewUnit, Project};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Unit,
    Form,
    /// Já começa com um formulário de origem escolhido.
    Inherited,
    DataModule,
}

#[derive(Default)]
pub struct PasCraftNewUnitView {
    /// O que está sendo preenchido. None: a janela está fechada.
    pub draft: Option<NewUnit>,
    /// De onde dá para herdar.
    origins: Vec<FormOrigin>,
    /// "Nenhum", com a classe de que um formulário novo herda neste projeto.
    plain: String,
    focus: bool,
}

impl PasCraftNewUnitView {
    pub fn open(&mut self, kind: Kind, workspace: &PasCraftWorkspace) {
        self.origins = workspace.form_parents();
        let lmx = workspace.project.as_ref().is_some_and(Project::is_lmx);
        self.plain = format!("Nenhum ({})", if lmx { LMX_FORM } else { "TForm" });
        self.draft = Some(match kind {
            Kind::DataModule => workspace.suggest_module(),
            _ => workspace.suggest_unit(kind != Kind::Unit),
        });
        self.focus = true;
        if kind == Kind::Inherited
            && let Some(form) = self.draft.as_mut().and_then(|d| d.form.as_mut())
        {
            form.origin = self.origins.first().cloned();
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        workspace: &PasCraftWorkspace,
        commands: &mut Vec<Command>,
    ) {
        let Some(draft) = &mut self.draft else { return };
        let title = match &draft.form {
            Some(form) if form.module => "Novo data module",
            Some(_) => "Novo formulário",
            None => "Nova unit",
        };
        let (mut open, mut done) = (true, false);
        egui::Window::new(title)
            .id(egui::Id::unique("new-unit"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Grid::new("new-unit-fields").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                    let mut first = None;
                    if let Some(NewForm { name, module, .. }) = &mut draft.form {
                        ui.label(if *module { "Nome do data module" } else { "Nome do formulário" });
                        first = Some(ui.text_edit_singleline(name));
                        ui.end_row();
                    }
                    if let Some(NewForm { origin, module: false, .. }) = &mut draft.form {
                        ui.label("Herdar de");
                        let text = origin.as_ref().map_or(self.plain.as_str(), |o| &o.class);
                        egui::ComboBox::from_id_salt("origin").selected_text(text).show_ui(ui, |ui| {
                            ui.selectable_value(origin, None, &self.plain);
                            for item in &self.origins {
                                let text = format!("{} ({})", item.class, item.unit);
                                ui.selectable_value(origin, Some(item.clone()), text);
                            }
                        });
                        ui.end_row();
                    }
                    ui.label("Nome da unit");
                    let unit = ui.text_edit_singleline(&mut draft.unit);
                    ui.end_row();
                    if std::mem::take(&mut self.focus) {
                        first.unwrap_or(unit).request_focus();
                    }
                });
                if let Some(form) = &mut draft.form {
                    ui.checkbox(&mut form.auto_create, "Criar ao iniciar o programa");
                }
                ui.add_space(4.0);
                let problem = workspace.check_new_unit(draft).err();
                let text = match &problem {
                    Some(problem) => RichText::new(problem).color(theme::error()),
                    None => {
                        let file = match workspace.extension() {
                            Some(Extension::Package(_)) if draft.form.is_none() => {
                                format!("Arquivo: {}, no pacote", draft.file_name("pas"))
                            }
                            _ => format!("Arquivo: {}, na pasta do projeto", draft.file_name("pas")),
                        };
                        RichText::new(file).color(theme::weak_text())
                    }
                };
                ui.add(egui::Label::new(text).wrap());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let create = ui
                        .add_enabled_ui(problem.is_none(), |ui| primary_button(ui, "Criar", false))
                        .inner
                        .clicked();
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if problem.is_none() && (create || enter) {
                        commands.push(Command::NewUnit(draft.clone()));
                        done = true;
                    }
                    done |= ui.button("Cancelar").clicked();
                });
            });
        if done || !open {
            self.draft = None;
        }
    }
}
