//! View: o painel da depuração, com as variáveis, as expressões e a pilha.

use eframe::egui::{self, RichText, Ui};

use super::pascraft_theme as theme;
use crate::controller::pascraft_debugger::{DebugStatus, PasCraftDebugger, Step, Variable};
use crate::controller::pascraft_workspace::Command;
use crate::model::pascraft_shortcuts::{Shortcut, Shortcuts};

#[derive(Default)]
pub struct PasCraftDebugView {
    expression: String,
}

/// Nome e valor em uma linha. O valor inteiro aparece com o mouse em cima.
fn value_row(ui: &mut Ui, name: &str, kind: &str, value: &str, color: egui::Color32) {
    let name = ui.add(egui::Label::new(RichText::new(name).monospace()).truncate());
    if !kind.is_empty() {
        name.on_hover_text(kind);
    }
    let text = RichText::new(value).monospace().color(color);
    ui.add(egui::Label::new(text).truncate()).on_hover_text(value);
}

impl PasCraftDebugView {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        debugger: &PasCraftDebugger,
        watches: &[String],
        exceptions: bool,
        shortcuts: &Shortcuts,
        commands: &mut Vec<Command>,
    ) {
        let paused = debugger.is_paused();
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (text, shortcut, step, enabled) in [
                ("Continuar", Shortcut::Debug, Step::Continue, paused),
                ("Pausar", Shortcut::Pause, Step::Pause, debugger.status == DebugStatus::Running),
                ("Próxima linha", Shortcut::StepOver, Step::Over, paused),
                ("Entrar", Shortcut::StepInto, Step::Into, paused),
                ("Sair", Shortcut::StepOut, Step::Out, paused),
            ] {
                let button = ui.add_enabled(enabled, egui::Button::new(text));
                let hint = format!("{}  {}", shortcut.label(), shortcuts.label(shortcut));
                if button.on_hover_text(hint.trim_end()).clicked() {
                    commands.push(Command::Step(step));
                }
            }
        });
        let mut stop = exceptions;
        if ui.checkbox(&mut stop, "Parar nas exceções").changed() {
            commands.push(Command::StopOnExceptions(stop));
        }
        match debugger.status {
            DebugStatus::Starting => {
                ui.label("Abrindo o programa...");
            }
            DebugStatus::Running => {
                ui.label("O programa está rodando.");
            }
            DebugStatus::Finished => {
                ui.label("O programa terminou.");
            }
            DebugStatus::Paused if !debugger.text.is_empty() => {
                ui.colored_label(theme::warning(), &debugger.text);
            }
            DebugStatus::Paused => {}
        }
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            self.sections(ui, debugger, watches, commands);
        });
    }

    fn sections(
        &mut self,
        ui: &mut Ui,
        debugger: &PasCraftDebugger,
        watches: &[String],
        commands: &mut Vec<Command>,
    ) {
        let half = ui.available_width() * 0.36;
        ui.label(RichText::new("Variáveis").color(theme::accent()));
        egui::Grid::new("locals").num_columns(2).min_col_width(half).max_col_width(half * 1.7).show(
            ui,
            |ui| {
                for variable in &debugger.locals {
                    let Variable { name, kind, value } = variable;
                    value_row(ui, name, kind, value, theme::text());
                    ui.end_row();
                }
            },
        );
        ui.add_space(10.0);

        ui.label(RichText::new("Expressões").color(theme::accent()));
        for (index, watch) in watches.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.small_button("×").on_hover_text("Remover").clicked() {
                    commands.push(Command::RemoveWatch(index));
                }
                let (value, color) = match debugger.values.get(watch) {
                    Some(Some(Ok(value))) => (value.as_str(), theme::text()),
                    Some(Some(Err(error))) => (error.as_str(), theme::warning()),
                    _ => ("...", theme::weak_text()),
                };
                value_row(ui, &format!("{watch} ="), "", value, color);
            });
        }
        let field = ui.add(
            egui::TextEdit::singleline(&mut self.expression)
                .hint_text("Nova expressão, como Self.Caption")
                .desired_width(f32::INFINITY),
        );
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let text = std::mem::take(&mut self.expression);
            if !text.trim().is_empty() {
                commands.push(Command::AddWatch(text.trim().to_owned()));
            }
            field.request_focus();
        }
        ui.add_space(10.0);

        ui.label(RichText::new("Chamadas").color(theme::accent()));
        for (index, frame) in debugger.stack.iter().enumerate() {
            // Marcas do compilador, não rotinas
            if frame.name.starts_with("DEBUGEND_") || frame.name.starts_with("DEBUGSTART_") {
                continue;
            }
            let name = if frame.name == "$main" { "Programa principal" } else { &frame.name };
            let place = match frame.line {
                0 => String::new(),
                line => format!("  linha {line}"),
            };
            let text = RichText::new(format!("{name}{place}")).monospace();
            let text = if frame.line == 0 { text.color(theme::weak_text()) } else { text };
            let row = ui.selectable_label(index == debugger.frame, text);
            if row.on_hover_text(&frame.file).clicked() {
                commands.push(Command::SelectFrame(index));
            }
        }
    }
}
