//! View: a janela das pastas onde o compilador procura units, do projeto e de todos eles.

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText, Ui};

use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_project_list::source_folders;

const PAGES: [(&str, &str); 3] = [
    ("Units do projeto", "Ficam no .lpi, como no Lazarus. O Boss também escreve aqui."),
    ("Includes do projeto", "Onde procurar os arquivos .inc. Ficam no .lpi."),
    (
        "Todos os projetos",
        "O Library Path do Delphi: vale para tudo o que você abrir neste computador. O Lazarus \
         não lê esta lista.",
    ),
];
const LIBRARY: usize = 2;

pub struct Draft {
    pub page: usize,
    /// As pastas de cada página, como estão escritas.
    pub lists: [Vec<String>; 3],
    /// Há um .lpi para guardar as do projeto.
    has_project: bool,
}

#[derive(Default)]
pub struct PasCraftPathsView {
    pub draft: Option<Draft>,
}

fn split(list: &str) -> Vec<String> {
    list.split(';').map(str::trim).filter(|p| !p.is_empty()).map(str::to_owned).collect()
}

impl PasCraftPathsView {
    pub fn open(&mut self, workspace: &PasCraftWorkspace) {
        let project = workspace.search_paths();
        let library = &workspace.options.options.library;
        let has_project = project.is_some();
        let [units, includes] = project.unwrap_or_default();
        self.draft = Some(Draft {
            page: if has_project { 0 } else { LIBRARY },
            lists: [
                split(&units),
                split(&includes),
                library.iter().map(|p| p.display().to_string()).collect(),
            ],
            has_project,
        });
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        workspace: &PasCraftWorkspace,
        commands: &mut Vec<Command>,
    ) {
        let Some(draft) = &mut self.draft else { return };
        let (mut open, mut done) = (true, false);
        egui::Window::new("Pastas de busca")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(560.0);
                ui.horizontal(|ui| {
                    for (page, (name, _)) in PAGES.iter().enumerate() {
                        let enabled = page == LIBRARY || draft.has_project;
                        ui.add_enabled_ui(enabled, |ui| {
                            ui.selectable_value(&mut draft.page, page, *name)
                                .on_disabled_hover_text("Abra um projeto com .lpi");
                        });
                    }
                });
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(PAGES[draft.page].1).color(theme::weak_text())).wrap());
                ui.add_space(6.0);
                draft.list(ui, workspace);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "Salvar pastas", false).clicked() {
                        commands.push(draft.command());
                        done = true;
                    }
                    done |= ui.button("Cancelar").clicked();
                    done |= ui.input(|i| i.key_pressed(egui::Key::Escape));
                });
            });
        if done || !open {
            self.draft = None;
        }
    }
}

impl Draft {
    fn command(&self) -> Command {
        let list = |page: usize| -> Vec<String> {
            self.lists[page].iter().flat_map(|line| split(line)).collect()
        };
        Command::SetPaths {
            project: self.has_project.then(|| [list(0).join(";"), list(1).join(";")]),
            library: list(LIBRARY).into_iter().map(PathBuf::from).collect(),
        }
    }

    fn list(&mut self, ui: &mut Ui, workspace: &PasCraftWorkspace) {
        let page = self.page;
        let list = &mut self.lists[page];
        let mut removed = None;
        egui::ScrollArea::vertical().id_salt(("paths", page)).max_height(260.0).min_scrolled_height(260.0).show(ui, |ui| {
            ui.set_min_height(120.0);
            if list.is_empty() {
                ui.label(RichText::new("Nenhuma pasta.").color(theme::weak_text()));
            }
            for (index, path) in list.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    // Uma macro como $(ProjOutDir) só tem valor na hora de compilar
                    let base = workspace.project.as_ref().filter(|_| page != LIBRARY);
                    let base = base.map_or(Path::new(""), |p| p.folder());
                    let missing = !path.contains("$(") && !base.join(&*path).is_dir();
                    let mut edit = egui::TextEdit::singleline(path).desired_width(510.0);
                    if missing {
                        edit = edit.text_color(theme::error());
                    }
                    let field = ui.add(edit);
                    if missing {
                        field.on_hover_text("Esta pasta não existe");
                    }
                    if ui.small_button("✕").on_hover_text("Tirar da lista").clicked() {
                        removed = Some(index);
                    }
                });
            }
        });
        if let Some(index) = removed {
            list.remove(index);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let one = ui.button("Adicionar pasta...").clicked();
            let hint = "Adiciona também cada pasta de dentro que tenha código";
            let all = ui.button("Adicionar com subpastas...").on_hover_text(hint).clicked();
            if (one || all) && let Some(folder) = rfd::FileDialog::new().pick_folder() {
                let folders = if all { source_folders(&folder) } else { vec![folder] };
                for folder in folders {
                    let text = match page {
                        LIBRARY => folder.display().to_string(),
                        _ => workspace.path_in_project(&folder),
                    };
                    if !list.iter().any(|old| old.eq_ignore_ascii_case(&text)) {
                        list.push(text);
                    }
                }
            }
        });
    }
}
