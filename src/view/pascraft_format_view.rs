//! View: a pergunta antes de formatar o código.

use eframe::egui::{self, Key, Modifiers, RichText};

use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace, selected_lines};

#[derive(Default)]
pub struct PasCraftFormatView {
    /// O arquivo, e se é só o trecho selecionado. None: a janela está fechada.
    pub draft: Option<(String, bool)>,
}

impl PasCraftFormatView {
    /// Formata, ou abre a pergunta antes.
    pub fn open(&mut self, workspace: &PasCraftWorkspace, commands: &mut Vec<Command>) {
        match workspace.document() {
            Some(document) if workspace.options.options.format.ask && workspace.can_format().is_ok() => {
                let path = document.path.display().to_string();
                self.draft = Some((path, selected_lines(&document.buffer).is_some()));
            }
            _ => commands.push(Command::Format),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, ask: &mut bool, commands: &mut Vec<Command>) {
        let Some((path, part)) = &self.draft else { return };
        let (mut open, mut done) = (true, false);
        egui::Window::new("Formatar o código")
            .id(egui::Id::unique("format-code"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.label(if *part { "Formatar as linhas selecionadas deste arquivo?" } else { "Formatar este arquivo?" });
                ui.add(egui::Label::new(RichText::new(path).color(theme::weak_text())).wrap());
                ui.add_space(8.0);
                let mut never = !*ask;
                ui.checkbox(&mut never, "Não perguntar de novo");
                *ask = !never;
                let help = "Como o código fica e esta pergunta são mudados em Opções da IDE > Formatação.";
                ui.label(RichText::new(help).small().color(theme::weak_text()));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                    if primary_button(ui, "Sim", false).clicked() || enter {
                        commands.push(Command::Format);
                        done = true;
                    }
                    done |= ui.button("Não").clicked();
                });
            });
        if done || !open {
            self.draft = None;
        }
    }
}
