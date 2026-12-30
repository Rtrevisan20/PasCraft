//! View: o que se faz com o texto pelo mouse. Vale no menu Editar e no botão direito do editor.

use eframe::egui::{self, Ui};

use crate::controller::pascraft_workspace::Command;
use crate::model::pascraft_missing::Fix;
use crate::model::pascraft_shortcuts::{Shortcut, Shortcuts};
use crate::model::pascraft_text::TextBuffer;

/// Os comandos sobre a seleção. Verdadeiro: um foi usado, e o editor precisa do foco.
pub fn text_items(ui: &mut Ui, buffer: &mut TextBuffer) -> bool {
    let selected = buffer.selection().is_some();
    let lines = buffer.selection().is_some_and(|(from, to)| from.line < to.line);
    let item = |ui: &mut Ui, text: &str, key: &str, enabled: bool| {
        let clicked = ui.add_enabled(enabled, egui::Button::new(text).shortcut_text(key)).clicked();
        if clicked {
            ui.close();
        }
        clicked
    };
    let mut used = false;
    if item(ui, "Recortar", "Ctrl+X", selected && !buffer.read_only) {
        copy(ui, buffer);
        buffer.insert("");
        used = true;
    }
    if item(ui, "Copiar", "Ctrl+C", selected) {
        copy(ui, buffer);
        used = true;
    }
    if item(ui, "Colar", "Ctrl+V", !buffer.read_only) {
        // O texto chega no próximo quadro, como se fosse a tecla
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
        used = true;
    }
    if item(ui, "Selecionar tudo", "Ctrl+A", true) {
        buffer.select_all();
        used = true;
    }
    ui.separator();
    if item(ui, "Ordenar linhas", "", lines && !buffer.read_only) {
        buffer.sort_lines();
        used = true;
    }
    if item(ui, "Alinhar atribuições", "", lines && !buffer.read_only) {
        buffer.align_assignments();
        used = true;
    }
    used
}

pub fn copy(ui: &Ui, buffer: &TextBuffer) {
    if buffer.selection().is_some() {
        ui.ctx().copy_text(buffer.selected_text().replace('\n', "\r\n"));
    }
}

/// Um botão para cada unit que resolve o erro.
pub fn missing(ui: &mut Ui, fix: &Fix) -> Option<Command> {
    let mut chosen = None;
    for (at, unit) in fix.units.iter().enumerate() {
        let text = if at == 0 { format!("Pôr {unit} no uses") } else { format!("ou {unit}") };
        let hint = format!("A unit {unit} tem {}", fix.name);
        if ui.button(text).on_hover_text(hint).clicked() {
            let Some(file) = fix.message.file.clone() else { continue };
            let (line, column) = (fix.message.line, fix.message.column);
            chosen = Some(Command::AddMissing { file, unit: unit.clone(), section: fix.section, line, column });
        }
    }
    chosen
}

/// O que fazer com as units não usadas. `unit`: a que está no cursor. `count`: quantas podem sair juntas.
pub fn unused(ui: &mut Ui, unit: Option<&str>, count: usize) -> Option<Command> {
    let mut items = Vec::new();
    if let Some(unit) = unit {
        items.push((format!("Tirar {unit} do uses"), Command::RemoveUnused(Some(unit.to_owned()))));
        if count > 1 {
            items.push((format!("Tirar as {count} units não usadas"), Command::RemoveUnused(None)));
        }
        items.push((format!("Não avisar mais sobre {unit}"), Command::IgnoreUnused(unit.to_owned())));
    }
    let mut chosen = None;
    for (text, command) in items {
        if ui.button(text).clicked() {
            chosen = Some(command);
            ui.close();
        }
    }
    if unit.is_some() {
        ui.separator();
    }
    chosen
}

/// O menu do botão direito. Devolve o atalho escolhido; o segundo valor: o texto foi usado.
pub fn context(ui: &mut Ui, buffer: &mut TextBuffer, shortcuts: &Shortcuts) -> (Option<Shortcut>, bool) {
    let mut chosen = None;
    let used = text_items(ui, buffer);
    for group in [
        &[
            (Shortcut::Find, "Procurar..."),
            (Shortcut::Replace, "Substituir..."),
            (Shortcut::FindInProject, "Procurar no projeto..."),
        ][..],
        &[
            (Shortcut::Declaration, "Ir para a declaração"),
            (Shortcut::Counterpart, "Ir entre a declaração e o corpo"),
            (Shortcut::FindUnit, "Procurar unit..."),
            (Shortcut::OrganizeUses, "Organizar o uses"),
        ],
    ] {
        ui.separator();
        for (shortcut, text) in group {
            let button = egui::Button::new(*text).shortcut_text(shortcuts.label(*shortcut));
            if ui.add(button).clicked() {
                chosen = Some(*shortcut);
                ui.close();
            }
        }
    }
    (chosen, used)
}
