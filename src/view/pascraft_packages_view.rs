//! View: a janela que instala e remove pacotes de componentes e plugins.

use std::path::PathBuf;

use eframe::egui::{self, RichText, Ui};

use super::pascraft_theme as theme;
use crate::controller::pascraft_package_manager::PasCraftPackageManager;
use crate::controller::pascraft_plugin_manager::{PasCraftPluginManager, PluginState};
use crate::controller::pascraft_workspace::Command;
use crate::model::pascraft_packages::PackageInfo;

#[derive(Default)]
pub struct PasCraftPackagesView {
    pub open: bool,
    /// A aba dos plugins, em vez da dos pacotes.
    pub plugins: bool,
    filter: String,
}

fn row(ui: &mut Ui, package: &PackageInfo, button: &str, enabled: bool) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            clicked = ui.add_enabled(enabled, egui::Button::new(button)).clicked();
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.strong(&package.name).on_hover_text(package.file.display().to_string());
                let about = if package.description.is_empty() {
                    &package.author
                } else {
                    &package.description
                };
                if !about.is_empty() {
                    let text = RichText::new(about).small().color(theme::weak_text());
                    ui.add(egui::Label::new(text).truncate()).on_hover_text(about);
                }
            });
        });
    });
    ui.separator();
    clicked
}

fn show_plugins(ui: &mut Ui, manager: &PasCraftPluginManager, commands: &mut Vec<Command>) {
    if ui.button("Instalar plugin...").clicked() {
        let file: Option<PathBuf> =
            rfd::FileDialog::new().add_filter("plugin.json", &["json"]).pick_file();
        commands.extend(file.map(Command::InstallPlugin));
    }
    ui.add_space(4.0);
    let help = "Um plugin é um programa com acesso aos seus arquivos. Instale só os de quem você confia.";
    ui.label(RichText::new(help).color(theme::weak_text()));
    ui.separator();
    let height = ui.available_height() - 34.0;
    egui::ScrollArea::vertical().auto_shrink(false).max_height(height).show(ui, |ui| {
        if manager.plugins.is_empty() {
            ui.label(RichText::new("Nenhum plugin instalado.").color(theme::weak_text()));
        }
        for plugin in &manager.plugins {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    if ui.button("Remover").clicked() {
                        commands.push(Command::RemovePlugin(plugin.file.clone()));
                    }
                    let restart = ui.button("Reiniciar");
                    if restart.on_hover_text("Compila de novo, se o código mudou").clicked() {
                        commands.push(Command::RestartPlugin(plugin.file.clone()));
                    }
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        let name = ui.strong(&plugin.manifest.name);
                        name.on_hover_text(plugin.file.display().to_string());
                        let about = RichText::new(&plugin.manifest.description).small();
                        ui.add(egui::Label::new(about.color(theme::weak_text())).truncate());
                        match &plugin.state {
                            PluginState::Starting => {
                                ui.label("Abrindo...");
                            }
                            PluginState::Running => {}
                            PluginState::Stopped(reason) => {
                                ui.colored_label(theme::error(), reason);
                            }
                        }
                    });
                });
            });
            ui.separator();
        }
    });
}

impl PasCraftPackagesView {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        manager: &mut PasCraftPackageManager,
        plugins: &PasCraftPluginManager,
        commands: &mut Vec<Command>,
    ) {
        if !self.open {
            return;
        }
        let response = egui::Modal::new(egui::Id::unique("packages")).show(ctx, |ui| {
            ui.set_width(620.0);
            ui.set_height(480.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.plugins, false, RichText::new("Componentes").heading());
                ui.selectable_value(&mut self.plugins, true, RichText::new("Plugins").heading());
            });
            ui.add_space(6.0);
            if self.plugins {
                show_plugins(ui, plugins, commands);
            } else {
                self.show_packages(ui, manager, commands);
            }
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.button("Fechar").clicked()
            })
            .inner
        });
        if response.inner || response.should_close() {
            self.open = false;
        }
    }

    fn show_packages(
        &mut self,
        ui: &mut Ui,
        manager: &mut PasCraftPackageManager,
        commands: &mut Vec<Command>,
    ) {
        let working = manager.working().map(str::to_owned);
        let free = working.is_none();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Procurar")
                    .desired_width(300.0),
            );
            let other = ui.add_enabled(free, egui::Button::new("Instalar outro .lpk..."));
            if other.clicked() {
                let file: Option<PathBuf> = rfd::FileDialog::new()
                    .add_filter("Pacote do Lazarus", &["lpk"])
                    .pick_file();
                commands.extend(file.map(Command::InstallPackage));
            }
        });
        ui.add_space(4.0);
        match (&working, &manager.result) {
            (Some(name), _) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Compilando o designer com {name}..."));
                });
            }
            (None, Some(Ok(text))) => {
                ui.colored_label(theme::accent(), text);
            }
            (None, Some(Err(text))) => {
                egui::ScrollArea::vertical().id_salt("error").max_height(90.0).show(ui, |ui| {
                    ui.colored_label(theme::error(), text);
                });
            }
            (None, None) => {
                let help = "Os componentes instalados aparecem na paleta de todos os projetos.";
                ui.label(RichText::new(help).color(theme::weak_text()));
            }
        }
        ui.separator();

        let filter = self.filter.trim().to_lowercase();
        let shown = |p: &&PackageInfo| {
            p.name.to_lowercase().contains(&filter)
                || p.description.to_lowercase().contains(&filter)
        };
        let height = ui.available_height() - 34.0;
        egui::ScrollArea::vertical().auto_shrink(false).max_height(height).show(ui, |ui| {
            let installed = manager.installed().to_vec();
            if !installed.is_empty() {
                ui.label(RichText::new("Instalados").color(theme::accent()));
                ui.separator();
            }
            for package in installed.iter().filter(shown) {
                if row(ui, package, "Remover", free) {
                    commands.push(Command::UninstallPackage(package.name.clone()));
                }
            }
            ui.label(RichText::new("Disponíveis no Lazarus").color(theme::accent()));
            ui.separator();
            for package in manager.available().iter().filter(shown) {
                let here = installed.iter().any(|p| p.name.eq_ignore_ascii_case(&package.name));
                if !here && row(ui, package, "Instalar", free) {
                    commands.push(Command::InstallPackage(package.file.clone()));
                }
            }
        });
    }
}
