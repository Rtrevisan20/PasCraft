//! View: a janela principal.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, RichText, Ui};

use super::pascraft_debug_view::PasCraftDebugView;
use super::pascraft_designer_view::PasCraftDesignerView;
use super::pascraft_editor_view::{EditorMarks, PasCraftEditorView};
use super::pascraft_find_view::{PasCraftFindView, show_results};
use super::pascraft_history_view::PasCraftHistoryView;
use super::pascraft_icons::Tool;
use super::pascraft_inspector_view::PasCraftInspectorView;
use super::pascraft_new_unit_view::{Kind as NewKind, PasCraftNewUnitView};
use super::pascraft_options_view::PasCraftOptionsView;
use super::pascraft_packages_view::PasCraftPackagesView;
use super::pascraft_paths_view::PasCraftPathsView;
use super::pascraft_rename_view::PasCraftRenameView;
use super::pascraft_shortcuts_view::pressed;
use super::pascraft_welcome_view::{Choice, PasCraftWelcomeView};
use super::pascraft_widgets::{
    bar, bold, card, file_icon, icon_button, list_row, primary_button, section, tab,
};
use super::{pascraft_icons as icons, pascraft_theme as theme};
use crate::controller::pascraft_assistant::Question;
use crate::controller::pascraft_debugger::Step;
use crate::controller::pascraft_designer::{Action, HostStatus};
use crate::controller::pascraft_lazarus::use_lazarus;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_options::{EditorOptions, Options};
use crate::model::pascraft_session::WindowState;
use crate::model::pascraft_shortcuts::Shortcut;

pub struct PasCraftMainView {
    pub workspace: PasCraftWorkspace,
    /// O editor do arquivo ativo.
    pub editor: PasCraftEditorView,
    /// O do outro lado, com o editor dividido.
    other_editor: PasCraftEditorView,
    /// O arquivo ativo estava no lado direito no último quadro.
    active_right: bool,
    /// A parte da largura que fica com o lado esquerdo.
    split_at: f32,
    welcome: PasCraftWelcomeView,
    /// A aba de boas-vindas existe.
    welcome_tab: bool,
    /// E é ela que está na tela.
    on_welcome: bool,
    last_active: Option<u64>,
    designer: PasCraftDesignerView,
    inspector: PasCraftInspectorView,
    debug: PasCraftDebugView,
    pub packages: PasCraftPackagesView,
    pub options: PasCraftOptionsView,
    pub new_unit: PasCraftNewUnitView,
    pub rename: PasCraftRenameView,
    pub paths: PasCraftPathsView,
    /// Onde estão as abas dos documentos, no último quadro.
    pub tab_places: Vec<egui::Rect>,
    pub history: PasCraftHistoryView,
    /// O documento que mostra o histórico no lugar do código.
    history_of: Option<u64>,
    /// As opções que a janela já usa.
    applied: Option<Options>,
    /// Os atalhos apertados neste quadro.
    keys: Vec<Shortcut>,
    /// Quadros até refazer a moldura da janela, depois de trocar o tema.
    refresh_frame: u8,
    tool: Option<String>,
    palette_filter: String,
    window_title: String,
    pub find: PasCraftFindView,
    /// O painel de baixo mostra a busca, e não as mensagens.
    show_results: bool,
    session_saved: Instant,
}

/// Mostra o atalho com o mouse em cima, se houver um.
fn with_hint(button: egui::Response, hint: &str) -> egui::Response {
    if hint.is_empty() { button } else { button.on_hover_text(hint) }
}

fn ask(text: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title("PasCraft")
        .set_description(text)
        .set_buttons(rfd::MessageButtons::YesNo)
        .set_level(rfd::MessageLevel::Warning)
        .show()
        == rfd::MessageDialogResult::Yes
}

/// Para onde vai a aba arrastada. Só troca quando, já no lugar novo, ela fica debaixo do
/// mouse: sem isso, duas abas de larguras diferentes trocariam sem parar.
fn tab_target(places: &[egui::Rect], from: usize, x: f32) -> Option<usize> {
    let width = places[from].width();
    let right = (from + 1..places.len()).rev().find(|&to| x > places[to].right() - width);
    right.or_else(|| (0..from).find(|&to| x < places[to].left() + width))
}

impl PasCraftMainView {
    pub fn new(ctx: &egui::Context, workspace: PasCraftWorkspace) -> Self {
        // Os atalhos do egui atrapalhariam os da IDE
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let empty = workspace.documents.is_empty();
        let mut view = Self {
            workspace,
            editor: PasCraftEditorView::default(),
            other_editor: PasCraftEditorView::default(),
            active_right: false,
            split_at: 0.5,
            welcome: PasCraftWelcomeView::default(),
            welcome_tab: empty,
            on_welcome: empty,
            last_active: None,
            designer: PasCraftDesignerView::default(),
            inspector: PasCraftInspectorView::default(),
            debug: PasCraftDebugView::default(),
            packages: PasCraftPackagesView::default(),
            new_unit: PasCraftNewUnitView::default(),
            rename: PasCraftRenameView::default(),
            paths: PasCraftPathsView::default(),
            tab_places: Vec::new(),
            history: PasCraftHistoryView::default(),
            history_of: None,
            options: PasCraftOptionsView::default(),
            applied: None,
            keys: Vec::new(),
            refresh_frame: 0,
            tool: None,
            palette_filter: String::new(),
            window_title: String::new(),
            find: PasCraftFindView::default(),
            show_results: false,
            session_saved: Instant::now(),
        };
        view.apply_options(ctx);
        view
    }

