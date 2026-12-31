//! View: a janela dos componentes que o projeto usa e não estão instalados.

use eframe::egui::{self, RichText};

use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};

#[derive(Default)]
pub struct PasCraftMissingView {
    pub open: bool,
    /// A pessoa pediu para remover, e falta confirmar.
    removing: bool,
}

/// O que ela escolheu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Choice {
    /// Abrir a janela dos pacotes.
    Install,
}

impl PasCraftMissingView {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        workspace: &PasCraftWorkspace,
        commands: &mut Vec<Command>,
    ) -> Option<Choice> {
        self.open &= !workspace.missing.is_empty();
        if !self.open {
            self.removing = false;
            return None;
        }
        let (mut open, mut done, mut choice) = (true, false, None);
        egui::Window::new("Componentes não instalados")
            .id(egui::Id::unique("missing-components"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                ui.label("O projeto usa componentes que não estão instalados. Sem eles, o formulário não abre.");
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for item in &workspace.missing {
                        ui.label(RichText::new(&item.class).strong());
                        for (unit, names) in &item.places {
                            let file = unit.file_name().unwrap_or_default().to_string_lossy();
                            let text = RichText::new(format!("{file}: {}", names.join(", "))).color(theme::weak_text());
                            ui.indent((&item.class, unit), |ui| ui.add(egui::Label::new(text).wrap()));
                        }
                    }
                });
                ui.add_space(6.0);
                if self.removing {
                    let text = "Eles saem dos formulários e do código, junto com o que está dentro deles. \
                                Os arquivos são salvos, e a versão de antes fica no Histórico de cada um.";
                    ui.colored_label(theme::warning(), text);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, "Remover", false).clicked() {
                            commands.push(Command::RemoveMissing);
                            done = true;
                        }
                        self.removing = !ui.button("Voltar").clicked();
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    if primary_button(ui, "Instalar...", false).clicked() {
                        choice = Some(Choice::Install);
                        done = true;
                    }
                    self.removing = ui.button("Remover do projeto...").clicked();
                    done |= ui.button("Cancelar").clicked();
                });
            });
        self.open = open && !done;
        choice
    }
}
