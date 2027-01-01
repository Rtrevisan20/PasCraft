//! View: o painel de mensagens. Um clique leva ao código; Ctrl, Shift ou arrastar selecionam
//! várias, para copiar.

use std::collections::BTreeMap;

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Rangef, Response, RichText, Sense, Ui};

use super::pascraft_edit_menu::missing;
use super::pascraft_theme as theme;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_messages::Message;

#[derive(Default)]
pub struct PasCraftMessagesView {
    /// A posição e o texto: outra compilação troca as mensagens, e a seleção não vale para elas.
    selected: BTreeMap<usize, String>,
    /// De onde parte a seleção com Shift ou arrastando.
    anchor: usize,
    dragging: bool,
}

fn list_id() -> egui::Id {
    egui::Id::unique("mensagens")
}

/// Como aparece na lista e como é copiada.
fn line(message: &Message) -> String {
    let place = message.file.as_ref().map(|file| {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        format!("{name}({},{}) ", message.line, message.column)
    });
    format!("{}{}", place.unwrap_or_default(), message.text)
}

impl PasCraftMessagesView {
    /// As teclas da lista, antes que virem atalhos da IDE.
    pub fn take_keys(&mut self, ctx: &egui::Context, messages: &[Message]) {
        if !ctx.memory(|m| m.has_focus(list_id())) {
            return;
        }
        let (all, copy) = ctx.input_mut(|i| {
            let before = i.events.len();
            i.events.retain(|event| !matches!(event, Event::Copy));
            let copy = i.events.len() < before;
            (i.consume_key(Modifiers::COMMAND, Key::A), copy)
        });
        if all {
            self.select(messages, 0, messages.len().saturating_sub(1));
        }
        if copy {
            self.copy(ctx);
        }
    }

    fn select(&mut self, messages: &[Message], from: usize, to: usize) {
        let range = from.min(to)..=from.max(to);
        self.selected = range.filter_map(|i| Some((i, line(messages.get(i)?)))).collect();
    }

    fn copy(&self, ctx: &egui::Context) {
        if !self.selected.is_empty() {
            let lines: Vec<&str> = self.selected.values().map(String::as_str).collect();
            ctx.copy_text(lines.join("\r\n"));
        }
    }

