//! View: as teclas, e a página de opções em que são trocadas.

use eframe::egui::{self, Event, Key, Modifiers, RichText, Ui};

use super::pascraft_theme as theme;
use crate::model::pascraft_shortcuts::{Chord, Shortcut, Shortcuts, Style};

fn chord_of(key: Key, modifiers: Modifiers) -> Chord {
    Chord {
        ctrl: modifiers.command || modifiers.ctrl,
        alt: modifiers.alt,
        // Em muitos teclados o + já pede Shift
        shift: modifiers.shift && key != Key::Plus,
        key: key.name().to_owned(),
    }
}

/// Retira do quadro as teclas que são atalhos e devolve as ações, sem repetir.
pub fn pressed(ctx: &egui::Context, shortcuts: &Shortcuts) -> Vec<Shortcut> {
    let mut found = Vec::new();
    ctx.input_mut(|i| {
        i.events.retain(|event| {
            let Event::Key { key, pressed: true, modifiers, .. } = event else { return true };
            let Some(shortcut) = shortcuts.find(&chord_of(*key, *modifiers)) else { return true };
            if !found.contains(&shortcut) {
                found.push(shortcut);
            }
            false
        });
    });
    found
}

#[derive(Default)]
pub struct PasCraftShortcutsView {
    /// A ação que espera a próxima tecla.
    waiting: Option<Shortcut>,
    filter: String,
    message: String,
}

impl PasCraftShortcutsView {
    /// Esquece a espera, ao fechar a janela ou mudar de página.
    pub fn cancel(&mut self) {
        self.waiting = None;
    }

    pub fn wait_for(&mut self, shortcut: Shortcut) {
        self.waiting = Some(shortcut);
        self.message.clear();
    }

    /// Enquanto espera uma tecla, nenhuma outra parte da janela a recebe.
    pub fn capture(&mut self, ctx: &egui::Context, shortcuts: &mut Shortcuts) {
        let Some(shortcut) = self.waiting else { return };
        let events = ctx.input_mut(|i| std::mem::take(&mut i.events));
        for event in &events {
            let chord = match event {
                Event::Key { key: Key::Escape, pressed: true, .. } => {
                    self.waiting = None;
                    break;
                }
                Event::Key { key, pressed: true, modifiers, .. } => chord_of(*key, *modifiers),
                // O Windows entrega estas já como pedidos
                Event::Copy => chord_of(Key::C, Modifiers::COMMAND),
                Event::Cut => chord_of(Key::X, Modifiers::COMMAND),
                Event::Paste(_) => chord_of(Key::V, Modifiers::COMMAND),
                _ => continue,
            };
            if let Some(problem) = chord.problem() {
                self.message = problem;
                continue;
            }
            let label = chord.label();
            self.message = match shortcuts.set(shortcut, Some(chord)) {
                Some(old) => format!("{label} era de \"{}\", que ficou sem atalho.", old.label()),
                None => String::new(),
            };
            self.waiting = None;
            break;
        }
        let keep = |e: &Event| {
            !matches!(
                e,
                Event::Key { .. } | Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_)
            )
        };
        ctx.input_mut(|i| i.events = events.into_iter().filter(keep).collect());
    }

    pub fn show(&mut self, ui: &mut Ui, shortcuts: &mut Shortcuts) {
        ui.horizontal(|ui| {
            ui.label("Estilo");
            for (style, text) in [(Style::Lazarus, "Lazarus"), (Style::VsCode, "VS Code")] {
                let selected = shortcuts.style == style;
                let hint = "Troca todos os atalhos por este conjunto";
                if ui.selectable_label(selected, text).on_hover_text(hint).clicked() && !selected {
                    *shortcuts = Shortcuts::styled(style);
                    self.cancel();
                    self.message.clear();
                }
            }
            let restore = egui::Button::new("Desfazer minhas mudanças");
            if ui.add_enabled(shortcuts.is_changed(), restore).clicked() {
                *shortcuts = Shortcuts::styled(shortcuts.style);
                self.cancel();
                self.message.clear();
            }
        });
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.filter)
                .hint_text("Procurar")
                .desired_width(f32::INFINITY),
        );
        let text = match (&self.waiting, self.message.as_str()) {
            (_, message) if !message.is_empty() => RichText::new(message).color(theme::warning()),
            (Some(_), _) => RichText::new("Aperte as teclas, ou Esc para desistir."),
            _ => RichText::new("Clique em um atalho para trocar.").color(theme::weak_text()),
        };
        ui.label(text);

        let filter = self.filter.trim().to_lowercase();
        let shown = |s: &&Shortcut| {
            s.label().to_lowercase().contains(&filter)
                || shortcuts.label(**s).to_lowercase().contains(&filter)
        };
        let list: Vec<Shortcut> = Shortcut::ALL.iter().filter(shown).copied().collect();
        egui::ScrollArea::vertical().auto_shrink(false).max_height(330.0).show(ui, |ui| {
            let mut last = "";
            for shortcut in list {
                if shortcut.group() != last {
                    last = shortcut.group();
                    ui.add_space(6.0);
                    ui.label(RichText::new(last).color(theme::accent()));
                }
                ui.horizontal(|ui| self.row(ui, shortcuts, shortcut));
            }
        });
    }

    fn row(&mut self, ui: &mut Ui, shortcuts: &mut Shortcuts, shortcut: Shortcut) {
        let waiting = self.waiting == Some(shortcut);
        let label = shortcuts.label(shortcut);
        ui.label(shortcut.label());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(12.0);
            let remove = ui.add_enabled(!label.is_empty(), egui::Button::new("×").small());
            if remove.on_hover_text("Deixar sem atalho").clicked() {
                shortcuts.set(shortcut, None);
                self.cancel();
                self.message.clear();
            }
            let text = match (waiting, label.as_str()) {
                (true, _) => "...",
                (false, "") => "nenhum",
                (false, label) => label,
            };
            let button = egui::Button::new(RichText::new(text).monospace()).selected(waiting);
            if ui.add(button.min_size(egui::vec2(130.0, 0.0))).clicked() {
                if waiting { self.cancel() } else { self.wait_for(shortcut) }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_key_exists() {
        for style in [Style::Lazarus, Style::VsCode] {
            let shortcuts = Shortcuts::styled(style);
            for chord in Shortcut::ALL.iter().filter_map(|s| shortcuts.chord(*s)) {
                let key = Key::from_name(&chord.key);
                assert_eq!(key.map(Key::name), Some(chord.key.as_str()));
            }
        }
        for name in ["Left", "Right", "Home", "End", "Backspace", "Delete", "Insert", "Equals"] {
            assert_eq!(Key::from_name(name).map(Key::name), Some(name));
        }
    }
}
