//! View: a janela que cria um projeto. Um tipo novo de projeto entra em `TEMPLATES`.

use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align2, FontId, Painter, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, vec2,
};

use super::pascraft_theme as theme;
use super::pascraft_widgets::{bold, list_row, primary_button};
use crate::controller::pascraft_workspace::PasCraftWorkspace;
use crate::model::pascraft_project::{ProjectKind, check_new_project, project_files};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Category {
    Desktop,
    Console,
    /// O que acrescenta algo à própria IDE.
    Ide,
}

const CATEGORIES: [(Category, &str); 3] =
    [(Category::Desktop, "Desktop"), (Category::Console, "Console"), (Category::Ide, "PasCraft")];

struct Template {
    kind: ProjectKind,
    category: Category,
    name: &'static str,
    summary: &'static str,
    details: &'static str,
    /// Os sistemas para onde o PasCraft compila este tipo hoje.
    platforms: &'static [&'static str],
}

const TEMPLATES: [Template; 5] = [
    Template {
        kind: ProjectKind::Window,
        category: Category::Desktop,
        name: "Aplicativo com janelas",
        summary: "Um programa com formulários e componentes.",
        details: "Começa com um formulário vazio, aberto no designer. Usa a LCL, a biblioteca de \
                  componentes do Lazarus.",
        platforms: &["Windows"],
    },
    Template {
        kind: ProjectKind::Lmx,
        category: Category::Desktop,
        name: "Aplicativo com janelas (LMX)",
        summary: "Desenhado pelo Skia, sem a LCL. Em teste.",
        details: "Começa com um formulário vazio, aberto no designer. Usa só o LMX, o framework \
                  visual do PasCraft, que ainda tem poucos componentes. O programa precisa da \
                  libSkiaSharp.dll (13 MB), que a IDE põe ao lado dele. Só para 64 bits.",
        platforms: &["Windows"],
    },
    Template {
        kind: ProjectKind::Console,
        category: Category::Console,
        name: "Programa de console",
        summary: "Um programa de texto, sem janelas.",
        details: "Lê e escreve no console, com ReadLn e WriteLn. Serve para ferramentas de linha de \
                  comando, tarefas automáticas e para estudar Pascal.",
        platforms: &["Windows"],
    },
    Template {
        kind: ProjectKind::Package,
        category: Category::Ide,
        name: "Pacote de componentes",
        summary: "Componentes seus na paleta do designer.",
        details: "Traz um componente de exemplo, o registro na paleta e um programa que o \
                  experimenta com F9. Para usar no designer: Projeto, Instalar na IDE. Também abre \
                  no Lazarus.",
        platforms: &["Windows"],
    },
    Template {
        kind: ProjectKind::Plugin,
        category: Category::Ide,
        name: "Plugin da IDE",
        summary: "Comandos novos no menu Ferramentas.",
        details: "Um programa que conversa com a IDE: lê e troca o texto do editor, abre arquivos, \
                  mostra mensagens. F9 compila e já instala.",
        platforms: &["Windows"],
    },
];

pub struct Draft {
    pub kind: ProjectKind,
    pub name: String,
    pub folder: String,
    /// None: todos.
    category: Option<Category>,
    focus: bool,
}

#[derive(Default)]
pub struct PasCraftNewProjectView {
    /// O que está sendo preenchido. None: a janela está fechada.
    pub draft: Option<Draft>,
    /// O projeto entra no grupo aberto, em vez de fechar o que está aberto.
    pub in_group: bool,
}

fn draw(painter: &Painter, rect: Rect, category: Category) {
    let rect = rect.shrink2(vec2(rect.width() * 0.04, rect.height() * 0.12));
    let stroke = Stroke::new(1.0, theme::accent());
    painter.rect(rect, 2.0, theme::field(), stroke, StrokeKind::Inside);
    match category {
        Category::Desktop => {
            let mut bar = rect;
            bar.set_height(rect.height() * 0.28);
            painter.rect_filled(bar, 2.0, theme::accent());
        }
        Category::Console => {
            let font = FontId::monospace(rect.height() * 0.62);
            painter.text(rect.center(), Align2::CENTER_CENTER, ">_", font, theme::accent());
        }
        Category::Ide => {
            let font = FontId::monospace(rect.height() * 0.8);
            painter.text(rect.center(), Align2::CENTER_CENTER, "+", font, theme::accent());
        }
    }
}

