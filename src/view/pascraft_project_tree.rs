//! View: a árvore do painel Projeto, com o grupo, os projetos, os modos, as plataformas e as pastas.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui::{self, Align2, Button, Color32, FontId, Painter, Rect, Role, Sense, Shape, Stroke, TextStyle, Ui, WidgetInfo, pos2, vec2};

use super::pascraft_icons::{self as icons, Tool};
use super::pascraft_new_unit_view::Kind as NewKind;
use super::pascraft_theme as theme;
use super::pascraft_widgets::bold;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_build_modes::Platform;
use crate::model::pascraft_files;
use crate::model::pascraft_project::Project;
use crate::model::pascraft_project_list::{relative, same_path};
use crate::model::pascraft_shortcuts::Shortcut;

/// O que depende de uma janela ou de uma pergunta, que ficam com a tela principal.
#[derive(Debug, Clone, PartialEq)]
pub enum Wish {
    NewProject,
    AddProject,
    RemoveProject(PathBuf),
    /// Vai para este projeto do grupo.
    Switch(PathBuf),
    OpenGroup,
    SaveGroup,
    SaveGroupAs,
    Close,
    Options,
    Rename(PathBuf),
    RenameProject(PathBuf),
    Remove(PathBuf),
    /// Uma unit ou um formulário no projeto ativo.
    New(NewKind),
    AddUnits,
}

#[derive(Default)]
pub struct PasCraftProjectTree {
    /// Os itens que a pessoa abriu ou fechou, ao contrário do costume de cada um.
    changed: HashSet<String>,
}

#[derive(Default)]
struct Folder {
    folders: BTreeMap<String, Folder>,
    files: Vec<PathBuf>,
}

impl Folder {
    /// As pastas do projeto. Uma de fora dele fica inteira em um item só.
    fn of(project: &Project) -> Self {
        let mut root = Self::default();
        for unit in &project.units {
            let path = relative("", project.folder(), unit);
            let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
            let outside = path.starts_with("..") || Path::new(&path).is_absolute();
            let mut folder = &mut root;
            if outside {
                let parent = Path::new(&path).parent().unwrap_or(Path::new("")).display().to_string();
                folder = folder.folders.entry(parent.replace('/', "\\")).or_default();
            } else {
                for part in parent.split('/').filter(|p| !p.is_empty() && *p != ".") {
                    // O Windows não distingue maiúsculas
                    let same = folder.folders.keys().find(|k| k.to_lowercase() == part.to_lowercase()).cloned();
                    folder = folder.folders.entry(same.unwrap_or_else(|| part.to_owned())).or_default();
                }
            }
            folder.files.push(unit.clone());
        }
        root
    }
}

struct Row<'a> {
    depth: usize,
    /// None: não tem nada dentro.
    open: Option<bool>,
    selected: bool,
    strong: bool,
    weak: bool,
    text: &'a str,
}

fn row(ui: &mut Ui, row: Row, draw: impl FnOnce(&Painter, Rect)) -> eframe::egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::TreeItem, ui.is_enabled(), row.selected, row.text));
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if row.selected {
        painter.rect_filled(rect, 4.0, theme::selected());
    } else if response.hovered() {
        painter.rect_filled(rect, 4.0, theme::raised());
    }
    let left = rect.left() + row.depth as f32 * 14.0;
    let y = rect.center().y;
    if let Some(open) = row.open {
        let points = match open {
            true => vec![pos2(left + 3.0, y - 2.0), pos2(left + 7.0, y + 2.0), pos2(left + 11.0, y - 2.0)],
            false => vec![pos2(left + 5.0, y - 4.0), pos2(left + 9.0, y), pos2(left + 5.0, y + 4.0)],
        };
        painter.add(Shape::line(points, Stroke::new(1.3, theme::weak_text())));
    }
    draw(&painter, Rect::from_center_size(pos2(left + 23.0, y), vec2(16.0, 16.0)));
    let usual = TextStyle::Button.resolve(ui.style());
    let font: FontId = if row.strong { bold(usual.size) } else { usual };
    let color: Color32 = if row.weak { theme::weak_text() } else { theme::text() };
    painter.text(pos2(left + 36.0, y), Align2::LEFT_CENTER, row.text, font, color);
    response
}

