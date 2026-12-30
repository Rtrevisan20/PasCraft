//! View: a janela que troca o nome de um formulário, do arquivo de uma unit ou do projeto.

use std::path::PathBuf;

use eframe::egui::{self, RichText};

use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    Form,
    /// O arquivo .pas, e a unit junto.
    Unit,
    /// O .lpi, o programa e o executável.
    Project,
}

pub struct Draft {
    target: Target,
    unit: PathBuf,
    old: String,
    pub name: String,
    /// O nome conferido por último. Conferir lê o projeto todo: só quando ele muda.
    checked: Option<(String, Option<String>)>,
}

#[derive(Default)]
pub struct PasCraftRenameView {
    /// None: a janela está fechada.
    pub draft: Option<Draft>,
    focus: bool,
}

impl PasCraftRenameView {
    pub fn open_unit(&mut self, unit: PathBuf) {
        let old = unit.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        self.draft = Some(Draft { target: Target::Unit, unit, name: old.clone(), old, checked: None });
        self.focus = true;
    }

    pub fn open_project(&mut self, file: PathBuf) {
        self.open_unit(file);
        self.draft.iter_mut().for_each(|draft| draft.target = Target::Project);
    }

    /// `name`: o nome já escrito no Inspetor, ou None para partir do atual.
    pub fn open_form(&mut self, workspace: &mut PasCraftWorkspace, unit: PathBuf, name: Option<String>) {
        let old = match workspace.form_of(&unit) {
            Ok(old) => old,
            Err(error) => {
                workspace.status = error;
                return;
            }
        };
        let name = name.unwrap_or_else(|| old.clone());
        self.draft = Some(Draft { target: Target::Form, unit, old, name, checked: None });
        self.focus = true;
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        workspace: &PasCraftWorkspace,
        commands: &mut Vec<Command>,
    ) {
        let Some(draft) = &mut self.draft else { return };
        let (mut open, mut done) = (true, false);
        let title = match draft.target {
            Target::Form => draft.old.clone(),
            Target::Project => format!("o projeto {}", draft.old),
            Target::Unit => draft.unit.file_name().unwrap_or_default().to_string_lossy().into(),
        };
        egui::Window::new(format!("Renomear {title}"))
            .id(egui::Id::unique("rename-form"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Nome novo");
                    let field = ui.text_edit_singleline(&mut draft.name);
                    if std::mem::take(&mut self.focus) {
                        field.request_focus();
                    }
                });
                // Quem escreve a extensão quer dizer a mesma coisa
                if draft.target == Target::Unit
                    && let Some(name) = draft.name.strip_suffix(".pas")
                {
                    draft.name = name.to_owned();
                }
                ui.add_space(4.0);
                let same = draft.name == draft.old;
                if draft.checked.as_ref().is_none_or(|(name, _)| *name != draft.name) {
                    let problem = match draft.target {
                        Target::Form => workspace.check_rename(&draft.unit, &draft.name).err(),
                        Target::Project => workspace.check_project_name(&draft.unit, &draft.name).err(),
                        Target::Unit => workspace.check_unit_name(&draft.unit, &draft.name).err(),
                    };
                    draft.checked = Some((draft.name.clone(), problem));
                }
                let problem = draft.checked.as_ref().and_then(|(_, problem)| problem.as_ref());
                let text = match problem {
                    Some(problem) => RichText::new(problem).color(theme::error()),
                    None => RichText::new(match draft.target {
                        Target::Form => format!(
                            "A classe passa a ser T{}. O nome muda no projeto todo, e os \
                             arquivos mudados são salvos.",
                            draft.name
                        ),
                        Target::Project => format!(
                            "O projeto, o programa e o executável passam a se chamar {}. A pasta \
                             não muda, e os arquivos abertos são salvos.",
                            draft.name
                        ),
                        Target::Unit => format!(
                            "O arquivo e a unit passam a se chamar {}. O nome muda no projeto \
                             todo, e os arquivos mudados são salvos.",
                            draft.name
                        ),
                    })
                    .color(theme::weak_text()),
                };
                ui.add(egui::Label::new(text).wrap());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let can = problem.is_none() && !same;
                    let rename = ui
                        .add_enabled_ui(can, |ui| primary_button(ui, "Renomear", false))
                        .inner
                        .clicked();
                    if can && (rename || ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                        let (unit, name) = (draft.unit.clone(), draft.name.clone());
                        commands.push(match draft.target {
                            Target::Form => Command::RenameForm { unit, name },
                            Target::Unit => Command::RenameUnit { unit, name },
                            Target::Project => Command::RenameProject { project: unit, name },
                        });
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