fn card(ui: &mut Ui, template: &Template, selected: bool) -> egui::Response {
    let size = vec2(ui.available_width(), 66.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::ListBoxOption, true, selected, template.name)
    });
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let (fill, line) = match (selected, response.hovered()) {
        (true, _) => (theme::selected(), theme::accent()),
        (_, true) => (theme::raised(), theme::border()),
        _ => (theme::field(), theme::border()),
    };
    painter.rect(rect, 6.0, fill, Stroke::new(1.0, line), StrokeKind::Inside);
    let icon = Rect::from_center_size(rect.left_center() + vec2(32.0, 0.0), vec2(36.0, 36.0));
    draw(&painter, icon, template.category);
    let at = rect.left_top() + vec2(62.0, 10.0);
    painter.text(at, Align2::LEFT_TOP, template.name, bold(14.0), theme::text());
    let text = painter.layout(
        template.summary.into(),
        FontId::proportional(12.0),
        theme::weak_text(),
        rect.width() - 72.0,
    );
    painter.galley(at + vec2(0.0, 20.0), text, theme::weak_text());
    response
}

/// O primeiro `project1`, `project2`... livre na pasta.
fn free_name(folder: &Path) -> String {
    let names = (1..).map(|n| format!("project{n}"));
    names.into_iter().find(|name| !folder.join(name).exists()).unwrap_or_default()
}

fn default_folder() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    home.join("Documents").join("PasCraft")
}

impl PasCraftNewProjectView {
    pub fn open_in_group(&mut self, workspace: &PasCraftWorkspace) {
        self.open(workspace);
        self.in_group = true;
    }

    pub fn open(&mut self, workspace: &PasCraftWorkspace) {
        self.in_group = false;
        let folder = workspace.options.options.projects.clone().unwrap_or_else(default_folder);
        self.draft = Some(Draft {
            kind: ProjectKind::default(),
            name: free_name(&folder),
            folder: folder.display().to_string(),
            category: None,
            focus: true,
        });
    }

    /// A pasta, o nome e o tipo, quando a pessoa manda criar.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<(PathBuf, String, ProjectKind)> {
        let draft = self.draft.as_mut()?;
        let screen = ctx.content_rect().size();
        let mut result = None;
        let response = egui::Modal::new(egui::Id::unique("new project")).show(ctx, |ui| {
            ui.set_width((screen.x - 60.0).min(840.0));
            let title = if self.in_group { "Novo projeto no grupo" } else { "Novo projeto" };
            ui.label(RichText::new(title).heading());
            ui.separator();
            draft.choose(ui, (screen.y - 260.0).clamp(150.0, 320.0));
            ui.separator();
            draft.place(ui);
            let name = draft.name.trim().to_owned();
            let folder = PathBuf::from(draft.folder.trim());
            let file = folder.join(&name).join(&name).with_added_extension("lpi");
            let problem = check_new_project(&file, draft.kind).err();
            ui.add_space(4.0);
            ui.label(match &problem {
                Some(problem) => RichText::new(problem).color(theme::error()),
                None => {
                    let package = draft.kind == ProjectKind::Package;
                    let file = file.with_extension(if package { "lpk" } else { "lpi" });
                    RichText::new(format!("Vai criar {}", file.display())).color(theme::weak_text())
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let create = ui
                    .add_enabled_ui(problem.is_none(), |ui| primary_button(ui, "Criar projeto", false))
                    .inner;
                if create.clicked() || enter && problem.is_none() {
                    result = Some((folder, name, draft.kind));
                }
                ui.button("Cancelar").clicked()
            })
            .inner
        });
        if response.inner || response.should_close() {
            self.draft = None;
        }
        result
    }
}

