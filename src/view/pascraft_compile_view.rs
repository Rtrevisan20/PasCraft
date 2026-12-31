//! View: a janela que acompanha a compilação.

use std::time::Duration;

use eframe::egui::{self, Label, RichText, Ui};

use super::pascraft_theme as theme;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_compile_progress::{CompileProgress, Stage};

/// O tempo para ver o resultado antes de a janela fechar sozinha.
const LINGER: Duration = Duration::from_millis(800);

pub fn show(ctx: &egui::Context, workspace: &mut PasCraftWorkspace, commands: &mut Vec<Command>) {
    let Some(progress) = &workspace.progress else { return };
    let auto_close = &mut workspace.options.options.close_compile;
    let mut close = false;
    // Enquanto espera para fechar sozinha, não segura os cliques no que está atrás
    let leaving = *auto_close && progress.finished.is_some();
    if let Some((end, _)) = progress.finished {
        let left = LINGER.saturating_sub(end.elapsed());
        close = *auto_close && left.is_zero();
        if *auto_close {
            ctx.request_repaint_after(left);
        }
    } else {
        // O tempo anda mesmo quando o FPC não diz nada
        ctx.request_repaint_after(Duration::from_millis(100));
    }
    egui::Window::new(progress.title())
        .id(egui::Id::unique("compile-progress"))
        .collapsible(false)
        .resizable(false)
        .interactable(!leaving)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_width(440.0);
            details(ui, progress);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.checkbox(auto_close, "Fechar automaticamente");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if progress.finished.is_some() {
                        close |= ui.button("Fechar").clicked();
                    } else if ui.button("Cancelar").clicked() {
                        commands.push(Command::Stop);
                    }
                });
            });
        });
    if close {
        workspace.progress = None;
    }
}

fn details(ui: &mut Ui, progress: &CompileProgress) {
    ui.label(RichText::new(&progress.project).strong());
    let path = progress.path.display().to_string();
    ui.add(Label::new(RichText::new(&path).color(theme::weak_text())).truncate()).on_hover_text(path);
    ui.add_space(6.0);
    let failed = progress.finished.is_some_and(|(_, success)| !success);
    ui.horizontal(|ui| {
        let stages = [(Stage::Compile, "Compilar"), (Stage::Link, "Ligar"), (Stage::Done, "Pronto")];
        for (stage, name) in stages {
            if stage != Stage::Compile {
                ui.colored_label(theme::weak_text(), "→");
            }
            let text = RichText::new(name);
            ui.label(match stage == progress.stage {
                true if failed => text.strong().color(theme::error()),
                true => text.strong().color(theme::accent()),
                false if stage < progress.stage => text,
                false => text.color(theme::weak_text()),
            });
        }
    });
    ui.add_space(6.0);
    let file = progress.file.as_ref().and_then(|f| f.file_name());
    let file = file.map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let seconds = format!("{:.1} s", progress.elapsed().as_secs_f32()).replace('.', ",");
    egui::Grid::new("compile-details").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
        for (name, value) in [
            ("Arquivo", file),
            ("Linha", grouped(progress.line)),
            ("Total de linhas", grouped(progress.total)),
            ("Tempo", seconds),
        ] {
            ui.colored_label(theme::weak_text(), name);
            ui.add(Label::new(value).truncate());
            ui.end_row();
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for (name, count, color) in [
            ("Erros", progress.errors, theme::error()),
            ("Avisos", progress.warnings, theme::warning()),
            ("Dicas", progress.hints, theme::accent()),
        ] {
            let color = if count == 0 { theme::weak_text() } else { color };
            ui.colored_label(color, format!("{name}: {}", grouped(count)));
            ui.add_space(12.0);
        }
    });
}

/// 15300 vira 15.300.
fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push('.');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    #[test]
    fn groups_the_digits() {
        let texts = [0, 999, 1000, 15300, 1234567].map(super::grouped);
        assert_eq!(texts, ["0", "999", "1.000", "15.300", "1.234.567"]);
    }
}
