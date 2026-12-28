//! View: propriedades do componente selecionado.

use eframe::egui::{self, Key, TextEdit, Ui};

use super::pascraft_theme as theme;
use crate::controller::pascraft_designer::{Action, PasCraftDesigner};
use crate::model::pascraft_design::Property;

#[derive(Default)]
pub struct PasCraftInspectorView {
    /// Texto sendo digitado: componente, propriedade e valor.
    editing: Option<(String, String, String)>,
    filter: String,
    events: bool,
}

impl PasCraftInspectorView {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        controller: &PasCraftDesigner,
        actions: &mut Vec<Action>,
    ) {
        let design = &controller.design;
        let title = match design.find(&design.selected) {
            Some(component) => format!("{}: {}", component.name, component.class),
            None => format!("{}: {}", design.form, design.form_class),
        };
        ui.add_space(6.0);
        ui.strong(title);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.events, false, "Propriedades");
            ui.selectable_value(&mut self.events, true, "Eventos");
        });
        ui.add(
            TextEdit::singleline(&mut self.filter)
                .hint_text("Filtrar")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);

        let filter = self.filter.to_lowercase();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let name_width = (ui.available_width() * 0.42).floor();
            for prop in &design.props {
                if (prop.kind == "event") != self.events
                    || !prop.name.to_lowercase().contains(&filter)
                {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(name_width, ui.spacing().interact_size.y),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(name_width);
                            ui.add(egui::Label::new(&prop.name).truncate());
                        },
                    );
                    self.value(ui, &design.selected, prop, actions);
                });
            }
        });
    }

    fn value(
        &mut self,
        ui: &mut Ui,
        component: &str,
        prop: &Property,
        actions: &mut Vec<Action>,
    ) {
        let set = |value: String| Action::SetProperty {
            name: component.to_owned(),
            prop: prop.name.clone(),
            value,
        };
        match prop.kind.as_str() {
            "choice" => {
                egui::ComboBox::from_id_salt((component, &prop.name))
                    .selected_text(&prop.value)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for option in &prop.options {
                            if ui.selectable_label(*option == prop.value, option).clicked()
                                && *option != prop.value
                            {
                                actions.push(set(option.clone()));
                            }
                        }
                    });
            }
            "text" | "number" | "event" => {
                let is_editing = matches!(&self.editing,
                    Some((c, p, _)) if c == component && *p == prop.name);
                let mut text = match &self.editing {
                    Some((_, _, text)) if is_editing => text.clone(),
                    _ => prop.value.clone(),
                };
                let event = prop.kind == "event";
                let width = ui.available_width() - if event { 34.0 } else { 0.0 };
                let response = ui.add(
                    TextEdit::singleline(&mut text)
                        .id_salt((component, &prop.name))
                        .desired_width(width),
                );
                let link = |method: String| Action::LinkEvent {
                    name: component.to_owned(),
                    prop: prop.name.clone(),
                    method,
                };
                if event {
                    let hint = if prop.value.is_empty() { "Criar o método" } else { "Ir para o código" };
                    if ui.small_button("...").on_hover_text(hint).clicked() {
                        actions.push(link(String::new()));
                    }
                }
                if response.lost_focus() {
                    // Esc desiste; Enter ou sair do campo confirma
                    if is_editing {
                        self.editing = None;
                        if text != prop.value && !ui.input(|i| i.key_pressed(Key::Escape)) {
                            // Sem nome, o evento só é desligado; o método fica no código
                            let named = event && !text.trim().is_empty();
                            actions.push(if named { link(text) } else { set(text) });
                        }
                    }
                } else if response.changed() {
                    self.editing = Some((component.to_owned(), prop.name.clone(), text));
                }
            }
            _ => {
                let text = egui::RichText::new(&prop.value).color(theme::WEAK_TEXT);
                ui.add(egui::Label::new(text).truncate());
            }
        }
    }
}
