//! View: o que se faz com o texto pelo mouse. Vale no menu Editar e no botão direito do editor.

use eframe::egui::{self, Ui};

use crate::controller::pascraft_workspace::Command;
use crate::model::pascraft_missing::{Fix, Remedy};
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
    ui.separator();
    used | bookmarks(ui, buffer)
}

/// Os bookmarks do arquivo, pelo número. Verdadeiro: um foi usado.
fn bookmarks(ui: &mut Ui, buffer: &mut TextBuffer) -> bool {
    let mut used = false;
    let text = |number: u8, line: Option<usize>| match line {
        Some(line) => format!("Bookmark {number}  (linha {})", line + 1),
        None => format!("Bookmark {number}"),
    };
    let line_of = |buffer: &TextBuffer, number| buffer.bookmarks.iter().find(|(n, _)| *n == number).map(|b| b.1);
    ui.menu_button("Pôr ou tirar um bookmark", |ui| {
        for number in 0..10 {
            let line = line_of(buffer, number);
            let button = egui::Button::selectable(line.is_some(), text(number, line));
            if ui.add(button.shortcut_text(format!("Ctrl+K+{number}"))).clicked() {
                buffer.toggle_bookmark(number);
                used = true;
                ui.close();
            }
        }
    });
    let some = !buffer.bookmarks.is_empty();
    ui.add_enabled_ui(some, |ui| {
        ui.menu_button("Ir para o bookmark", |ui| {
            for number in 0..10 {
                let Some(line) = line_of(buffer, number) else { continue };
                let button = egui::Button::new(text(number, Some(line))).shortcut_text(format!("Ctrl+{number}"));
                if ui.add(button).clicked() {
                    used = buffer.go_to_bookmark(number);
                    ui.close();
                }
            }
        });
        if ui.button("Limpar os bookmarks").clicked() {
            buffer.bookmarks.clear();
            used = true;
            ui.close();
        }
    });
    used
}

pub fn copy(ui: &Ui, buffer: &TextBuffer) {
    if buffer.selection().is_some() {
        ui.ctx().copy_text(buffer.selected_text().replace('\n', "\r\n"));
    }
}

/// O que cada botão de um erro diz, a explicação e o que ele faz.
pub fn missing_items(fix: &Fix) -> Vec<(String, String, Command)> {
    let Some(file) = &fix.message.file else { return Vec::new() };
    let (units, section) = match &fix.remedy {
        Remedy::Units { units, section } => (units, *section),
        Remedy::Component(component) => {
            let (component, field) = (component.clone(), fix.name.clone());
            let text = format!("Chamar {component} de {field}");
            let hint = format!("Troca no formulário o nome de {component} para {field}. O código não muda");
            return vec![(text, hint, Command::RenameComponent { file: file.clone(), component, field })];
        }
    };
    let item = |(at, unit): (usize, &String)| {
        let text = if at == 0 { format!("Pôr {unit} no uses") } else { format!("ou {unit}") };
        let command = Command::AddMissing {
            file: file.clone(),
            unit: unit.clone(),
            section,
            line: fix.message.line,
            column: fix.message.column,
        };
        (text, format!("A unit {unit} tem {}", fix.name), command)
    };
    units.iter().enumerate().map(item).collect()
}

pub fn missing(ui: &mut Ui, fix: &Fix) -> Option<Command> {
    let mut chosen = None;
    for (text, hint, command) in missing_items(fix) {
        if ui.button(text).on_hover_text(hint).clicked() {
            chosen = Some(command);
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
            (Shortcut::UseUnit, "Usar unit do projeto..."),
            (Shortcut::OrganizeUses, "Organizar o uses"),
            (Shortcut::Comment, "Comentar ou descomentar"),
            (Shortcut::Template, "Inserir um template..."),
            (Shortcut::Format, "Formatar o código..."),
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