    pub fn show(&mut self, ui: &mut Ui, workspace: &PasCraftWorkspace, commands: &mut Vec<Command>) {
        let messages = &workspace.messages;
        self.selected.retain(|index, text| messages.get(*index).is_some_and(|m| line(m) == *text));
        self.dragging &= ui.input(|i| i.pointer.primary_down());
        // Recebe o teclado depois de um clique na lista
        ui.interact(ui.max_rect(), list_id(), Sense::focusable_noninteractive());
        egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            // O espaço ao lado e abaixo das mensagens também é da lista. As linhas ficam por cima
            let space = ui.interact(ui.clip_rect(), list_id().with("fundo"), Sense::click_and_drag());
            self.scroll(ui);
            let mut rows = Vec::with_capacity(messages.len());
            let mut mouse = vec![space.clone()];
            for (index, message) in messages.iter().enumerate() {
                let row = match workspace.fix_of(message) {
                    Some(fix) => {
                        let chosen = ui.horizontal(|ui| {
                            let row = self.row(ui, message, index);
                            (row, missing(ui, fix))
                        });
                        commands.extend(chosen.inner.1);
                        chosen.inner.0
                    }
                    None => self.row(ui, message, index),
                };
                rows.push(row.rect.y_range());
                // Só as que o mouse usa agora
                if row.contains_pointer() || row.clicked() || row.secondary_clicked() || row.drag_started() {
                    mouse.push(row);
                }
            }
            for response in &mouse {
                self.react(ui, response, messages, &rows, commands);
            }
            let pointer = ui.input(|i| i.pointer.hover_pos());
            if let Some(index) = pointer.filter(|_| self.dragging).and_then(|p| nearest(&rows, p.y)) {
                self.select(messages, self.anchor, index);
            }
            // Um menu só, aberto em uma linha ou no espaço em volta
            let all = mouse.into_iter().reduce(|all, row| all | row).unwrap_or(space);
            all.context_menu(|ui| self.menu(ui, messages));
        });
    }

    /// Arrastando além da borda, a lista rola.
    fn scroll(&self, ui: &Ui) {
        let Some(pointer) = ui.input(|i| i.pointer.hover_pos()).filter(|_| self.dragging) else { return };
        let seen = ui.clip_rect();
        let past = (seen.top() - pointer.y).max(0.0) + (seen.bottom() - pointer.y).min(0.0);
        if past != 0.0 {
            ui.scroll_with_delta(egui::vec2(0.0, past.clamp(-16.0, 16.0)));
            ui.ctx().request_repaint();
        }
    }

    fn row(&mut self, ui: &mut Ui, message: &Message, index: usize) -> Response {
        let text = RichText::new(line(message)).color(theme::severity_color(message.severity));
        let label = ui.selectable_label(self.selected.contains_key(&index), text);
        label.interact(Sense::click_and_drag())
    }

    /// O que o mouse fez em uma linha ou no espaço em volta delas.
    fn react(
        &mut self,
        ui: &Ui,
        response: &Response,
        messages: &[Message],
        rows: &[Rangef],
        commands: &mut Vec<Command>,
    ) {
        let focus = || ui.memory_mut(|m| m.request_focus(list_id()));
        let position = response.interact_pointer_pos();
        if response.drag_started_by(PointerButton::Primary) {
            // Onde o botão desceu: até virar um arrasto, o mouse já andou
            let start = ui.input(|i| i.pointer.press_origin()).or(position);
            if let Some(index) = start.and_then(|p| nearest(rows, p.y)) {
                focus();
                self.anchor = index;
                self.dragging = true;
            }
        }
        let Some(position) = position.filter(|_| response.clicked() || response.secondary_clicked()) else { return };
        // Abaixo da última não há mensagem
        let inside = rows.last().is_some_and(|last| position.y <= last.max);
        let Some(index) = nearest(rows, position.y).filter(|_| inside) else {
            if response.clicked() {
                self.selected.clear();
            }
            return;
        };
        let keys = ui.input(|i| i.modifiers);
        if response.secondary_clicked() {
            if !self.selected.contains_key(&index) {
                self.anchor = index;
                self.select(messages, index, index);
            }
            return;
        }
        focus();
        if keys.shift {
            self.select(messages, self.anchor, index);
            return;
        }
        self.anchor = index;
        let message = &messages[index];
        if keys.command {
            if self.selected.remove(&index).is_none() {
                self.selected.insert(index, line(message));
            }
            return;
        }
        self.select(messages, index, index);
        if let Some(file) = &message.file {
            commands.push(Command::GoTo { file: file.clone(), line: message.line, column: message.column });
        }
    }

    fn menu(&mut self, ui: &mut Ui, messages: &[Message]) {
        let copy = if self.selected.len() > 1 { "Copiar as selecionadas" } else { "Copiar" };
        if ui.add_enabled(!self.selected.is_empty(), egui::Button::new(copy)).clicked() {
            self.copy(ui.ctx());
            ui.close();
        }
        let last = messages.len().saturating_sub(1);
        if ui.button("Copiar todas").clicked() {
            self.select(messages, 0, last);
            self.copy(ui.ctx());
            ui.close();
        }
        if ui.button("Selecionar todas").clicked() {
            self.select(messages, 0, last);
            ui.memory_mut(|m| m.request_focus(list_id()));
            ui.close();
        }
    }
}

/// A linha nesta altura da tela ou, fora delas, a mais próxima.
fn nearest(rows: &[Rangef], y: f32) -> Option<usize> {
    let after = rows.partition_point(|row| row.max < y);
    (!rows.is_empty()).then(|| after.min(rows.len() - 1))
}