    /// Aplica e guarda as opções que mudaram.
    fn apply_options(&mut self, ctx: &egui::Context) {
        let manager = &mut self.workspace.options;
        let old = self.applied.as_ref();
        if old != Some(&manager.options) {
            manager.options.fix();
            let new = &manager.options;
            if old.map(|o| o.palette()) != Some(new.palette()) {
                theme::apply_colors(ctx, new.palette());
                self.refresh_frame = 3;
            }
            if old.map(|o| &o.editor.font) != Some(&new.editor.font)
                && let Err(error) = theme::apply_font(ctx, new.editor.font.as_deref())
            {
                self.workspace.messages.push(Message::new(Severity::Warning, error));
            }
            ctx.set_zoom_factor(new.zoom);
            self.applied = Some(new.clone());
            ctx.request_repaint();
        }
        // O Windows nem sempre redesenha a barra de título com o tema novo. Mudar a moldura obriga
        if self.refresh_frame > 0 {
            self.refresh_frame -= 1;
            if self.refresh_frame == 0 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
            }
            ctx.request_repaint();
        }
        // Só no fim de um arraste, para não gravar a cada quadro
        if !ctx.input(|i| i.pointer.any_down())
            && let Err(error) = self.workspace.options.save()
        {
            self.workspace.messages.push(Message::new(Severity::Error, error));
        }
    }

    /// Canto do formulário na janela.
    pub fn form_origin(&self) -> Option<egui::Pos2> {
        self.designer.origin
    }

    /// Arma um componente da paleta para o próximo clique no formulário.
    pub fn choose_tool(&mut self, class: &str) {
        self.tool = Some(class.to_owned());
    }

    /// Verdadeiro se nada se perde ou se a pessoa aceitou descartar.
    fn can_discard(&self) -> bool {
        !self.workspace.any_modified()
            || ask("Há mudanças que não foram salvas. Descartar todas?")
    }

    fn new_project(&self) -> Option<PathBuf> {
        self.can_discard().then(|| {
            rfd::FileDialog::new()
                .set_title("Novo projeto: escolha uma pasta vazia")
                .add_filter("Projeto do Lazarus", &["lpi"])
                .set_file_name("project1.lpi")
                .save_file()
        })?
    }

    fn open(&self) -> Option<PathBuf> {
        let file = rfd::FileDialog::new()
            .add_filter("Projetos e código", &["lpi", "lpr", "pas", "pp", "inc", "lfm"])
            .add_filter("Todos", &["*"])
            .pick_file()?;
        let project = file.with_extension("lpi");
        // Abrir um projeto fecha os arquivos do anterior
        let replaces = file.extension().is_some_and(|e| e == "lpi" || e == "lpr") && project.is_file();
        (!replaces || self.can_discard()).then_some(file)
    }

    fn toolbar(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let keys = self.keys.clone();
        let shortcuts = self.workspace.options.options.shortcuts.clone();
        // Sem espaço para tudo, os botões de arquivo ficam só com o ícone; depois, quase todos
        let menus = self.workspace.plugins.plugins.iter().any(|p| !p.menu.is_empty());
        let room = ui.available_width() - if menus { 80.0 } else { 0.0 };
        let (narrow, tiny) = (room < 1120.0, room < 920.0);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            let button = |ui: &mut Ui, icon: Tool, text: &str, enabled: bool, shortcut| {
                let hint = format!("{text}  {}", shortcuts.label(shortcut));
                let file = matches!(icon, Tool::New | Tool::Open | Tool::Save | Tool::SaveAll);
                let text = if tiny || narrow && file { "" } else { text };
                let response = ui.add_enabled_ui(enabled, |ui| {
                    icon_button(ui, false, text, |painter, rect| icons::tool(painter, rect, icon))
                });
                let clicked = response.inner.on_hover_text(hint.trim_end()).clicked();
                clicked || (keys.contains(&shortcut) && enabled)
            };
            let has_document = self.workspace.document().is_some();
            if button(ui, Tool::New, "Novo projeto", true, Shortcut::NewProject) {
                commands.extend(self.new_project().map(Command::NewProject));
            }
            let has_project = self.workspace.project.is_some();
            ui.add_enabled_ui(has_project, |ui| ui.menu_button("+", |ui| self.new_menu(ui, commands)))
                .inner
                .response
                .on_hover_text("Nova unit ou formulário no projeto");
            for (shortcut, kind) in
                [(Shortcut::NewUnit, NewKind::Unit), (Shortcut::NewForm, NewKind::Form)]
            {
                if has_project && keys.contains(&shortcut) {
                    self.new_unit.open(kind, &self.workspace);
                }
            }
            if button(ui, Tool::Open, "Abrir...", true, Shortcut::Open) {
                commands.extend(self.open().map(Command::Open));
            }
            ui.menu_button("▼", |ui| self.recent(ui, commands))
                .response
                .on_hover_text("Projetos recentes");
            if button(ui, Tool::SaveAll, "Salvar tudo", has_document, Shortcut::SaveAll) {
                commands.push(Command::SaveAll { overwrite: false });
            }
            if button(ui, Tool::Save, "Salvar", has_document, Shortcut::Save) {
                commands.push(Command::Save { overwrite: false });
            }
            ui.separator();
            let busy = self.workspace.is_building();
            let running = self.workspace.is_running();
            let can_build = has_document && !busy && !running;
            if button(ui, Tool::Compile, "Compilar", can_build, Shortcut::Compile) {
                commands.push(Command::Compile);
            }
            let debugger = self.workspace.debugger.as_ref();
            let can_debug = can_build || debugger.is_some_and(|d| d.is_paused());
            let text = if debugger.is_some() { "Continuar" } else { "Depurar" };
            if button(ui, Tool::Debug, text, can_debug, Shortcut::Debug) {
                commands.push(Command::Debug);
            }
            let run = ui.add_enabled_ui(can_build, |ui| primary_button(ui, "Executar", true)).inner;
            let hint = shortcuts.label(Shortcut::Run);
            if with_hint(run, &hint).clicked() || (keys.contains(&Shortcut::Run) && can_build) {
                commands.push(Command::Run);
            }
            for (shortcut, command) in [
                (Shortcut::StepOut, Command::Step(Step::Out)),
                (Shortcut::StepOver, Command::Step(Step::Over)),
                (Shortcut::StepInto, Command::Step(Step::Into)),
                (Shortcut::Pause, Command::Step(Step::Pause)),
                (Shortcut::RunToCursor, Command::RunToCursor),
            ] {
                if debugger.is_some() && keys.contains(&shortcut) {
                    commands.push(command);
                }
            }
            if button(ui, Tool::Stop, "Parar", busy || running, Shortcut::Stop) {
                commands.push(Command::Stop);
            }
            ui.separator();
            let packages = icon_button(ui, false, if tiny { "" } else { "Pacotes" }, |painter, rect| {
                icons::tool(painter, rect, Tool::Packages);
            });
            if packages.on_hover_text("Instalar componentes e plugins").clicked()
                || keys.contains(&Shortcut::Packages)
            {
                self.packages.open = true;
            }
            let options = icon_button(ui, false, "", |painter, rect| {
                icons::tool(painter, rect, Tool::Options);
            });
            if options.on_hover_text("Opções: temas, cores, fonte, atalhos").clicked()
                || keys.contains(&Shortcut::Options)
            {
                self.options.open = !self.options.open;
            }
            let plugins = &self.workspace.plugins.plugins;
            if plugins.iter().any(|p| !p.menu.is_empty()) {
                ui.menu_button("Plugins", |ui| {
                    for plugin in plugins.iter().filter(|p| !p.menu.is_empty()) {
                        ui.label(RichText::new(&plugin.manifest.name).small().color(theme::weak_text()));
                        for item in &plugin.menu {
                            if ui.button(&item.title).clicked() {
                                commands.push(Command::PluginMenu {
                                    plugin: plugin.file.clone(),
                                    id: item.id.clone(),
                                });
                            }
                        }
                    }
                });
            }
            if busy {
                ui.spinner();
            }
        });
    }

    fn tabs(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        if self.keys.contains(&Shortcut::Close) {
            if self.on_welcome {
                self.welcome_tab = false;
            } else if let Some(active) = self.workspace.active {
                self.close(active, commands);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let split = self.workspace.split.is_some();
            if self.workspace.active.is_some() && !self.on_welcome {
                let hint = if split { "Voltar a um editor só" } else { "Dividir o editor em dois" };
                let keys = self.workspace.options.options.shortcuts.label(Shortcut::Split);
                let button = icon_button(ui, split, "", |painter, rect| {
                    icons::tool(painter, rect, Tool::Split);
                });
                let clicked = button.on_hover_text(format!("{hint}  {keys}").trim_end()).clicked();
                if clicked || self.keys.contains(&Shortcut::Split) {
                    commands.push(Command::Split);
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                self.tab_strip(ui, commands);
            });
        });
    }

    fn tab_strip(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        theme::scroll_over(ui);
        egui::ScrollArea::horizontal().id_salt("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.welcome_tab {
                    let (tab, close) = tab(ui, self.on_welcome, "Boas-vindas", true);
                    if tab.clicked() {
                        self.on_welcome = true;
                    }
                    if close || tab.middle_clicked() {
                        self.welcome_tab = false;
                    }
                }
                let mut places = Vec::new();
                let mut dragged = None;
                for (index, document) in self.workspace.documents.iter().enumerate() {
                    let mark = if self.workspace.is_modified(document) { "*" } else { "" };
                    let title = format!("{mark}{}", document.name());
                    let active = !self.on_welcome && self.workspace.active == Some(index);
                    let id = document.id;
                    // Fixo: um id pela ordem mudaria no meio do arraste
                    let scope = egui::UiBuilder::new().scope_id(egui::Id::unique(("tab", id)));
                    let (tab, close) = ui.scope_builder(scope, |ui| tab(ui, active, &title, true)).inner;
                    places.push(tab.rect);
                    if tab.drag_started() {
                        commands.push(Command::Activate(index));
                    }
                    if tab.dragged() {
                        dragged = tab.interact_pointer_pos().map(|pos| (index, pos.x));
                        tab.scroll_to_me(None);
                    }
                    let tab = tab.on_hover_text(document.path.display().to_string());
                    if tab.clicked() {
                        commands.push(Command::Activate(index));
                    }
                    if close || tab.middle_clicked() {
                        self.close(index, commands);
                    }
                }
                if let Some((from, x)) = dragged {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    if let Some(to) = tab_target(&places, from, x) {
                        commands.push(Command::MoveTab { from, to });
                    }
                }
                self.tab_places = places;
            });
        });
    }

    fn close(&self, index: usize, commands: &mut Vec<Command>) {
        let document = &self.workspace.documents[index];
        let question = format!("{} tem mudanças que não foram salvas. Descartar?", document.name());
        if !self.workspace.is_modified(document) || ask(&question) {
            commands.push(Command::Close(index));
        }
    }

    fn new_menu(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let shortcuts = self.workspace.options.options.shortcuts.clone();
        let items = [
            ("Unit", NewKind::Unit, shortcuts.label(Shortcut::NewUnit)),
            ("Formulário", NewKind::Form, shortcuts.label(Shortcut::NewForm)),
            ("Formulário herdado", NewKind::Inherited, String::new()),
        ];
        let can_inherit = !self.workspace.form_origins().is_empty();
        for (text, kind, keys) in items {
            let button = egui::Button::new(text).shortcut_text(keys);
            let enabled = kind != NewKind::Inherited || can_inherit;
            if ui.add_enabled(enabled, button).clicked() {
                self.new_unit.open(kind, &self.workspace);
                ui.close();
            }
        }
        ui.separator();
        if ui.button("Adicionar unit existente...").clicked() {
            ui.close();
            let folder = self.workspace.project.as_ref().map(|p| p.folder().to_owned());
            let files = rfd::FileDialog::new()
                .add_filter("Units em Pascal", &["pas", "pp"])
                .set_directory(folder.unwrap_or_default())
                .pick_files();
            commands.extend(files.map(Command::AddUnits));
        }
    }

    fn project(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let Some(project) = &self.workspace.project else {
            ui.label(RichText::new("Nenhum projeto aberto.").color(theme::weak_text()));
            return;
        };
        ui.label(RichText::new(project.name()).font(bold(14.0)));
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let active = self.workspace.document().map(|d| &d.path);
        let mut rename = None;
        for unit in &project.units {
            let name = unit.file_name().unwrap_or_default().to_string_lossy();
            let form = unit.with_extension("lfm").is_file();
            let row = list_row(ui, active == Some(unit), &name, |painter, rect| {
                if form {
                    icons::component(painter, rect, "TPanel");
                } else {
                    file_icon(painter, rect, theme::weak_text());
                }
            });
            if row.clicked() {
                commands.push(Command::Open(unit.clone()));
            }
            if *unit == project.main {
                continue;
            }
            row.context_menu(|ui| {
                if ui.button("Renomear arquivo...").clicked() {
                    rename = Some(unit.clone());
                    ui.close();
                }
                if ui.button("Remover do projeto...").clicked() {
                    ui.close();
                    let text = format!(
                        "Tirar {name} do projeto?\n\nEla sai do programa principal e fecha no \
                         editor. Os arquivos continuam no disco."
                    );
                    if ask(&text) {
                        commands.push(Command::RemoveUnit(unit.clone()));
                    }
                }
            });
        }
        if let Some(unit) = rename {
            self.rename.open_unit(unit);
        }
    }

    fn project_list(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        egui::ScrollArea::vertical().id_salt("project").auto_shrink(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                section(ui, "Projeto");
                if self.workspace.project.is_some() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button("+ Novo", |ui| self.new_menu(ui, commands));
                        let hint = "Onde procurar units: Library Path e pastas do projeto";
                        if ui.button("Pastas").on_hover_text(hint).clicked() {
                            self.paths.open(&self.workspace);
                        }
                    });
                }
            });
            self.project(ui, commands);
        });
    }

    fn palette(&mut self, ui: &mut Ui) {
        section(ui, "Componentes");
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.palette_filter)
                .hint_text("Procurar")
                .desired_width(f32::INFINITY),
        );
        let filter = self.palette_filter.trim().to_lowercase();
        let palette = &self.workspace.designer.palette;
        let mut pages: Vec<&str> = Vec::new();
        for item in palette {
            if !pages.contains(&item.page.as_str()) {
                pages.push(&item.page);
            }
        }
        let tool = &mut self.tool;
        for (index, page) in pages.into_iter().enumerate() {
            let items: Vec<_> = palette
                .iter()
                .filter(|i| i.page == page && i.class.to_lowercase().contains(&filter))
                .collect();
            if items.is_empty() {
                continue;
            }
            let mut header = egui::CollapsingHeader::new(page).default_open(index == 0);
            if !filter.is_empty() {
                header = header.open(Some(true));
            }
            header.show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.spacing_mut().button_padding.y = 3.0;
                for item in items {
                    let selected = tool.as_ref() == Some(&item.class);
                    let name = item.class.strip_prefix('T').unwrap_or(&item.class);
                    let button = icon_button(ui, selected, name, |painter, rect| {
                        icons::component(painter, rect, &item.class);
                    });
                    if button.on_hover_text(&item.class).clicked() {
                        *tool = if selected { None } else { Some(item.class.clone()) };
                    }
                }
            });
        }
        ui.add_space(8.0);
        let help = "Escolha um e clique no formulário.";
        ui.label(RichText::new(help).small().color(theme::weak_text()));
    }

    /// As mensagens e, depois de procurar no projeto, os resultados.
    fn bottom(&mut self, ui: &mut Ui, searched: bool, commands: &mut Vec<Command>) {
        if searched {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.show_results, true, "Resultados");
                ui.selectable_value(&mut self.show_results, false, "Mensagens");
                if self.workspace.search.is_running() {
                    ui.spinner();
                }
                if ui.small_button("×").on_hover_text("Fechar os resultados").clicked() {
                    commands.push(Command::ClearSearch);
                }
            });
        }
        match &self.workspace.search.results {
            Some(results) if self.show_results => show_results(ui, results, commands),
            _ => self.messages(ui, commands),
        }
    }

    fn messages(&self, ui: &mut Ui, commands: &mut Vec<Command>) {
        egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            for message in &self.workspace.messages {
                let place = message.file.as_ref().map(|file| {
                    let name = file.file_name().unwrap_or_default().to_string_lossy();
                    format!("{name}({},{}) ", message.line, message.column)
                });
                let text = format!("{}{}", place.unwrap_or_default(), message.text);
                let text = RichText::new(text).color(theme::severity_color(message.severity));
                match &message.file {
                    Some(file) => {
                        if ui.selectable_label(false, text).clicked() {
                            commands.push(Command::GoTo {
                                file: file.clone(),
                                line: message.line,
                                column: message.column,
                            });
                        }
                    }
                    None => {
                        ui.label(text);
                    }
                }
            }
        });
    }

    fn status(&self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let designer = &self.workspace.designer;
        let form_open = self.workspace.document().is_some_and(|d| d.show_form);
        let problem = match &designer.status {
            HostStatus::Stopped(reason) if form_open => Some(reason.as_str()),
            _ if designer.stuck() => Some("O designer não está respondendo."),
            _ => None,
        };
        ui.horizontal(|ui| {
            if let Some(problem) = problem {
                ui.colored_label(theme::warning(), problem);
                if ui.button("Reiniciar o designer").clicked() {
                    commands.push(Command::Design(Action::Restart));
                }
            } else if !self.workspace.status.is_empty() {
                ui.label(&self.workspace.status);
            } else {
                ui.label(&designer.message);
            }
            if let Some(document) = self.workspace.document().filter(|d| !d.show_form) {
                let cursor = document.buffer.cursor();
                let here = document.problems.iter().find(|p| p.line == cursor.line + 1);
                if let Some(problem) = here
                    && self.workspace.status.is_empty()
                {
                    ui.colored_label(theme::severity_color(problem.severity), &problem.text);
                }
                let line = &document.buffer.lines()[cursor.line];
                let column = line[..cursor.byte].chars().count() + 1;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("Linha {}, coluna {column}", cursor.line + 1));
                    ui.add_space(12.0);
                    if document.buffer.read_only {
                        ui.label(RichText::new("Somente leitura").color(theme::weak_text()));
                    }
                    let count = |severity| {
                        document.problems.iter().filter(|p| p.severity == severity).count()
                    };
                    for (severity, one, many) in [
                        (Severity::Warning, "aviso", "avisos"),
                        (Severity::Error, "erro", "erros"),
                    ] {
                        let count = count(severity);
                        if count > 0 {
                            let word = if count == 1 { one } else { many };
                            let color = theme::severity_color(severity);
                            ui.colored_label(color, format!("{count} {word}"));
                        }
                    }
                });
            }
        });
    }

    fn find_bar(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let code = self.workspace.document().is_some_and(|d| !d.show_form);
        let has = |shortcut| self.keys.contains(&shortcut);
        let (find, replace, project) =
            (has(Shortcut::Find), has(Shortcut::Replace), has(Shortcut::FindInProject));
        if code && (find || replace) || project && self.workspace.document().is_some() {
            let selected = self.workspace.document().map(|d| d.buffer.selected_text());
            let selected = selected.filter(|t| code && !t.is_empty() && !t.contains('\n'));
            self.find.open(selected, replace, project);
        }
        let PasCraftWorkspace { documents, active, options, .. } = &mut self.workspace;
        let document = active.and_then(|i| documents.get_mut(i)).filter(|d| !d.show_form);
        let shortcuts = &options.options.shortcuts;
        let outcome = self.find.show(ui, document, &self.keys, shortcuts, commands, ask);
        if outcome.moved {
            self.workspace.status.clear();
            self.editor.scroll_to_cursor();
        }
        if let Some(status) = outcome.status {
            self.workspace.status = status;
        }
    }

    pub fn show_welcome(&mut self) {
        (self.welcome_tab, self.on_welcome) = (true, true);
    }

    fn recent(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        if ui.button("Página de boas-vindas").clicked() {
            self.show_welcome();
        }
        ui.separator();
        let recent = self.workspace.session.recent();
        if recent.is_empty() {
            ui.label(RichText::new("Nenhum projeto recente.").color(theme::weak_text()));
        }
        for project in recent {
            let name = project.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let button = ui.button(name).on_hover_text(project.display().to_string());
            if button.clicked() && self.can_discard() {
                commands.push(Command::Open(project));
            }
        }
    }

    /// Sem o Lazarus não dá para compilar nem desenhar formulários.
    fn lazarus_banner(&mut self, ui: &mut Ui) {
        let problem = self.workspace.lazarus_problem.clone().unwrap_or_default();
        ui.add_space(6.0);
        ui.colored_label(theme::warning(), problem);
        ui.label("O PasCraft usa o compilador e os componentes do Lazarus de 64 bits, versão 4.8.");
        ui.horizontal(|ui| {
            if ui.button("Escolher a pasta do Lazarus...").clicked()
                && let Some(folder) = rfd::FileDialog::new().pick_folder()
            {
                self.workspace.choose_lazarus(&folder);
            }
            ui.hyperlink_to("Baixar o Lazarus", "https://www.lazarus-ide.org/");
            if ui.button("Procurar de novo").clicked() {
                let folder = use_lazarus(None);
                self.workspace.choose_lazarus(&folder);
            }
        });
        ui.add_space(6.0);
    }

    fn welcome(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        match self.welcome.show(ui, &mut self.workspace) {
            Some(Choice::New) => commands.extend(self.new_project().map(Command::NewProject)),
            Some(Choice::Open) => commands.extend(self.open().map(Command::Open)),
            Some(Choice::Recent(file)) => {
                if self.can_discard() {
                    commands.push(Command::Open(file));
                }
            }
            Some(Choice::Forget(file)) => commands.push(Command::ForgetProject(file)),
            None => {}
        }
    }

    fn center(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let Some(active) = self.workspace.active.filter(|_| !self.on_welcome) else {
            self.welcome(ui, commands);
            return;
        };
        let split = self.workspace.split;
        let active_right = split.is_some_and(|s| s.active_right);
        // Cada lado guarda a própria lista de sugestões e a coluna do cursor
        if active_right != self.active_right {
            std::mem::swap(&mut self.editor, &mut self.other_editor);
            self.active_right = active_right;
        }
        let full = ui.available_rect_before_wrap();
        let (full, below) = full.split_top_bottom_at_y(full.bottom() - 28.0);
        self.pages(ui, below, commands);
        let Some(split) = split else {
            self.pane(ui, full, false, Some(active), commands);
            return;
        };
        const BAR: f32 = 6.0;
        let middle = full.left() + full.width() * self.split_at;
        let bar = egui::Rect::from_x_y_ranges(middle - BAR / 2.0..=middle + BAR / 2.0, full.y_range());
        let drag = ui.interact(bar, ui.scope_id().with("split"), egui::Sense::click_and_drag());
        if let Some(pos) = drag.interact_pointer_pos().filter(|_| drag.dragged()) {
            self.split_at = ((pos.x - full.left()) / full.width()).clamp(0.15, 0.85);
            ui.ctx().request_repaint();
        }
        if drag.double_clicked() {
            self.split_at = 0.5;
        }
        let drag = drag.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let busy = drag.hovered() || drag.dragged();
        ui.painter().rect_filled(bar, 0.0, if busy { theme::accent() } else { theme::chrome() });

        let left = full.with_max_x(bar.left());
        let right = full.with_min_x(bar.right());
        let other = split.other.and_then(|id| self.workspace.index_of(id));
        for (area, on_right) in [(left, false), (right, true)] {
            let focused = on_right == active_right;
            let index = if focused { Some(active) } else { other };
            let title = index.map_or(String::new(), |i| self.workspace.documents[i].name());
            let (head, body) = area.split_top_bottom_at_y(area.top() + 24.0);
            let color = if focused { theme::accent() } else { theme::weak_text() };
            let painter = ui.painter().with_clip_rect(head.intersect(ui.clip_rect()));
            painter.text(
                head.left_center() + egui::vec2(12.0, 0.0),
                egui::Align2::LEFT_CENTER,
                title,
                egui::TextStyle::Button.resolve(ui.style()),
                color,
            );
            // Antes do conteúdo: o mesmo clique já vale para o lado que ganhou o foco
            let pressed = ui.rect_contains_pointer(area) && ui.input(|i| i.pointer.any_pressed());
            if !focused && index.is_some() && pressed {
                commands.push(Command::FocusOther);
            }
            self.pane(ui, body, on_right, index, commands);
        }
    }

    /// Formulário, código e histórico do arquivo ativo, embaixo do editor.
    fn pages(&mut self, ui: &mut Ui, area: egui::Rect, commands: &mut Vec<Command>) {
        let Some(document) = self.workspace.document() else { return };
        let (id, has_form, show_form) = (document.id, document.form.is_some(), document.show_form);
        let history = self.history_of == Some(id);
        let hint = self.workspace.options.options.shortcuts.label(Shortcut::ToggleForm);
        ui.painter().rect_filled(area, 0.0, theme::panel());
        ui.painter().hline(area.x_range(), area.top(), egui::Stroke::new(1.0, theme::border()));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("pages")
                .max_rect(area.shrink2(egui::vec2(6.0, 2.0)))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        let ui = &mut child;
        // Da direita para a esquerda
        let page = ui.selectable_label(history, "Histórico");
        if page.on_hover_text("As versões salvas deste arquivo").clicked() {
            self.history_of = Some(id);
        }
        let hint = format!("Trocar entre código e formulário  {hint}");
        let code = ui.selectable_label(!history && !show_form, "Código");
        if code.on_hover_text(hint.trim_end()).clicked() {
            commands.push(Command::ShowForm(false));
        }
        if has_form {
            let form = ui.selectable_label(!history && show_form, "Formulário");
            if form.on_hover_text(hint.trim_end()).clicked() {
                commands.push(Command::ShowForm(true));
            }
            if self.keys.contains(&Shortcut::ToggleForm) {
                commands.push(Command::ShowForm(!show_form));
            }
        }
    }

    /// Um lado do editor. `index`: o documento, ou None se o lado está vazio.
    fn pane(
        &mut self,
        ui: &mut Ui,
        area: egui::Rect,
        on_right: bool,
        index: Option<usize>,
        commands: &mut Vec<Command>,
    ) {
        let salt = if on_right { "right pane" } else { "left pane" };
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(salt).max_rect(area));
        child.set_clip_rect(area.intersect(ui.clip_rect()));
        let ui = &mut child;
        let message = |ui: &mut Ui, text: &str| {
            ui.centered_and_justified(|ui| {
                ui.add(egui::Label::new(RichText::new(text).color(theme::weak_text())).selectable(false));
            });
        };
        let Some(index) = index else {
            message(ui, "Escolha o arquivo deste lado nas abas ou na lista do projeto.");
            return;
        };
        let focused = self.workspace.active == Some(index);
        if focused && self.history_of == Some(self.workspace.documents[index].id) {
            self.history.show(ui, &self.workspace, commands);
        } else if !self.workspace.documents[index].show_form {
            self.code(ui, index, focused, commands);
        } else if focused {
            let mut actions = Vec::new();
            self.designer.show(ui, &self.workspace.designer, &mut self.tool, &mut actions);
            commands.extend(actions.into_iter().map(Command::Design));
        } else {
            // O designer mostra um formulário por vez, o do lado em uso
            message(ui, "Clique para mostrar o formulário.");
        }
    }

    fn code(&mut self, ui: &mut Ui, index: usize, focused: bool, commands: &mut Vec<Command>) {
        let PasCraftWorkspace {
            documents,
            completion,
            reveal_cursor,
            breakpoints,
            execution,
            debugger,
            options,
            ..
        } = &mut self.workspace;
        let document = &mut documents[index];
        for (shortcut, command) in [
            (Shortcut::Complete, Command::Ask(Question::Complete)),
            (Shortcut::Counterpart, Command::Ask(Question::Counterpart)),
            (Shortcut::Declaration, Command::Ask(Question::Declaration)),
            (Shortcut::Back, Command::Back),
            (Shortcut::Breakpoint, Command::ToggleBreakpoint(None)),
        ] {
            if focused && self.keys.contains(&shortcut) {
                commands.push(command);
            }
        }
        let answer = if focused {
            completion.take().filter(|(id, _)| *id == document.id).map(|(_, answer)| answer)
        } else {
            None
        };
        let own = breakpoints.iter().filter(|b| b.file == document.path);
        let marks = EditorMarks {
            breakpoints: own.map(|b| (b.line - 1, b.valid)).collect(),
            execution: execution.as_ref().filter(|e| e.0 == document.path).map(|e| e.1),
            line_changes: options.options.editor.line_changes,
            search: self.find.highlight(),
            values: debugger.as_ref().filter(|d| d.is_paused()).map(|d| &d.values),
        };
        let options = &mut options.options.editor;
        let mut step = 0.0;
        for (shortcut, value) in [(Shortcut::Bigger, 1.0), (Shortcut::Smaller, -1.0)] {
            if focused && self.keys.contains(&shortcut) {
                step = value;
            }
        }
        if self.keys.contains(&Shortcut::NormalSize) {
            options.font_size = EditorOptions::default().font_size;
        }
        let (editor, reveal) = match focused {
            true => (&mut self.editor, reveal_cursor),
            false => (&mut self.other_editor, &mut false),
        };
        let requests = editor.show(ui, document, answer, reveal, &marks, options);
        options.font_size += step + requests.font_step;
        commands.extend(requests.question.map(Command::Ask));
        commands.extend(requests.breakpoint.map(|l| Command::ToggleBreakpoint(Some(l))));
        commands.extend(requests.evaluate.map(Command::Evaluate));
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match &self.workspace.project {
            Some(project) => format!("{} - PasCraft", project.name()),
            None => "PasCraft".to_owned(),
        };
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.workspace.poll();
        if let Some((path, retry)) = self.workspace.conflict.take() {
            let question = format!(
                "{} foi mudado por outro programa depois que você o abriu.\nGravar por cima?",
                path.display()
            );
            if ask(&question) {
                // Compilar salva sem perguntar de novo, então grava antes
                if matches!(retry, Command::Compile | Command::Run | Command::Debug) {
                    self.workspace.run(Command::SaveAll { overwrite: true });
                }
                self.workspace.run(retry);
            }
        }
        if ui.input(|i| i.viewport().close_requested()) && !self.can_discard() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.tool = None;
        }

        let shortcuts = &mut self.workspace.options.options.shortcuts;
        self.options.shortcuts.capture(ui.ctx(), shortcuts);
        self.keys = pressed(ui.ctx(), shortcuts);

        let active = self.workspace.document().map(|d| d.id);
        // Ir a um arquivo sai das boas-vindas; sem nenhum aberto, só resta ela
        if active != self.last_active {
            self.last_active = active;
            self.on_welcome = false;
        }
        self.welcome_tab |= active.is_none();
        self.on_welcome = self.welcome_tab && (self.on_welcome || active.is_none());

        let mut commands = Vec::new();
        // Ir a outro arquivo sai do histórico
        self.history_of = self.history_of.filter(|id| Some(*id) == active);
        let form = !self.on_welcome
            && self.history_of.is_none()
            && self.workspace.document().is_some_and(|d| d.show_form);
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme::chrome());
        let toolbar = egui::Panel::top("toolbar").frame(bar()).show_separator_line(false);
        toolbar.show(ui, |ui| self.toolbar(ui, &mut commands));
        let status = egui::Panel::bottom("status").frame(bar()).show_separator_line(false);
        status.show(ui, |ui| self.status(ui, &mut commands));
        // Cada painel é um cartão solto: a divisão entre eles é o próprio fundo
        let side = |panel: egui::Panel, size: f32| {
            panel.default_size(size).resizable(true).frame(card()).show_separator_line(false)
        };
        // Com um formulário aberto, o Inspetor fica embaixo do projeto e pede mais largura
        let (left, width) = if form { ("left form", 300.0) } else { ("left", 200.0) };
        side(egui::Panel::left(left), width).frame(egui::Frame::new()).show(ui, |ui| {
            if form {
                side(egui::Panel::top("project"), 170.0).show(ui, |ui| {
                    self.project_list(ui, &mut commands);
                });
            }
            egui::CentralPanel::default().frame(card()).show(ui, |ui| {
                if form {
                    let mut actions = Vec::new();
                    self.inspector.show(ui, &self.workspace.designer, &mut actions);
                    commands.extend(actions.into_iter().map(Command::Design));
                } else {
                    self.project_list(ui, &mut commands);
                }
            });
        });
        if std::mem::take(&mut self.workspace.wants_attention) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if let Some(debugger) = &self.workspace.debugger {
            side(egui::Panel::right("debug"), 340.0).show(ui, |ui| {
                let (watches, stop) = (&self.workspace.watches, self.workspace.stop_on_exceptions);
                let shortcuts = &self.workspace.options.options.shortcuts;
                self.debug.show(ui, debugger, watches, stop, shortcuts, &mut commands);
            });
        } else if form {
            side(egui::Panel::right("palette"), 200.0).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    self.palette(ui);
                });
            });
        }
        let searched = self.workspace.search.results.is_some() || self.workspace.search.is_running();
        if searched || !self.workspace.messages.is_empty() {
            side(egui::Panel::bottom("messages"), if searched { 200.0 } else { 130.0 }).show(ui, |ui| self.bottom(ui, searched, &mut commands));
        }
        if let Some(folder) = self.options.lazarus.take() {
            self.workspace.choose_lazarus(&folder);
        }
        if self.workspace.lazarus_problem.is_some() {
            egui::Panel::top("lazarus").show(ui, |ui| self.lazarus_banner(ui));
        }
        if self.welcome_tab || !self.workspace.documents.is_empty() {
            let frame = bar().inner_margin(egui::Margin { left: 6, right: 6, top: 1, bottom: 0 });
            let tabs = egui::Panel::top("tabs").frame(frame).show_separator_line(false);
            tabs.show(ui, |ui| self.tabs(ui, &mut commands));
        }
        self.find_bar(ui, &mut commands);
        egui::CentralPanel::default()
            .frame(card().fill(theme::background()).inner_margin(1))
            .show(ui, |ui| self.center(ui, &mut commands));

        let workspace = &mut self.workspace;
        self.packages.show(ui.ctx(), &mut workspace.packages, &workspace.plugins, &mut commands);

        self.new_unit.show(ui.ctx(), &self.workspace, &mut commands);
        self.rename.show(ui.ctx(), &self.workspace, &mut commands);
        self.paths.show(ui.ctx(), &self.workspace, &mut commands);
        // O nome do formulário não é só dele: o código e o projeto mudam junto
        let design = &self.workspace.designer.design;
        let is_rename = |command: &Command| {
            matches!(command, Command::Design(Action::SetProperty { name, prop, .. })
                if prop == "Name" && (name.is_empty() || *name == design.form))
        };
        if let Some(index) = commands.iter().position(is_rename)
            && let Command::Design(Action::SetProperty { value, .. }) = commands.remove(index)
            && let Some(unit) = self.workspace.document().map(|d| d.path.clone())
        {
            self.rename.open_form(&mut self.workspace, unit, Some(value));
            ui.ctx().request_repaint();
        }
        self.options.show(ui.ctx(), &mut self.workspace.options.options);
        self.apply_options(ui.ctx());

        let acted = !commands.is_empty();
        for command in commands {
            match command {
                Command::SearchProject(_) => self.show_results = true,
                Command::Compile | Command::Run | Command::Debug => self.show_results = false,
                Command::Activate(_) | Command::Open(_) | Command::NewProject(_) | Command::ShowForm(_)
                | Command::GoTo { .. } | Command::Select { .. } | Command::RestoreVersion(_) => {
                    self.on_welcome = false;
                    self.history_of = None;
                }
                _ => {}
            }
            self.workspace.run(command);
        }
        self.update_title(ui.ctx());
        if acted {
            ui.ctx().request_repaint();
        } else if self.workspace.is_checking() {
            ui.ctx().request_repaint_after(Duration::from_millis(150));
        } else if self.workspace.is_waiting() || self.workspace.is_running() {
            // As respostas já acordam a janela; isto nota um processo travado ou encerrado
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
    }
}

impl PasCraftMainView {
    /// Guarda o que está aberto de tempos em tempos: um desligamento não pode perder tudo.
    fn keep_session(&mut self, ctx: &egui::Context) {
        let window = ctx.input(|i| {
            let viewport = i.viewport();
            let size = viewport.inner_rect.map(|r| r.size());
            size.map(|size| (size, viewport.maximized == Some(true), viewport.minimized == Some(true)))
        });
        let session = &mut self.workspace.session;
        if let Some((size, maximized, minimized)) = window
            && !minimized
            && size.min_elem() > 0.0
        {
            let size = size * ctx.zoom_factor();
            // Maximizada, guarda o tamanho para onde ela volta
            let old = session.window.filter(|_| maximized);
            let (width, height) = old.map_or((size.x, size.y), |w| (w.width, w.height));
            session.window = Some(WindowState { width, height, maximized });
        }
        if self.session_saved.elapsed() > Duration::from_secs(3) {
            self.session_saved = Instant::now();
            self.workspace.save_session();
        }
    }
}

impl eframe::App for PasCraftMainView {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
        self.keep_session(ui.ctx());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.workspace.save_session();
    }
}