impl Draft {
    /// Categorias, modelos e o que o escolhido traz.
    fn choose(&mut self, ui: &mut Ui, height: f32) {
        let details = 270.0;
        ui.horizontal_top(|ui| {
            ui.set_height(height);
            let column = |ui: &mut Ui, id: &str, width: f32, add: &mut dyn FnMut(&mut Ui)| {
                ui.allocate_ui(vec2(width, height), |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        let area = egui::ScrollArea::vertical().id_salt(id);
                        area.auto_shrink([false, false]).max_height(height).show(ui, |ui| add(ui));
                    });
                });
            };
            column(ui, "categories", 130.0, &mut |ui| {
                let all = [(None, "Todos")].into_iter();
                for (category, text) in all.chain(CATEGORIES.map(|(c, text)| (Some(c), text))) {
                    let fits = |t: &&Template| category.is_none_or(|c| c == t.category);
                    let count = TEMPLATES.iter().filter(fits).count();
                    let row = list_row(ui, self.category == category, text, |painter, rect| {
                        match category {
                            Some(category) => draw(painter, rect, category),
                            None => super::pascraft_icons::logo(painter, rect),
                        }
                    });
                    let at = row.rect.right_center() - vec2(8.0, 0.0);
                    let font = FontId::proportional(11.0);
                    ui.painter().text(at, Align2::RIGHT_CENTER, count, font, theme::weak_text());
                    if row.clicked() {
                        self.category = category;
                        if let Some(first) = TEMPLATES.iter().find(fits) {
                            self.kind = first.kind;
                        }
                    }
                }
            });
            let middle = ui.available_width() - details - ui.spacing().item_spacing.x;
            column(ui, "templates", middle, &mut |ui| {
                for template in &TEMPLATES {
                    if self.category.is_none_or(|c| c == template.category)
                        && card(ui, template, self.kind == template.kind).clicked()
                    {
                        self.kind = template.kind;
                    }
                }
            });
            column(ui, "details", details, &mut |ui| {
                let Some(template) = TEMPLATES.iter().find(|t| t.kind == self.kind) else { return };
                ui.label(RichText::new(template.name).font(bold(14.0)));
                ui.label(RichText::new(template.details).color(theme::weak_text()));
                ui.add_space(4.0);
                ui.label(RichText::new("Plataformas").font(bold(12.0)));
                ui.label(template.platforms.join(", "));
                ui.add_space(4.0);
                ui.label(RichText::new("Arquivos").font(bold(12.0)));
                let name = self.name.trim();
                let files = file_names(name, self.kind);
                let last = files.len() - 1;
                let mut tree = format!("{name}\\");
                for (index, file) in files.iter().enumerate() {
                    tree += &format!("\n{} {file}", if index == last { "└─" } else { "├─" });
                }
                ui.label(RichText::new(tree).monospace().size(12.0));
            });
        });
    }

    fn place(&mut self, ui: &mut Ui) {
        egui::Grid::new("new project place").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
            ui.label("Nome do projeto");
            let name = ui.add(TextEdit::singleline(&mut self.name).desired_width(260.0));
            if std::mem::take(&mut self.focus) {
                name.request_focus();
            }
            ui.end_row();
            ui.label("Local");
            ui.horizontal(|ui| {
                let width = ui.available_width().max(480.0);
                ui.add(TextEdit::singleline(&mut self.folder).desired_width(width - 100.0));
                if ui.button("Escolher...").clicked() {
                    let mut dialog = rfd::FileDialog::new().set_title("Onde criar o projeto");
                    if Path::new(self.folder.trim()).is_dir() {
                        dialog = dialog.set_directory(self.folder.trim());
                    }
                    if let Some(folder) = dialog.pick_folder() {
                        self.folder = folder.display().to_string();
                    }
                }
            });
            ui.end_row();
        });
    }
}

/// Só os nomes, para mostrar.
fn file_names(name: &str, kind: ProjectKind) -> Vec<String> {
    project_files(name, kind).into_iter().map(|(name, _)| name).collect()
}
