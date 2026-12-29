//! View: a janela das opções do projeto. Nada muda até salvar.

use std::path::PathBuf;

use eframe::egui::{self, RichText, TextEdit, TextureHandle, Ui, vec2};

use super::pascraft_paths_view::path_list;
use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_workspace::{Command, IconChange, PasCraftWorkspace};
use crate::model::pascraft_icon::{default_icon, preview};
use crate::model::pascraft_settings::{DPI, LEVELS, Settings, VERSION_TEXTS};

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Page {
    #[default]
    Application,
    Version,
    Compiler,
    Paths,
}

pub struct Draft {
    pub settings: Settings,
    pub icon: IconChange,
    pub units: Vec<String>,
    pub includes: Vec<String>,
    folder: PathBuf,
    name: String,
    picture: Option<TextureHandle>,
    error: String,
}

#[derive(Default)]
pub struct PasCraftProjectView {
    pub page: Page,
    pub draft: Option<Draft>,
}

fn split(list: &str) -> Vec<String> {
    list.split(';').map(str::trim).filter(|p| !p.is_empty()).map(str::to_owned).collect()
}

fn texture(ctx: &egui::Context, data: &[u8]) -> Option<TextureHandle> {
    let (side, pixels) = preview(data)?;
    let image = egui::ColorImage::from_rgba_unmultiplied([side, side], &pixels);
    Some(ctx.load_texture("project icon", image, egui::TextureOptions::LINEAR))
}

fn choice(ui: &mut Ui, id: &str, value: &mut String, options: &[(&str, &str)]) {
    let known = options.iter().find(|(key, _)| key.eq_ignore_ascii_case(value));
    let text = known.map_or(value.as_str(), |(_, text)| text).to_owned();
    egui::ComboBox::from_id_salt(id).width(300.0).selected_text(text).show_ui(ui, |ui| {
        for (key, text) in options {
            ui.selectable_value(value, (*key).to_owned(), *text);
        }
    });
}

impl PasCraftProjectView {
    pub fn open(&mut self, ctx: &egui::Context, workspace: &PasCraftWorkspace) {
        let Some((mut settings, project)) = workspace.settings().zip(workspace.project.as_ref()) else {
            return;
        };
        let icon = std::fs::read(project.main.with_extension("ico"));
        let icon = icon.ok().filter(|_| settings.has_icon);
        // Sem ícone, vale o do PasCraft. Ele é mostrado, e só entra no projeto ao salvar
        let change = if icon.is_some() { IconChange::Keep } else { IconChange::Default };
        settings.has_icon = true;
        self.draft = Some(Draft {
            units: split(&settings.unit_paths),
            includes: split(&settings.include_paths),
            picture: texture(ctx, icon.as_deref().unwrap_or(default_icon())),
            settings,
            icon: change,
            folder: project.folder().to_owned(),
            name: project.name(),
            error: String::new(),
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
        egui::Window::new(format!("Opções do projeto {}", draft.name))
            .id(egui::Id::unique("project options"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(560.0);
                ui.horizontal(|ui| {
                    for (page, text) in [
                        (Page::Application, "Aplicativo"),
                        (Page::Version, "Versão"),
                        (Page::Compiler, "Compilador"),
                        (Page::Paths, "Pastas"),
                    ] {
                        ui.selectable_value(&mut self.page, page, RichText::new(text).heading());
                    }
                });
                ui.separator();
                let height = (ui.ctx().content_rect().height() - 190.0).clamp(200.0, 400.0);
                egui::ScrollArea::vertical()
                    .id_salt("project page")
                    .auto_shrink([false, false])
                    .max_height(height)
                    .show(ui, |ui| match self.page {
                        Page::Application => draft.application(ui),
                        Page::Version => draft.version(ui),
                        Page::Compiler => draft.compiler(ui),
                        Page::Paths => draft.paths(ui, workspace),
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if primary_button(ui, "Salvar opções", false).clicked() {
                        commands.push(draft.command());
                        done = true;
                    }
                    done |= ui.button("Cancelar").clicked();
                });
            });
        if done || !open {
            self.draft = None;
        }
    }
}

impl Draft {
    fn command(&self) -> Command {
        let list = |list: &[String]| list.iter().flat_map(|p| split(p)).collect::<Vec<_>>().join(";");
        let mut settings = self.settings.clone();
        settings.unit_paths = list(&self.units);
        settings.include_paths = list(&self.includes);
        Command::SetProject(Box::new(settings), self.icon.clone())
    }

    fn application(&mut self, ui: &mut Ui) {
        let settings = &mut self.settings;
        egui::Grid::new("application").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
            ui.label("Título");
            ui.add(TextEdit::singleline(&mut settings.title).desired_width(380.0))
                .on_hover_text("O nome do programa na barra de tarefas e nas mensagens");
            ui.end_row();

            ui.label("Ícone");
            ui.horizontal_top(|ui| {
                ui.set_min_height(64.0);
                let (place, _) = ui.allocate_exact_size(vec2(64.0, 64.0), egui::Sense::hover());
                let border = egui::Stroke::new(1.0, theme::border());
                ui.painter().rect(place, 5.0, theme::field(), border, egui::StrokeKind::Inside);
                if let Some(picture) = &self.picture {
                    egui::Image::new(picture).paint_at(ui, place.shrink(6.0));
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Trocar ícone...").clicked()
                            && let Some(file) = rfd::FileDialog::new()
                                .add_filter("Imagens", &["ico", "png", "bmp"])
                                .pick_file()
                        {
                            let data = std::fs::read(&file).unwrap_or_default();
                            self.picture = texture(ui.ctx(), &data);
                            if self.picture.is_some() {
                                self.icon = IconChange::From(file);
                                self.error.clear();
                            } else {
                                self.error = "Não foi possível abrir esta imagem.".into();
                            }
                        }
                        let other = self.icon != IconChange::Default;
                        if ui.add_enabled(other, egui::Button::new("Usar o padrão")).clicked() {
                            self.picture = texture(ui.ctx(), default_icon());
                            self.icon = IconChange::Default;
                            self.error.clear();
                        }
                    });
                    let text = match self.icon {
                        IconChange::Default => "Ícone padrão, o do PasCraft. Entra no programa ao salvar.",
                        _ => "Um .ico, ou uma imagem .png ou .bmp com 256 pontos ou mais.",
                    };
                    ui.label(RichText::new(text).small().color(theme::weak_text()));
                    if !self.error.is_empty() {
                        ui.colored_label(theme::error(), &self.error);
                    }
                });
            });
            ui.end_row();

