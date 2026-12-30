//! View: a janela das opções do projeto. Nada muda até salvar.

use std::path::PathBuf;

use eframe::egui::{self, RichText, TextEdit, TextureHandle, Ui, vec2};

use super::pascraft_paths_view::path_list;
use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_lazarus::lazarus_dir;
use crate::controller::pascraft_workspace::{Command, IconChange, PasCraftWorkspace};
use crate::model::pascraft_build_modes::Platform;
use crate::model::pascraft_icon::{default_icon, preview};
use crate::model::pascraft_outputs::{join_target, split_target};
use crate::model::pascraft_project::{EXE_FOLDER, Macros, ProjectForm, UNIT_FOLDER, expand_macros};
use crate::model::pascraft_settings::{DPI, LEVELS, Settings, VERSION_TEXTS};

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Page {
    #[default]
    Application,
    Forms,
    Version,
    Compiler,
    Paths,
}

pub struct Draft {
    pub settings: Settings,
    pub icon: IconChange,
    pub units: Vec<String>,
    pub includes: Vec<String>,
    /// As pastas de `settings.outputs`, como estão nos campos.
    pub folders: Vec<String>,
    pub unit_folder: String,
    pub exe_name: String,
    mode: String,
    /// Tem mais de um modo.
    modes: bool,
    folder: PathBuf,
    name: String,
    picture: Option<TextureHandle>,
    pub forms: FormsDraft,
    error: String,
}

type Created = (String, String);

/// Quais formulários o programa cria ao iniciar, e qual é o principal.
#[derive(Default)]
pub struct FormsDraft {
    all: Vec<ProjectForm>,
    pub created: Vec<Created>,
    before: Vec<Created>,
    /// As classes marcadas nas duas listas.
    marked: Vec<String>,
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

impl FormsDraft {
    fn new(workspace: &PasCraftWorkspace) -> Self {
        let created = workspace.created_forms();
        Self { all: workspace.project_forms(), before: created.clone(), created, marked: Vec::new() }
    }

    fn is_created(&self, class: &str) -> bool {
        self.created.iter().any(|(c, _)| same(c, class))
    }

    fn is_module(&self, class: &str) -> bool {
        self.all.iter().any(|f| f.module && same(&f.class, class))
    }

    /// O primeiro que não é um módulo de dados: o programa termina ao fechar ele.
    fn main(&self) -> Option<usize> {
        self.created.iter().position(|(class, _)| !self.is_module(class))
    }

    pub fn set_main(&mut self, class: &str) {
        let Some(form) = self.all.iter().find(|f| same(&f.class, class)) else { return };
        let form = (form.class.clone(), form.name.clone());
        self.created.retain(|(c, _)| !same(c, class));
        let at = self.main().unwrap_or(self.created.len());
        self.created.insert(at, form);
    }

    /// Passa os marcados, ou todos, para a outra lista.
    pub fn transfer(&mut self, create: bool, all: bool) {
        let marked = |class: &str| all || self.marked.iter().any(|m| same(m, class));
        if create {
            let new = self.all.iter().filter(|f| !self.is_created(&f.class) && marked(&f.class));
            let new: Vec<Created> = new.map(|f| (f.class.clone(), f.name.clone())).collect();
            self.created.extend(new);
        } else {
            let kept = self.created.iter().filter(|(class, _)| !marked(class)).cloned().collect();
            self.created = kept;
        }
    }

    /// Os marcados sobem ou descem uma posição.
    fn shift(&mut self, up: bool) {
        let is_marked = |form: &Created| self.marked.iter().any(|m| same(m, &form.0));
        let list = &mut self.created;
        if up {
            for i in 1..list.len() {
                if is_marked(&list[i]) && !is_marked(&list[i - 1]) {
                    list.swap(i, i - 1);
                }
            }
        } else {
            for i in (1..list.len()).rev() {
                if is_marked(&list[i - 1]) && !is_marked(&list[i]) {
                    list.swap(i, i - 1);
                }
            }
        }
    }

