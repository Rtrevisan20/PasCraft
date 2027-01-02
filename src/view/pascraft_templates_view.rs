//! View: a página dos templates, nas opções da IDE.

use std::path::Path;

use eframe::egui::{self, RichText, ScrollArea, TextEdit, Ui, vec2};

use super::pascraft_theme as theme;
use crate::controller::pascraft_options_manager::import_templates;
use crate::model::pascraft_templates::{Template, all, is_name};

#[derive(Default)]
pub struct PasCraftTemplatesView {
    /// O nome do escolhido.
    pub chosen: String,
    /// O resultado da última importação, e se foi um erro.
    status: (String, bool),
}

/// Um nome que ninguém usa.
fn free_name(own: &[Template]) -> String {
    let taken = all(own);
    let names = (1..).map(|n| if n == 1 { "novo".to_owned() } else { format!("novo{n}") });
    names.into_iter().find(|name| !taken.iter().any(|t| t.name.eq_ignore_ascii_case(name))).unwrap_or_default()
}

/// O código no espaço que sobra, menos o que vem embaixo dele.
fn code_field(ui: &mut Ui, code: TextEdit, below: f32) {
    let height = (ui.available_height() - below).max(60.0);
    let code = code.code_editor().desired_width(f32::INFINITY).min_size(vec2(0.0, height));
    ScrollArea::vertical().id_salt("template-code").max_height(height).show(ui, |ui| ui.add(code));
}

impl PasCraftTemplatesView {
    pub fn show(&mut self, ui: &mut Ui, own: &mut Vec<Template>) {
        let help = "Escreva o nome no código e aperte Tab, ou use o atalho \"Inserir um template\" para ver a lista.";
        ui.add(egui::Label::new(RichText::new(help).color(theme::weak_text())).wrap());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("Novo").clicked() {
                let name = free_name(own);
                own.push(Template { name: name.clone(), ..Default::default() });
                (self.chosen, self.status) = (name, Default::default());
            }
            let mine = own.iter().position(|t| t.name == self.chosen);
            if ui.add_enabled(mine.is_some(), egui::Button::new("Excluir")).clicked()
                && let Some(index) = mine
            {
                own.remove(index);
                self.status = Default::default();
            }
            let importing = ui.button("Importar...").on_hover_text("Um .xml do Delphi ou um .dci do Lazarus");
            if importing.clicked() {
                let files = rfd::FileDialog::new()
                    .add_filter("Templates do Delphi e do Lazarus", &["xml", "dci"])
                    .pick_files();
                self.import(files.unwrap_or_default().iter().map(|f| f.as_path()), own);
            }
        });
        if !self.status.0.is_empty() {
            let color = if self.status.1 { theme::error() } else { theme::weak_text() };
            ui.add(egui::Label::new(RichText::new(&self.status.0).color(color)).wrap());
        }
        ui.add_space(4.0);
        let list = all(own);
        if !list.iter().any(|t| t.name == self.chosen) {
            self.chosen = list.first().map(|t| t.name.clone()).unwrap_or_default();
        }
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(150.0, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ScrollArea::vertical().id_salt("templates").auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for template in &list {
                        let mine = own.iter().any(|t| t.name == template.name);
                        let color = if mine { theme::text() } else { theme::weak_text() };
                        let text = RichText::new(&template.name).color(color);
                        let row = egui::Button::selectable(template.name == self.chosen, (text, egui::Atom::grow()));
                        let row = ui.add(row.min_size(vec2(ui.available_width(), 0.0)));
                        if row.on_hover_text(if mine { "Seu" } else { "Vem com a IDE" }).clicked() {
                            self.chosen = template.name.clone();
                        }
                    }
                });
            });
            ui.separator();
            let size = vec2(ui.available_width(), height);
            ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
                if let Some(index) = own.iter().position(|t| t.name == self.chosen) {
                    self.edit(ui, own, index);
                } else if let Some(template) = list.iter().find(|t| t.name == self.chosen) {
                    let text = format!("Vem com a IDE: {}.", template.description);
                    ui.label(RichText::new(text).color(theme::weak_text()));
                    let mut code = template.code.as_str();
                    code_field(ui, TextEdit::multiline(&mut code), 34.0);
                    if ui.button("Personalizar").on_hover_text("Cria um seu, que vale no lugar deste").clicked() {
                        own.push(template.clone());
                    }
                }
            });
        });
    }

    fn edit(&mut self, ui: &mut Ui, own: &mut [Template], index: usize) {
        let others: Vec<String> = own.iter().map(|t| t.name.to_lowercase()).collect();
        let taken = |name: &str| {
            others.iter().enumerate().any(|(at, other)| at != index && *other == name.to_lowercase())
        };
        // Enquanto o nome não serve, ele fica só no campo
        let id = ui.scope_id().with(("template-name", index));
        let mut name = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| own[index].name.clone());
        let mut problem = "";
        ui.horizontal(|ui| {
            ui.label("Nome");
            let field = ui.add(TextEdit::singleline(&mut name).desired_width(150.0));
            if !is_name(&name) {
                problem = "Use só letras, números e _.";
            } else if taken(&name) {
                problem = "Já existe um com este nome.";
            }
            if field.changed() && problem.is_empty() {
                own[index].name = name.clone();
                self.chosen = name.clone();
            }
            if problem.is_empty() || !field.has_focus() {
                ui.data_mut(|d| d.remove::<String>(id));
            } else {
                ui.data_mut(|d| d.insert_temp(id, name.clone()));
            }
        });
        if !problem.is_empty() {
            ui.colored_label(theme::error(), problem);
        }
        let template = &mut own[index];
        ui.horizontal(|ui| {
            ui.label("Descrição");
            ui.add(TextEdit::singleline(&mut template.description).desired_width(f32::INFINITY));
        });
        let code = TextEdit::multiline(&mut template.code)
            .id(egui::Id::unique("template-code"))
            .hint_text("for |I| := 0 to |Fim| do\nbegin\n  |\nend;");
        code_field(ui, code, 44.0);
        let help = "|Nome| é um campo: Tab vai para o próximo, e os de mesmo nome recebem o mesmo texto. \
                    Um | sozinho é onde o cursor termina.";
        ui.add(egui::Label::new(RichText::new(help).small().color(theme::weak_text())).wrap());
    }

    /// Um com o nome de outro da pessoa entra no lugar dele.
    pub fn import<'a>(&mut self, files: impl Iterator<Item = &'a Path>, own: &mut Vec<Template>) {
        for file in files {
            match import_templates(file) {
                Ok(found) => {
                    self.chosen = found[0].name.clone();
                    self.status = (format!("Importados: {}.", found.len()), false);
                    for template in found {
                        own.retain(|t| !t.name.eq_ignore_ascii_case(&template.name));
                        own.push(template);
                    }
                }
                Err(error) => {
                    self.status = (error, true);
                    return;
                }
            }
        }
    }
}