            ui.label("Arquivo do programa");
            ui.add(TextEdit::singleline(&mut settings.target).desired_width(380.0))
                .on_hover_text("O nome do .exe, a partir da pasta do projeto. Por exemplo: bin\\loja");
            ui.end_row();

            ui.label("Tipo");
            ui.horizontal(|ui| {
                ui.radio_value(&mut settings.graphical, true, "Com janelas");
                ui.radio_value(&mut settings.graphical, false, "Console");
            });
            ui.end_row();

            ui.label("Windows");
            ui.checkbox(&mut settings.manifest, "Visual moderno e as opções abaixo (manifesto)");
            ui.end_row();

            ui.label("Telas com zoom");
            ui.add_enabled_ui(settings.manifest, |ui| choice(ui, "dpi", &mut settings.dpi, &DPI));
            ui.end_row();

            ui.label("Executar como");
            ui.add_enabled_ui(settings.manifest, |ui| choice(ui, "level", &mut settings.level, &LEVELS));
            ui.end_row();
        });
    }

    fn version(&mut self, ui: &mut Ui) {
        let settings = &mut self.settings;
        ui.checkbox(&mut settings.use_version, "Pôr a versão no programa");
        ui.add_space(6.0);
        ui.add_enabled_ui(settings.use_version, |ui| {
            ui.horizontal(|ui| {
                for (number, text) in
                    settings.version.iter_mut().zip(["Principal", "Secundária", "Revisão", "Compilação"])
                {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(text).small().color(theme::weak_text()));
                        ui.add_sized([80.0, 24.0], egui::DragValue::new(number).speed(0.1));
                    });
                }
                ui.vertical(|ui| {
                    ui.label(RichText::new("Versão do arquivo").small().color(theme::weak_text()));
                    ui.label(RichText::new(settings.version_text()).heading());
                });
            });
            ui.add_space(4.0);
            ui.checkbox(&mut settings.auto_build, "Somar 1 à compilação a cada Compilar")
                .on_hover_text("Executar e Depurar não mudam o número");
            ui.add_space(8.0);
            egui::Grid::new("version").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                for (text, (key, name)) in settings.texts.iter_mut().zip(VERSION_TEXTS) {
                    ui.label(name);
                    let mut field = TextEdit::singleline(text).desired_width(360.0);
                    if key == "ProductVersion" {
                        field = field.hint_text("Vazio: a versão do arquivo");
                    }
                    ui.add(field);
                    ui.end_row();
                }
            });
        });
    }

    fn compiler(&mut self, ui: &mut Ui) {
        let settings = &mut self.settings;
        egui::Grid::new("compiler").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
            ui.label("Otimização");
            choice(ui, "optimization", &mut settings.optimization, &[
                ("0", "Nenhuma"),
                ("1", "Leve, boa para depurar"),
                ("2", "Média"),
                ("3", "Alta, para a versão final"),
                ("4", "Máxima; pode mudar o resultado de contas"),
            ]);
            ui.end_row();
            ui.label("Depuração");
            ui.checkbox(&mut settings.debug_info, "Guardar informações para o depurador");
            ui.end_row();
            ui.label("Conferir ao executar");
            ui.vertical(|ui| {
                for (on, text) in settings.checks.iter_mut().zip([
                    "Erros de entrada e saída (-Ci)",
                    "Limites de vetores e tipos (-Cr)",
                    "Estouro em contas com inteiros (-Co)",
                    "Falta de espaço na pilha (-Ct)",
                ]) {
                    ui.checkbox(on, text);
                }
            });
            ui.end_row();
            ui.label("Opções extras");
            ui.add(
                TextEdit::multiline(&mut settings.custom)
                    .desired_width(380.0)
                    .desired_rows(3)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("-dRELEASE"),
            );
            ui.end_row();
        });
    }

    fn paths(&mut self, ui: &mut Ui, workspace: &PasCraftWorkspace) {
        let write = |folder: PathBuf| workspace.path_in_project(&folder);
        let hint = |ui: &mut Ui, text: &str| {
            ui.add(egui::Label::new(RichText::new(text).color(theme::weak_text())).wrap());
        };
        ui.strong("Units");
        hint(ui, "Onde procurar units, só neste projeto. O Boss também escreve aqui.");
        ui.push_id("units", |ui| path_list(ui, &mut self.units, &self.folder, 130.0, write));
        ui.add_space(10.0);
        ui.strong("Includes");
        hint(ui, "Onde procurar os arquivos .inc.");
        ui.push_id("includes", |ui| path_list(ui, &mut self.includes, &self.folder, 90.0, write));
        ui.add_space(6.0);
        hint(ui, "O Library Path, que vale para todos os projetos, fica em Ferramentas > Opções da IDE.");
    }
}