/// O que o botão ⋯ e o clique direito no grupo oferecem.
pub fn group_menu(ui: &mut Ui, workspace: &PasCraftWorkspace, wishes: &mut Vec<Wish>, commands: &mut Vec<Command>) {
    let has_project = !workspace.group.projects.is_empty();
    let busy = workspace.is_building() || workspace.is_running();
    let mut item = |ui: &mut Ui, text: &str, enabled: bool, wish: Wish| {
        if ui.add_enabled(enabled, Button::new(text)).clicked() {
            wishes.push(wish);
            ui.close();
        }
    };
    item(ui, "Adicionar projeto novo...", true, Wish::NewProject);
    item(ui, "Adicionar projeto existente...", true, Wish::AddProject);
    ui.separator();
    item(ui, "Abrir grupo...", true, Wish::OpenGroup);
    item(ui, "Salvar grupo", has_project, Wish::SaveGroup);
    item(ui, "Salvar grupo como...", has_project, Wish::SaveGroupAs);
    ui.separator();
    if ui.add_enabled(has_project && !busy, Button::new("Compilar todos")).clicked() {
        commands.push(Command::CompileGroup);
        ui.close();
    }
    item(ui, "Opções do projeto...", workspace.project.is_some(), Wish::Options);
    ui.separator();
    item(ui, "Fechar tudo", has_project && !workspace.is_building(), Wish::Close);
}

fn copy_items(ui: &mut Ui, items: &[(&str, &Path)]) {
    for (text, path) in items {
        if ui.button(*text).on_hover_text(path.display().to_string()).clicked() {
            ui.ctx().copy_text(path.display().to_string());
            ui.close();
        }
    }
}

