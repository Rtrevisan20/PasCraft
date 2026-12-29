//! View: uma lista de pastas onde o compilador procura units.

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText, Ui};

use super::pascraft_theme as theme;
use crate::model::pascraft_project_list::source_folders;

/// `base`: de onde partem os caminhos relativos. `write`: como escrever uma pasta escolhida.
pub fn path_list(
    ui: &mut Ui,
    list: &mut Vec<String>,
    base: &Path,
    height: f32,
    write: impl Fn(PathBuf) -> String,
) {
    let mut removed = None;
    let id = ui.scope_id().with("paths");
    egui::ScrollArea::vertical().id_salt(id).max_height(height).min_scrolled_height(height).show(ui, |ui| {
        ui.set_min_height(height.min(90.0));
        if list.is_empty() {
            ui.label(RichText::new("Nenhuma pasta.").color(theme::weak_text()));
        }
        for (index, path) in list.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                // Uma macro como $(ProjOutDir) só tem valor na hora de compilar
                let missing = !path.contains("$(") && !base.join(&*path).is_dir();
                let width = ui.available_width() - 40.0;
                let mut edit = egui::TextEdit::singleline(path).desired_width(width);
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
            for text in folders.into_iter().map(write) {
                if !list.iter().any(|old| old.eq_ignore_ascii_case(&text)) {
                    list.push(text);
                }
            }
        }
    });
}