    /// Verdadeiro se um item recebeu dois cliques.
    fn list(&mut self, ui: &mut Ui, id: &str, title: &str, rows: &[Created]) -> bool {
        let mut double = false;
        ui.vertical(|ui| {
            ui.set_width(225.0);
            ui.label(title);
            let border = egui::Stroke::new(1.0, theme::border());
            egui::Frame::new().fill(theme::field()).stroke(border).inner_margin(4.0).show(ui, |ui| {
                let area = egui::ScrollArea::vertical().id_salt(id).auto_shrink(false);
                area.max_height(230.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (class, name) in rows {
                        let on = self.marked.contains(class);
                        let size = vec2(ui.available_width(), 0.0);
                        let row = ui.add(egui::Button::selectable(on, name).truncate().min_size(size));
                        if row.double_clicked() {
                            self.marked = vec![class.clone()];
                            double = true;
                        } else if row.clicked() {
                            // Com Ctrl, vários de uma vez
                            if !ui.input(|i| i.modifiers.command) {
                                self.marked = vec![class.clone()];
                            } else if on {
                                self.marked.retain(|m| m != class);
                            } else {
                                self.marked.push(class.clone());
                            }
                        }
                    }
                });
            });
        });
        double
    }

    fn show(&mut self, ui: &mut Ui) {
        if self.all.is_empty() && self.created.is_empty() {
            ui.label(RichText::new("Este projeto não tem formulários.").color(theme::weak_text()));
            return;
        }
        ui.horizontal(|ui| {
            ui.label("Formulário principal");
            let main = self.main().map(|at| self.created[at].clone());
            let text = main.as_ref().map_or("(nenhum)", |(_, name)| name).to_owned();
            let mut chosen = None;
            egui::ComboBox::from_id_salt("main form").width(300.0).selected_text(text).show_ui(ui, |ui| {
                for form in self.all.iter().filter(|f| !f.module) {
                    let on = main.as_ref().is_some_and(|(class, _)| same(class, &form.class));
                    if ui.selectable_label(on, &form.name).clicked() {
                        chosen = Some(form.class.clone());
                    }
                }
            });
            if let Some(class) = chosen {
                self.set_main(&class);
            }
        });
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            let created = self.created.clone();
            if self.list(ui, "created forms", "Criados ao iniciar", &created) {
                self.transfer(false, false);
            }
            ui.vertical(|ui| {
                ui.set_width(34.0);
                ui.add_space(40.0);
                for (text, hint, create, all) in [
                    ("<", "Criar ao iniciar", true, false),
                    (">", "Não criar ao iniciar", false, false),
                    ("<<", "Criar todos", true, true),
                    (">>", "Não criar nenhum", false, true),
                ] {
                    let button = ui.add_sized(vec2(32.0, 24.0), egui::Button::new(text));
                    if button.on_hover_text(hint).clicked() {
                        self.transfer(create, all);
                    }
                }
                ui.add_space(8.0);
                for (text, hint, up) in [("↑", "Criar antes", true), ("↓", "Criar depois", false)] {
                    let button = ui.add_sized(vec2(32.0, 24.0), egui::Button::new(text));
                    if button.on_hover_text(hint).clicked() {
                        self.shift(up);
                    }
                }
            });
            let free = self.all.iter().filter(|f| !self.is_created(&f.class));
            let free: Vec<Created> = free.map(|f| (f.class.clone(), f.name.clone())).collect();
            if self.list(ui, "available forms", "Disponíveis", &free) {
                self.transfer(true, false);
            }
        });
        ui.add_space(6.0);
        let help = "O principal é criado primeiro, e o programa termina ao fechar ele. Os disponíveis só \
                    existem depois que o seu código os cria.";
        ui.label(RichText::new(help).small().color(theme::weak_text()));
    }
}

#[derive(Default)]
pub struct PasCraftProjectView {
    pub page: Page,
    pub draft: Option<Draft>,
}

/// Uma pasta como aparece no campo: vazio é o padrão, e um ponto, a pasta do projeto.
fn to_field(folder: &str, default: &str) -> String {
    match folder.trim() {
        "" => ".".into(),
        folder if folder.replace('\\', "/").eq_ignore_ascii_case(default) => String::new(),
        folder => folder.to_owned(),
    }
}