/// O clique direito em um projeto, na ordem do menu do Delphi.
fn project_menu(
    ui: &mut Ui,
    workspace: &PasCraftWorkspace,
    project: &Project,
    active: bool,
    wishes: &mut Vec<Wish>,
    commands: &mut Vec<Command>,
) {
    let shortcuts = &workspace.options.options.shortcuts;
    let ready = !workspace.is_building() && !workspace.is_running();
    let file = &project.file;
    let has_lpi = *file != project.main;
    let list = &workspace.group.projects;
    let place = list.iter().position(|p| same_path(p, file));
    let last = list.len().saturating_sub(1);
    // As teclas valem para o projeto ativo
    let keys = |shortcut: Shortcut| if active { shortcuts.label(shortcut) } else { String::new() };
    let mut run = |ui: &mut Ui, text: &str, keys: String, enabled: bool, command: Command| {
        let item = ui.add_enabled(enabled, Button::new(text).shortcut_text(keys));
        if item.clicked() {
            commands.push(command);
            ui.close();
        }
        item
    };
    let one = |rebuild: bool| match (active, rebuild) {
        (true, false) => Command::Compile,
        (true, true) => Command::Build,
        _ => Command::CompileProjects { projects: vec![file.clone()], rebuild },
    };
    run(ui, "Compilar", keys(Shortcut::Compile), ready, one(false));
    run(ui, "Compilar tudo (Build)", keys(Shortcut::Build), ready, one(true))
        .on_hover_text("Refaz todas as units, mesmo as que não mudaram");
    run(ui, "Limpar (Clean)", String::new(), ready, Command::CleanProject(file.clone()))
        .on_hover_text("Apaga o executável e as units compiladas desta configuração e plataforma");
    let following = place.map(|at| list[at..].to_vec()).filter(|list| list.len() > 1);
    ui.add_enabled_ui(ready && following.is_some(), |ui| {
        ui.menu_button("A partir daqui", |ui| {
            let projects = following.unwrap_or_default();
            let compile = |rebuild| Command::CompileProjects { projects: projects.clone(), rebuild };
            run(ui, "Compilar este e os de baixo", String::new(), true, compile(false));
            run(ui, "Compilar tudo deste e dos de baixo", String::new(), true, compile(true));
        });
    });
    ui.separator();
    let first = "Torne o projeto ativo antes";
    run(ui, "Depurar", keys(Shortcut::Debug), ready && active, Command::Debug).on_disabled_hover_text(first);
    run(ui, "Executar sem depurar", keys(Shortcut::Run), ready && active, Command::Run)
        .on_disabled_hover_text(first);
    ui.separator();
    let step = |up| Command::MoveProject { project: file.clone(), up };
    run(ui, "Compilar antes", String::new(), place.is_some_and(|at| at > 0), step(true))
        .on_hover_text("Sobe o projeto na lista do grupo");
    run(ui, "Compilar depois", String::new(), place.is_some_and(|at| at < last), step(false))
        .on_hover_text("Desce o projeto na lista do grupo");
    ui.separator();
    run(ui, "Mostrar no Explorer", String::new(), true, Command::ShowInExplorer(file.clone()));
    ui.menu_button("Copiar o caminho", |ui| {
        copy_items(ui, &[("Do projeto", file), ("Da pasta", project.folder()), ("Do executável", &project.executable)]);
    });
    ui.separator();
    let mut ask = |ui: &mut Ui, text: &str, keys: String, enabled: bool, wish: Wish| {
        let item = ui.add_enabled(enabled, Button::new(text).shortcut_text(keys));
        if item.clicked() {
            wishes.push(wish);
            ui.close();
        }
    };
    ask(ui, "Adicionar unit existente...", String::new(), active && has_lpi, Wish::AddUnits);
    ui.add_enabled_ui(active && has_lpi, |ui| {
        ui.menu_button("Adicionar nova", |ui| {
            ask(ui, "Unit", keys(Shortcut::NewUnit), true, Wish::New(NewKind::Unit));
            ask(ui, "Formulário", keys(Shortcut::NewForm), true, Wish::New(NewKind::Form));
            let can_inherit = !workspace.form_parents().is_empty();
            ask(ui, "Formulário herdado", String::new(), can_inherit, Wish::New(NewKind::Inherited));
            ask(ui, "Data module", String::new(), true, Wish::New(NewKind::DataModule));
        });
    });
    ask(ui, "Remover do grupo", String::new(), list.len() > 1, Wish::RemoveProject(file.clone()));
    ui.separator();
    run(ui, "Salvar tudo", keys(Shortcut::SaveAll), active, Command::SaveAll { overwrite: false });
    ask(ui, "Renomear...", String::new(), ready && has_lpi, Wish::RenameProject(file.clone()));
    ui.separator();
    ask(ui, "Tornar o projeto ativo", String::new(), !active, Wish::Switch(file.clone()));
    if active {
        run(ui, "Ver o código do programa", String::new(), true, Command::Open(project.main.clone()));
        let text = if list.len() > 1 { "Fechar tudo" } else { "Fechar projeto" };
        ask(ui, text, String::new(), !workspace.is_building(), Wish::Close);
    }
    ui.separator();
    ask(ui, "Opções do projeto...", keys(Shortcut::ProjectOptions), active && has_lpi, Wish::Options);
}

impl PasCraftProjectTree {
    fn is_open(&self, key: &str, usual: bool) -> bool {
        self.changed.contains(key) != usual
    }

