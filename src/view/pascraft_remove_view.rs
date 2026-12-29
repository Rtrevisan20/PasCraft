//! View: a pergunta antes de tirar uma unit do projeto.

use std::path::PathBuf;

use eframe::egui::{self, RichText};

use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};

pub struct Draft {
    unit: PathBuf,
    /// Quem ainda cita a unit no "uses".
    users: Vec<String>,
    pub delete: bool,
}

#[derive(Default)]
pub struct PasCraftRemoveView {
    /// None: a janela está fechada.
    pub draft: Option<Draft>,
}

impl PasCraftRemoveView {
    pub fn open(&mut self, workspace: &PasCraftWorkspace, unit: PathBuf) {
        self.draft = Some(Draft { users: workspace.users_of(&unit), unit, delete: false });
    }

    pub fn show(&mut self, ctx: &egui::Context, commands: &mut Vec<Command>) {
        let Some(draft) = &mut self.draft else { return };
        let (mut open, mut done) = (true, false);
        let name = draft.unit.file_name().unwrap_or_default().to_string_lossy().into_owned();
        egui::Window::new(format!("Remover {name}"))
            .id(egui::Id::unique("remove-unit"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label("Ela sai do programa principal e fecha no editor.");
                if !draft.users.is_empty() {
                    let text = format!(
                        "Ainda é usada em {}. A compilação vai dar erro até você tirá-la do \"uses\".",
                        draft.users.join(", ")
                    );
                    ui.label(RichText::new(text).color(theme::error()));
                }
                ui.add_space(4.0);
                ui.checkbox(&mut draft.delete, "Apagar também os arquivos (vão para a Lixeira)");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "Remover", false).clicked() {
                        let unit = draft.unit.clone();
                        commands.push(match draft.delete {
                            true => Command::DeleteUnit(unit),
                            false => Command::RemoveUnit(unit),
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