fn from_field(field: &str, default: &str) -> String {
    match field.trim() {
        "" => default.to_owned(),
        "." => String::new(),
        folder => folder.to_owned(),
    }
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
            folders: settings.outputs.iter().map(|o| to_field(&o.folder, EXE_FOLDER)).collect(),
            unit_folder: to_field(&settings.unit_output, UNIT_FOLDER),
            exe_name: split_target(&settings.target).1.to_owned(),
            mode: project.mode.clone(),
            modes: project.modes.len() > 1,
            units: split(&settings.unit_paths),
            includes: split(&settings.include_paths),
            picture: texture(ctx, icon.as_deref().unwrap_or(default_icon())),
            settings,
            forms: FormsDraft::new(workspace),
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
        egui::Window::new(match draft.modes {
            true => format!("Opções do projeto {} no modo {}", draft.name, draft.mode),
            false => format!("Opções do projeto {}", draft.name),
        })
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
                        (Page::Forms, "Formulários"),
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
                        Page::Forms => draft.forms.show(ui),
                        Page::Version => draft.version(ui),
                        Page::Compiler => draft.compiler(ui),
                        Page::Paths => draft.paths(ui, workspace),
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if primary_button(ui, "Salvar opções", false).clicked() {
                        commands.push(draft.command());
                        if draft.forms.created != draft.forms.before {
                            commands.push(Command::SetForms(draft.forms.created.clone()));
                        }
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
        // O que não mudou fica escrito como estava
        let update = |folder: &mut String, field: &str, default: &str| {
            if to_field(folder, default) != field {
                *folder = from_field(field, default);
            }
        };
        for (output, field) in settings.outputs.iter_mut().zip(&self.folders) {
            update(&mut output.folder, field, EXE_FOLDER);
        }
        update(&mut settings.unit_output, &self.unit_folder, UNIT_FOLDER);
        settings.target = join_target(split_target(&settings.target).0, &self.exe_name);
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

            ui.label("Nome do programa");
            ui.add(TextEdit::singleline(&mut self.exe_name).desired_width(380.0))
                .on_hover_text("O nome do .exe. A pasta dele fica na página Pastas");
            ui.end_row();

            ui.label("Plataforma");
            ui.horizontal(|ui| {
                for platform in Platform::ALL {
                    ui.radio_value(&mut settings.platform, platform, platform.name());
                }
            });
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
        ui.strong("Onde sai o programa");
        hint(ui, "Um campo vazio usa o padrão, como no Delphi. Um ponto é a pasta do projeto.");
        let lazarus = lazarus_dir();
        let expand = |text: &str, platform: Platform, mode: &str| {
            let place = Macros { lazarus: &lazarus, platform, mode };
            expand_macros(text, &place, "").map(|t| t.replace('/', "\\"))
        };
        let mut unknown = false;
        let mut field = |ui: &mut Ui, label: &str, value: &mut String, default: &str, place: (Platform, &str)| {
            let usual = expand(default, place.0, place.1).unwrap_or_default();
            ui.label(label);
            ui.add_sized([330.0, 24.0], TextEdit::singleline(value).hint_text(usual));
            if ui.button("Escolher...").clicked()
                && let Some(folder) = rfd::FileDialog::new().set_directory(&self.folder).pick_folder()
            {
                *value = to_field(&write(folder), default);
            }
            ui.end_row();
            unknown |= expand(value, place.0, place.1).is_none();
        };
        egui::Grid::new("output").num_columns(3).spacing([10.0, 6.0]).show(ui, |ui| {
            for (output, value) in self.settings.outputs.iter().zip(&mut self.folders) {
                let bits = if output.platform == Platform::Win32 { "32 bits" } else { "64 bits" };
                let label = format!("{bits}, {}", output.mode);
                field(ui, &label, value, EXE_FOLDER, (output.platform, &output.mode));
            }
            let place = (self.settings.platform, self.mode.as_str());
            field(ui, "Units compiladas", &mut self.unit_folder, UNIT_FOLDER, place);
        });
        if unknown {
            ui.colored_label(theme::error(), "Uma das pastas tem uma variável que o PasCraft não conhece.");
        }
        if ui
            .button("Usar o padrão em todas")
            .on_hover_text("win32\\Debug, win32\\Release, win64\\Debug e win64\\Release")
            .clicked()
        {
            self.folders.iter_mut().for_each(String::clear);
            self.unit_folder.clear();
        }
        ui.add_space(10.0);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_usual_folder_as_empty() {
        for (folder, field) in [("", "."), (EXE_FOLDER, ""), ("bin\\x", "bin\\x")] {
            assert_eq!(to_field(folder, EXE_FOLDER), field);
            assert_eq!(from_field(field, EXE_FOLDER), folder);
        }
        assert_eq!(to_field("$(TargetOS)\\$(BuildMode)", EXE_FOLDER), "");
    }
}