    fn toggle(&mut self, key: String) {
        if !self.changed.remove(&key) {
            self.changed.insert(key);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, workspace: &mut PasCraftWorkspace, commands: &mut Vec<Command>) -> Vec<Wish> {
        let mut wishes = Vec::new();
        ui.spacing_mut().item_spacing.y = 1.0;
        let Some(open) = workspace.project.clone() else { return wishes };
        // Um programa sem .lpi não faz parte de um grupo
        let projects = match workspace.group.contains(&open.file) {
            true => workspace.group.projects.clone(),
            false => vec![open.file.clone()],
        };
        let name = workspace.group.name();
        let title = if projects.len() > 1 || workspace.group.file.is_some() { &name } else { "Grupo de projetos" };
        let root = Row { depth: 0, open: None, selected: false, strong: false, weak: false, text: title };
        let root = row(ui, root, |painter, rect| icons::tool(painter, rect, Tool::Group));
        root.context_menu(|ui| group_menu(ui, workspace, &mut wishes, commands));
        if let Some(file) = &workspace.group.file {
            root.on_hover_text(file.display().to_string());
        }
        for file in projects {
            if same_path(&file, &open.file) {
                self.project(ui, workspace, &open, true, &mut wishes, commands);
            } else if let Some(project) = workspace.neighbor(&file).cloned() {
                self.project(ui, workspace, &project, false, &mut wishes, commands);
            } else {
                let name = file.file_stem().unwrap_or_default().to_string_lossy();
                let text = format!("{name} (não encontrado)");
                let lost = Row { depth: 0, open: None, selected: false, strong: false, weak: true, text: &text };
                let lost = row(ui, lost, project_icon);
                lost.context_menu(|ui| {
                    if ui.button("Remover do grupo").clicked() {
                        ui.close();
                        wishes.push(Wish::RemoveProject(file.clone()));
                    }
                });
                lost.on_hover_text(file.display().to_string());
            }
        }
        wishes
    }

    fn project(
        &mut self,
        ui: &mut Ui,
        workspace: &PasCraftWorkspace,
        project: &Project,
        active: bool,
        wishes: &mut Vec<Wish>,
        commands: &mut Vec<Command>,
    ) {
        let key = project.file.display().to_string();
        let open = self.is_open(&key, active);
        let name = project.name();
        let line = Row { depth: 0, open: Some(open), selected: false, strong: active, weak: false, text: &name };
        let line = row(ui, line, project_icon);
        line.context_menu(|ui| project_menu(ui, workspace, project, active, wishes, commands));
        if line.double_clicked() && !active {
            wishes.push(Wish::Switch(project.file.clone()));
        } else if line.clicked() {
            self.toggle(key.clone());
        }
        let hint = if active { String::new() } else { "\nDois cliques: vai para este projeto".into() };
        line.on_hover_text(format!("{}{hint}", project.file.display()));
        if !open {
            return;
        }
        // Os modos e as plataformas são do projeto aberto, e um programa sem .lpi não os tem
        if active && project.file != project.main {
            let busy = workspace.is_building() || workspace.is_running();
            ui.add_enabled_ui(!busy, |ui| self.targets(ui, project, &key, commands));
        }
        let current = workspace.document().map(|d| d.path.clone());
        let mut files = Files { project, active, current, wishes, commands };
        self.folder(ui, &Folder::of(project), &key, 1, &mut files);
    }

    fn targets(&mut self, ui: &mut Ui, project: &Project, key: &str, commands: &mut Vec<Command>) {
        let modes = format!("{key}|modos");
        let open = self.is_open(&modes, false);
        let text = format!("Configurações ({})", project.mode);
        let line = Row { depth: 1, open: Some(open), selected: false, strong: false, weak: false, text: &text };
        if row(ui, line, |painter, rect| icons::tool(painter, rect, Tool::CompileAll)).clicked() {
            self.toggle(modes);
        }
        if open {
            for mode in &project.modes {
                let current = *mode == project.mode;
                let line = Row { depth: 2, open: None, selected: false, strong: current, weak: false, text: mode };
                let line = row(ui, line, |painter, rect| icons::tool(painter, rect, Tool::Compile));
                if line.clicked() && !current {
                    commands.push(Command::SetMode(mode.clone()));
                }
            }
            if project.modes.len() < 2 {
                let text = "Criar Debug e Release";
                let line = Row { depth: 2, open: None, selected: false, strong: false, weak: true, text };
                if row(ui, line, |painter, rect| icons::tool(painter, rect, Tool::New)).clicked() {
                    commands.push(Command::CreateModes);
                }
            }
        }
        let platforms = format!("{key}|plataformas");
        let open = self.is_open(&platforms, false);
        let text = format!("Plataformas ({})", project.platform.name());
        let line = Row { depth: 1, open: Some(open), selected: false, strong: false, weak: false, text: &text };
        if row(ui, line, |painter, rect| icons::tool(painter, rect, Tool::Platform)).clicked() {
            self.toggle(platforms);
        }
        if open {
            for platform in Platform::ALL {
                let current = platform == project.platform;
                let text = platform.name();
                let line = Row { depth: 2, open: None, selected: false, strong: current, weak: false, text };
                let line = row(ui, line, |painter, rect| icons::tool(painter, rect, Tool::Platform));
                if line.clicked() && !current {
                    commands.push(Command::SetPlatform(platform));
                }
            }
        }
    }

    fn folder(&mut self, ui: &mut Ui, folder: &Folder, key: &str, depth: usize, files: &mut Files) {
        for (name, inside) in &folder.folders {
            let key = format!("{key}|{name}");
            let open = self.is_open(&key, true);
            let line = Row { depth, open: Some(open), selected: false, strong: false, weak: false, text: name };
            if row(ui, line, |painter, rect| icons::tool(painter, rect, Tool::Folder)).clicked() {
                self.toggle(key.clone());
            }
            if open {
                self.folder(ui, inside, &key, depth + 1, files);
            }
        }
        for file in &folder.files {
            files.show(ui, file, depth);
        }
    }
}

struct Files<'a> {
    project: &'a Project,
    active: bool,
    current: Option<PathBuf>,
    wishes: &'a mut Vec<Wish>,
    commands: &'a mut Vec<Command>,
}

impl Files<'_> {
    fn show(&mut self, ui: &mut Ui, unit: &PathBuf, depth: usize) {
        let name = unit.file_name().unwrap_or_default().to_string_lossy();
        let main = *unit == self.project.main;
        let icon = match unit.with_extension("lfm").is_file() {
            _ if main => Tool::Program,
            true if is_module(ui, unit) => Tool::DataModule,
            true => Tool::Form,
            false => Tool::Unit,
        };
        let selected = self.current.as_ref() == Some(unit);
        let line = Row { depth, open: None, selected, strong: false, weak: false, text: &name };
        let line = row(ui, line, |painter, rect| icons::tool(painter, rect, icon));
        if line.clicked() {
            // O programa de outro projeto só abre com ele
            match main && !self.active {
                true => self.wishes.push(Wish::Switch(self.project.file.clone())),
                false => self.commands.push(Command::Open(unit.clone())),
            }
        }
        line.context_menu(|ui| {
            if ui.button("Mostrar no Explorer").clicked() {
                self.commands.push(Command::ShowInExplorer(unit.clone()));
                ui.close();
            }
            copy_items(ui, &[("Copiar o caminho", unit)]);
            if main || !self.active {
                return;
            }
            ui.separator();
            if ui.button("Renomear arquivo...").clicked() {
                self.wishes.push(Wish::Rename(unit.clone()));
                ui.close();
            }
            if ui.button("Remover do projeto...").clicked() {
                self.wishes.push(Wish::Remove(unit.clone()));
                ui.close();
            }
        });
    }
}

/// A unit é de um data module. O arquivo só é lido de novo quando muda.
fn is_module(ui: &Ui, unit: &Path) -> bool {
    let id = egui::Id::unique(("data-module", unit));
    let changed = std::fs::metadata(unit).and_then(|m| m.modified()).ok();
    if let Some((seen, module)) = ui.data(|d| d.get_temp::<(Option<SystemTime>, bool)>(id))
        && seen == changed
    {
        return module;
    }
    let text = pascraft_files::read_text(unit).unwrap_or_default().to_lowercase();
    let module = text.contains("class(tdatamodule)");
    ui.data_mut(|d| d.insert_temp(id, (changed, module)));
    module
}

fn project_icon(painter: &Painter, rect: Rect) {
    icons::tool(painter, rect, Tool::Project);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_folders_of_the_disk() {
        let units = ["C:\\p\\a.lpr", "C:\\p\\src\\b.pas", "C:\\p\\SRC\\sub\\c.pas", "C:\\comum\\d.pas", "D:\\x\\e.pas"];
        let project = Project { file: "C:\\p\\a.lpi".into(), units: units.map(PathBuf::from).to_vec(), ..Default::default() };
        let root = Folder::of(&project);
        assert_eq!(root.files, [PathBuf::from("C:\\p\\a.lpr")]);
        assert_eq!(root.folders.keys().collect::<Vec<_>>(), ["..\\comum", "D:\\x", "src"]);
        assert_eq!(root.folders["src"].folders["sub"].files.len(), 1);
    }
}
