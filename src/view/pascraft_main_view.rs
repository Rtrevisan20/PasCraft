//! View: a janela principal.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, RichText, Ui};

use super::pascraft_debug_view::PasCraftDebugView;
use super::pascraft_designer_view::PasCraftDesignerView;
use super::pascraft_edit_menu::{missing, text_items};
use super::pascraft_editor_view::{EditorMarks, PasCraftEditorView};
use super::pascraft_dock_view::{Part, PasCraftDockView};
use super::pascraft_structure_view::{PasCraftStructureView, order_buttons};
use super::pascraft_find_view::{PasCraftFindView, show_results};
use super::pascraft_history_view::PasCraftHistoryView;
use super::pascraft_icons::Tool;
use super::pascraft_inspector_view::PasCraftInspectorView;
use super::pascraft_new_project_view::PasCraftNewProjectView;
use super::pascraft_new_unit_view::{Kind as NewKind, PasCraftNewUnitView};
use super::pascraft_options_view::{PasCraftOptionsView, Page as OptionsPage};
use super::pascraft_packages_view::PasCraftPackagesView;
use super::pascraft_project_view::PasCraftProjectView;
use super::pascraft_remove_view::PasCraftRemoveView;
use super::pascraft_rename_view::PasCraftRenameView;
use super::pascraft_shortcuts_view::pressed;
use super::pascraft_welcome_view::{Choice, PasCraftWelcomeView};
use super::pascraft_widgets::{
    bar, bold, card, file_icon, icon_button, list_row, primary_button, tab,
};
use super::pascraft_unit_finder_view::PasCraftUnitFinderView;
use super::{pascraft_icons as icons, pascraft_theme as theme};
use crate::controller::pascraft_assistant::Question;
use crate::controller::pascraft_debugger::{DebugStatus, Step};
use crate::controller::pascraft_designer::{Action, HostStatus};
use crate::controller::pascraft_lazarus::use_lazarus;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_build_modes::Platform;
use crate::model::pascraft_extension::Extension;
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_options::{EditorOptions, Options};
use crate::model::pascraft_layout::{Desk, Layout, Panel};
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
    structure: PasCraftStructureView,
    debug: PasCraftDebugView,
    pub packages: PasCraftPackagesView,
    pub options: PasCraftOptionsView,
    pub new_project: PasCraftNewProjectView,
    pub new_unit: PasCraftNewUnitView,
    pub rename: PasCraftRenameView,
    pub remove: PasCraftRemoveView,
    pub find_unit: PasCraftUnitFinderView,
    pub project_options: PasCraftProjectView,
    /// O projeto do último quadro.
    last_project: Option<PathBuf>,
    /// Onde estão as abas dos documentos, no último quadro.
    pub tab_places: Vec<egui::Rect>,
    pub history: PasCraftHistoryView,
    /// O documento que mostra o histórico no lugar do código.
    history_of: Option<u64>,
    /// As opções que a janela já usa.
    applied: Option<Options>,
    /// Os atalhos apertados neste quadro.
    keys: Vec<Shortcut>,
    /// Os escolhidos no menu do botão direito do editor, para o próximo quadro.
    menu_keys: Vec<Shortcut>,
    /// Teclas de uma janela solta que são da principal.
    loose_keys: Vec<egui::Event>,
    /// Quadros até refazer a moldura da janela, depois de trocar o tema.
    refresh_frame: u8,
    tool: Option<String>,
    palette_filter: String,
    window_title: String,
    pub find: PasCraftFindView,
    /// Os painéis em volta do editor.
    pub dock: PasCraftDockView,
    /// Quantas mensagens havia no último quadro.
    last_messages: usize,
    /// O depurador estava aberto no último quadro.
    was_debugging: bool,
    /// O layout em uso.
    pub desk: Desk,
    /// O de depuração entrou sozinho, e sai sozinho.
    desk_followed: bool,
    /// Só o editor, com os painéis que foram chamados desde então.
    only_editor: Option<Vec<Panel>>,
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
pub(super) fn tab_target(places: &[egui::Rect], from: usize, x: f32) -> Option<usize> {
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
            structure: PasCraftStructureView::default(),
            debug: PasCraftDebugView::default(),
            packages: PasCraftPackagesView::default(),
            new_project: PasCraftNewProjectView::default(),
            new_unit: PasCraftNewUnitView::default(),
            rename: PasCraftRenameView::default(),
            remove: PasCraftRemoveView::default(),
            find_unit: PasCraftUnitFinderView::default(),
            project_options: PasCraftProjectView::default(),
            last_project: None,
            tab_places: Vec::new(),
            history: PasCraftHistoryView::default(),
            history_of: None,
            options: PasCraftOptionsView::default(),
            applied: None,
            keys: Vec::new(),
            menu_keys: Vec::new(),
            loose_keys: Vec::new(),
            refresh_frame: 0,
            tool: None,
            palette_filter: String::new(),
            window_title: String::new(),
            find: PasCraftFindView::default(),
            dock: PasCraftDockView::default(),
            last_messages: 0,
            was_debugging: false,
            desk: Desk::default(),
            desk_followed: false,
            only_editor: None,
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

    /// Esc fecha a janela que está na frente, uma por vez, e não chega ao que está atrás.
    fn escape(&mut self, ctx: &egui::Context) {
        // Uma lista aberta dentro da janela fecha antes dela
        if !ctx.input(|i| i.key_pressed(Key::Escape)) || egui::Popup::is_any_open(ctx) {
            return;
        }
        if self.dock.dragging.is_some() {
            self.dock.dragging = None;
        } else if self.dock.over.is_some() && !self.inspector.is_editing() {
            self.dock.over = None;
        } else if self.new_project.draft.is_some() {
            self.new_project.draft = None;
        } else if self.packages.open {
            self.packages.open = false;
        } else if self.remove.draft.is_some() {
            self.remove.draft = None;
        } else if self.find_unit.draft.is_some() {
            self.find_unit.draft = None;
            self.workspace.reveal_cursor = true;
        } else if self.rename.draft.is_some() {
            self.rename.draft = None;
        } else if self.new_unit.draft.is_some() {
            self.new_unit.draft = None;
        } else if self.project_options.draft.is_some() {
            self.project_options.draft = None;
        } else if self.options.open {
            self.options.close();
        } else {
            self.tool = None;
            return;
        }
        ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
    }

    /// A maioria dos itens faz o mesmo que um atalho: o clique vale como a tecla.
    fn menu_bar(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let shortcuts = self.workspace.options.options.shortcuts.clone();
        let mut keys = Vec::new();
        let mut item = |ui: &mut Ui, text: &str, enabled: bool, shortcut: Shortcut| {
            let button = egui::Button::new(text).shortcut_text(shortcuts.label(shortcut));
            if ui.add_enabled(enabled, button).clicked() {
                keys.push(shortcut);
                ui.close();
            }
        };
        let plain = |ui: &mut Ui, text: &str, enabled: bool| {
            let clicked = ui.add_enabled(enabled, egui::Button::new(text)).clicked();
            if clicked {
                ui.close();
            }
            clicked
        };
        let document = self.workspace.document().filter(|_| !self.on_welcome);
        let has_document = document.is_some();
        let has_form = document.is_some_and(|d| d.form.is_some());
        let on_form = document.is_some_and(|d| d.show_form);
        let code = has_document && !on_form;
        let has_project = self.workspace.project.is_some();
        let has_lpi = self.workspace.project.as_ref().is_some_and(|p| {
            p.file.extension().is_some_and(|e| e.eq_ignore_ascii_case("lpi"))
        });
        let busy = self.workspace.is_building();
        let running = self.workspace.is_running();
        let paused = self.workspace.debugger.as_ref().is_some_and(|d| d.is_paused());
        let debugging = self.workspace.debugger.is_some();
        let can_build = self.workspace.document().is_some() && !busy && !running;
        let any = has_project || !self.workspace.documents.is_empty();

        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Arquivo", |ui| {
                item(ui, "Novo projeto...", true, Shortcut::NewProject);
                ui.add_enabled_ui(has_project, |ui| {
                    ui.menu_button("Novo", |ui| self.new_menu(ui, commands));
                });
                item(ui, "Abrir...", true, Shortcut::Open);
                ui.menu_button("Projetos recentes", |ui| self.recent(ui, commands));
                ui.separator();
                item(ui, "Salvar", has_document, Shortcut::Save);
                item(ui, "Salvar tudo", has_document, Shortcut::SaveAll);
                ui.separator();
                item(ui, "Fechar arquivo", has_document, Shortcut::Close);
                if plain(ui, "Fechar projeto", any && !busy) && self.can_discard() {
                    commands.push(Command::CloseProject);
                }
                ui.separator();
                if plain(ui, "Sair", true) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Editar", |ui| {
                for (text, key, undo) in [("Desfazer", "Ctrl+Z", true), ("Refazer", "Ctrl+Y", false)] {
                    let button = egui::Button::new(text).shortcut_text(key);
                    if ui.add_enabled(has_document, button).clicked() {
                        ui.close();
                        if on_form {
                            commands.push(Command::Design(if undo { Action::Undo } else { Action::Redo }));
                        } else if let Some(index) = self.workspace.active {
                            let buffer = &mut self.workspace.documents[index].buffer;
                            if undo { buffer.undo() } else { buffer.redo() }
                        }
                    }
                }
                ui.separator();
                if code && let Some(index) = self.workspace.active {
                    let used = text_items(ui, &mut self.workspace.documents[index].buffer);
                    self.workspace.reveal_cursor |= used;
                    ui.separator();
                }
                item(ui, "Procurar...", code, Shortcut::Find);
                item(ui, "Procurar o próximo", code, Shortcut::FindNext);
                item(ui, "Procurar o anterior", code, Shortcut::FindPrevious);
                item(ui, "Substituir...", code, Shortcut::Replace);
                item(ui, "Procurar no projeto...", has_document, Shortcut::FindInProject);
                ui.separator();
                item(ui, "Autocompletar", code, Shortcut::Complete);
                item(ui, "Procurar unit...", code, Shortcut::FindUnit);
                item(ui, "Organizar o uses", code, Shortcut::OrganizeUses);
                let unused = code && self.workspace.document().is_some_and(|d| !d.unused.is_empty());
                if ui.add_enabled(unused, egui::Button::new("Tirar as units não usadas")).clicked() {
                    ui.close();
                    commands.push(Command::RemoveUnused(None));
                }
                item(ui, "Ir para a declaração", code, Shortcut::Declaration);
                item(ui, "Ir entre a declaração e o corpo", code, Shortcut::Counterpart);
                item(ui, "Voltar", code, Shortcut::Back);
            });
            ui.menu_button("Exibir", |ui| {
                item(ui, if on_form { "Código" } else { "Formulário" }, has_form, Shortcut::ToggleForm);
                if plain(ui, "Histórico do arquivo", has_document) {
                    self.history_of = self.workspace.document().map(|d| d.id);
                }
                item(ui, "Dividir o editor", has_document, Shortcut::Split);
                ui.separator();
                item(ui, "Aumentar a letra", code, Shortcut::Bigger);
                item(ui, "Diminuir a letra", code, Shortcut::Smaller);
                item(ui, "Tamanho normal da letra", code, Shortcut::NormalSize);
                ui.separator();
                ui.menu_button("Painéis", |ui| {
                    for panel in Panel::ALL {
                        let layout = self.workspace.options.options.layout_of(self.desk);
                        let called = self.only_editor.as_ref().is_none_or(|called| called.contains(&panel));
                        let mut open = !layout.is_closed(panel) && called;
                        let item = ui.checkbox(&mut open, panel.title());
                        if item.changed() {
                            match &mut self.only_editor {
                                _ if open => self.bring(panel),
                                Some(called) => called.retain(|p| *p != panel),
                                None => layout.close(panel),
                            }
                        }
                        with_hint(item, panel.when());
                    }
                });
                ui.menu_button("Layout", |ui| {
                    for desk in Desk::ALL {
                        if ui.radio(self.desk == desk, desk.title()).clicked() {
                            self.show_desk(desk);
                            self.desk_followed = false;
                            ui.close();
                        }
                    }
                    ui.separator();
                    let follow = &mut self.workspace.options.options.follow_debugger;
                    with_hint(
                        ui.checkbox(follow, "Trocar para Depuração ao depurar"),
                        "Volta para Edição quando o programa termina",
                    );
                });
                let text = if self.only_editor.is_some() { "Mostrar os painéis" } else { "Só o editor" };
                item(ui, text, true, Shortcut::OnlyEditor);
                if plain(ui, "Restaurar layout padrão", true) {
                    let usual =
                        if self.desk == Desk::Debug { Layout::debugging() } else { Layout::default() };
                    *self.workspace.options.options.layout_of(self.desk) = usual;
                    self.dock.reset();
                }
                ui.separator();
                if plain(ui, "Página de boas-vindas", true) {
                    self.show_welcome();
                }
            });
            ui.menu_button("Projeto", |ui| {
                ui.add_enabled_ui(has_project, |ui| {
                    ui.menu_button("Adicionar ao projeto", |ui| self.new_menu(ui, commands));
                });
                item(ui, "Compilar", can_build, Shortcut::Compile);
                ui.separator();
                if let Some(extension) = self.workspace.extension() {
                    let package = matches!(extension, Extension::Package(_));
                    let text = if package { "Instalar este pacote na IDE" } else { "Instalar este plugin na IDE" };
                    if plain(ui, text, !busy) {
                        commands.push(Command::InstallExtension);
                        // A janela mostra o andamento e o que entrou na paleta
                        self.packages.open |= package;
                    }
                    ui.separator();
                }
                item(ui, "Opções do projeto...", has_lpi, Shortcut::ProjectOptions);
            });
            ui.menu_button("Executar", |ui| {
                item(ui, "Executar", can_build, Shortcut::Run);
                let text = if debugging { "Continuar" } else { "Depurar" };
                item(ui, text, can_build || paused, Shortcut::Debug);
                item(ui, "Pausar", debugging && !paused, Shortcut::Pause);
                item(ui, "Parar", busy || running, Shortcut::Stop);
                ui.separator();
                item(ui, "Próxima linha", paused, Shortcut::StepOver);
                item(ui, "Entrar na rotina", paused, Shortcut::StepInto);
                item(ui, "Sair da rotina", paused, Shortcut::StepOut);
                item(ui, "Continuar até o cursor", paused, Shortcut::RunToCursor);
                ui.separator();
                item(ui, "Ponto de parada", code, Shortcut::Breakpoint);
                let mut stop = self.workspace.stop_on_exceptions;
                if ui.checkbox(&mut stop, "Parar nas exceções").changed() {
                    commands.push(Command::StopOnExceptions(stop));
                }
            });
            ui.menu_button("Ferramentas", |ui| {
                item(ui, "Pacotes e plugins...", true, Shortcut::Packages);
                for plugin in self.workspace.plugins.plugins.iter().filter(|p| !p.menu.is_empty()) {
                    ui.menu_button(&plugin.manifest.name, |ui| {
                        for item in &plugin.menu {
                            if ui.button(&item.title).clicked() {
                                ui.close();
                                commands.push(Command::PluginMenu {
                                    plugin: plugin.file.clone(),
                                    id: item.id.clone(),
                                });
                            }
                        }
                    });
                }
                ui.separator();
                item(ui, "Opções da IDE...", true, Shortcut::Options);
            });
            ui.menu_button("Ajuda", |ui| {
                if plain(ui, "Atalhos do teclado", true) {
                    self.options.page = OptionsPage::Shortcuts;
                    self.options.open = true;
                }
                if plain(ui, "Código e novas versões", true) {
                    let url = "https://github.com/Rtrevisan20/PasCraft";
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                }
                ui.separator();
                let version = concat!("PasCraft ", env!("CARGO_PKG_VERSION"));
                ui.label(RichText::new(version).color(theme::weak_text()));
            });
        });
        self.keys.extend(keys);
        if self.keys.contains(&Shortcut::Packages) {
            self.packages.open = true;
        }
        if self.keys.contains(&Shortcut::Options) {
            self.options.open = !self.options.open;
        }
        // Já aberta, continua com o que foi preenchido
        if self.keys.contains(&Shortcut::ProjectOptions) && self.project_options.draft.is_none() {
            self.project_options.open(ui.ctx(), &self.workspace);
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let keys = self.keys.clone();
        let shortcuts = self.workspace.options.options.shortcuts.clone();
        // Sem espaço para tudo, os botões de arquivo ficam só com o ícone; depois, quase todos
        let room = ui.available_width();
        let (narrow, tiny) = (room < 980.0, room < 780.0);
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
                self.new_project.open(&self.workspace);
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
            self.target(ui, !busy && !running, commands);
            if button(ui, Tool::Compile, "Compilar", can_build, Shortcut::Compile) {
                commands.push(Command::Compile);
            }
            let debugger = self.workspace.debugger.as_ref();
            let can_debug = can_build || debugger.is_some_and(|d| d.is_paused());
            let text = if debugger.is_some() { "Continuar" } else { "Depurar" };
            if button(ui, Tool::Debug, text, can_debug, Shortcut::Debug) {
                commands.push(Command::Debug);
            }
            // Os passos ficam só com o ícone, e só quando podem servir
            if debugger.is_some() || self.desk == Desk::Debug {
                let paused = debugger.is_some_and(|d| d.is_paused());
                let runs = debugger.is_some_and(|d| d.status == DebugStatus::Running);
                for (icon, shortcut, step, enabled) in [
                    (Tool::Pause, Shortcut::Pause, Step::Pause, runs),
                    (Tool::StepOver, Shortcut::StepOver, Step::Over, paused),
                    (Tool::StepInto, Shortcut::StepInto, Step::Into, paused),
                    (Tool::StepOut, Shortcut::StepOut, Step::Out, paused),
                ] {
                    let button = ui.add_enabled_ui(enabled, |ui| {
                        icon_button(ui, false, "", |painter, rect| icons::tool(painter, rect, icon))
                    });
                    let hint = format!("{}  {}", shortcut.label(), shortcuts.label(shortcut));
                    if button.inner.on_hover_text(hint.trim_end()).clicked() {
                        commands.push(Command::Step(step));
                    }
                }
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
            if busy {
                ui.spinner();
            }
            if ui.available_width() > 124.0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(4.0);
                    self.desk_list(ui);
                });
            }
        });
    }

    /// Qual dos layouts está na tela, no canto, como no Delphi.
    fn desk_list(&mut self, ui: &mut Ui) {
        let list = egui::ComboBox::from_id_salt("desk").width(104.0).selected_text(self.desk.title());
        let list = list.show_ui(ui, |ui| {
            for desk in Desk::ALL {
                if ui.selectable_label(self.desk == desk, desk.title()).clicked() {
                    self.show_desk(desk);
                    self.desk_followed = false;
                }
            }
        });
        list.response.on_hover_text("Layout dos painéis");
    }

    /// Para qual Windows compilar, e em que modo, como no Delphi.
    fn target(&self, ui: &mut Ui, enabled: bool, commands: &mut Vec<Command>) {
        let Some(project) = self.workspace.project.as_ref() else { return };
        if project.file == project.main {
            return; // um programa sem .lpi
        }
        ui.add_enabled_ui(enabled, |ui| {
            let short = |p: Platform| if p == Platform::Win32 { "32 bits" } else { "64 bits" };
            egui::ComboBox::from_id_salt("platform")
                .width(70.0)
                .selected_text(short(project.platform))
                .show_ui(ui, |ui| {
                    for platform in Platform::ALL {
                        let current = platform == project.platform;
                        if ui.selectable_label(current, platform.name()).clicked() && !current {
                            commands.push(Command::SetPlatform(platform));
                        }
                    }
                })
                .response
                .on_hover_text("Para qual Windows o programa é compilado");
            egui::ComboBox::from_id_salt("build mode")
                .width(80.0)
                .selected_text(&project.mode)
                .show_ui(ui, |ui| {
                    for mode in &project.modes {
                        let current = *mode == project.mode;
                        if ui.selectable_label(current, mode).clicked() && !current {
                            commands.push(Command::SetMode(mode.clone()));
                        }
                    }
                    if project.modes.len() < 2 && ui.button("Criar Debug e Release").clicked() {
                        commands.push(Command::CreateModes);
                        ui.close();
                    }
                })
                .response
                .on_hover_text("O modo da compilação, com as opções dele");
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
        let Some(name) = self.workspace.project.as_ref().map(|p| p.name().to_owned()) else {
            ui.label(RichText::new("Nenhum projeto aberto.").color(theme::weak_text()));
            return;
        };
        let (mut options, mut close) = (false, false);
        let title = egui::Label::new(RichText::new(name).font(bold(14.0))).truncate();
        let row = egui::vec2(ui.available_width(), 26.0);
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button("+ Novo", |ui| self.new_menu(ui, commands));
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(title.sense(egui::Sense::click())).context_menu(|ui| {
                    options |= ui.button("Opções do projeto...").clicked();
                    close |= ui.button("Fechar projeto").clicked();
                    if options || close {
                        ui.close();
                    }
                });
            });
        });
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let Some(project) = &self.workspace.project else { return };
        let active = self.workspace.document().map(|d| &d.path);
        let (mut rename, mut remove) = (None, None);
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
                    remove = Some(unit.clone());
                }
            });
        }
        if let Some(unit) = remove {
            self.remove.open(&self.workspace, unit);
        }
        if let Some(unit) = rename {
            self.rename.open_unit(unit);
        }
        if options {
            self.project_options.open(ui.ctx(), &self.workspace);
        }
        if close && self.can_discard() {
            commands.push(Command::CloseProject);
        }
    }

    fn project_list(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        egui::ScrollArea::vertical().id_salt("project").auto_shrink(false).show(ui, |ui| {
            self.project(ui, commands);
        });
    }

    fn palette(&mut self, ui: &mut Ui) {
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

    /// Os painéis que têm o que mostrar agora.
    fn ready_panels(&self, form: bool) -> Vec<Panel> {
        let search = &self.workspace.search;
        let ready = |panel: &Panel| match panel {
            Panel::Project => true,
            Panel::Structure | Panel::Inspector | Panel::Palette => form,
            Panel::Messages => !self.workspace.messages.is_empty(),
            Panel::Search => search.results.is_some() || search.is_running(),
            Panel::Variables | Panel::Stack | Panel::Watches => {
                self.workspace.debugger.is_some() || self.desk == Desk::Debug
            }
        };
        Panel::ALL.into_iter().filter(ready).collect()
    }

    /// Traz o painel para a frente, mesmo oculto ou com só o editor na tela.
    fn bring(&mut self, panel: Panel) {
        self.only_editor.iter_mut().for_each(|called| called.push(panel));
        self.dock.bring(self.workspace.options.options.layout_of(self.desk), panel);
    }

    fn show_desk(&mut self, desk: Desk) {
        if self.desk != desk {
            self.desk = desk;
            self.dock.reset();
        }
    }

    fn toggle_only_editor(&mut self) {
        self.dock.reset();
        self.only_editor = if self.only_editor.is_some() { None } else { Some(Vec::new()) };
        self.workspace.status = match &self.only_editor {
            Some(_) => {
                let key = self.workspace.options.options.shortcuts.label(Shortcut::OnlyEditor);
                let key = if key.is_empty() { "O menu Exibir".to_owned() } else { key };
                format!("Só o editor. {key} traz os painéis de volta.")
            }
            None => String::new(),
        };
    }

    /// Traz para a frente o painel do que acabou de acontecer.
    fn follow_events(&mut self) {
        let debugging = self.workspace.debugger.is_some();
        if debugging != self.was_debugging {
            if debugging && self.desk == Desk::Edit && self.workspace.options.options.follow_debugger {
                self.show_desk(Desk::Debug);
                self.desk_followed = true;
            } else if !debugging && std::mem::take(&mut self.desk_followed) {
                self.show_desk(Desk::Edit);
            }
            let layout = self.workspace.options.options.layout_of(self.desk);
            if debugging && !layout.is_closed(Panel::Variables) {
                if self.desk == Desk::Edit {
                    layout.open(Panel::Variables);
                }
                self.only_editor.iter_mut().for_each(|called| called.push(Panel::Variables));
            }
        }
        self.was_debugging = debugging;
        // Um erro novo aparece mesmo com o painel fechado
        let messages = &self.workspace.messages;
        let new = messages.get(self.last_messages..).unwrap_or(messages);
        if new.iter().any(|m| m.severity == Severity::Error) {
            self.bring(Panel::Messages);
        }
        self.last_messages = self.workspace.messages.len();
    }

    fn panel(&mut self, ui: &mut Ui, panel: Panel, commands: &mut Vec<Command>) {
        match panel {
            Panel::Project => self.project_list(ui, commands),
            Panel::Structure => {
                let mut actions = Vec::new();
                self.structure.show(ui, &self.workspace.designer, &mut actions);
                commands.extend(actions.into_iter().map(Command::Design));
            }
            Panel::Inspector => {
                let mut actions = Vec::new();
                self.inspector.show(ui, &self.workspace.designer, &mut actions);
                commands.extend(actions.into_iter().map(Command::Design));
            }
            Panel::Palette => {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.palette(ui));
            }
            Panel::Messages => self.messages(ui, commands),
            Panel::Search => {
                if let Some(results) = &self.workspace.search.results {
                    show_results(ui, results, commands);
                }
            }
            Panel::Variables => {
                self.debug.variables(ui, self.workspace.debugger.as_ref(), commands);
            }
            Panel::Stack => self.debug.stack(ui, commands),
            Panel::Watches => self.debug.watches(ui, &self.workspace.watches, commands),
        }
    }

    /// O teclado de uma janela solta: os atalhos da IDE valem nela, e o que nenhum campo dela usa é
    /// do formulário, como Delete e Ctrl+Z.
    fn window_keys(&mut self, ctx: &egui::Context, form: bool) {
        if ctx.viewport_id() == egui::ViewportId::ROOT {
            return; // sem janelas de verdade, o painel solto fica dentro da principal
        }
        let keys = pressed(ctx, &self.workspace.options.options.shortcuts);
        let mut loose = Vec::new();
        if ctx.memory(|m| m.focused().is_none()) && !egui::Popup::is_any_open(ctx) {
            ctx.input_mut(|i| {
                i.events.retain(|event| {
                    let is_ours = match event {
                        egui::Event::Key { key: Key::Escape, pressed: true, .. } => true,
                        egui::Event::Key { pressed: true, .. } => form,
                        egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) => form,
                        _ => false,
                    };
                    if is_ours {
                        loose.push(event.clone());
                    }
                    !is_ours
                });
            });
        }
        if !keys.is_empty() {
            // A maioria leva ao código ou abre uma janela na principal
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
        }
        if !keys.is_empty() || !loose.is_empty() {
            ctx.request_repaint_of(egui::ViewportId::ROOT);
        }
        self.menu_keys.extend(keys);
        self.loose_keys.extend(loose);
    }

    fn panel_header(&mut self, ui: &mut Ui, panel: Panel, commands: &mut Vec<Command>) {
        match panel {
            Panel::Structure => {
                let mut actions = Vec::new();
                order_buttons(ui, &self.workspace.designer.design, &mut actions);
                commands.extend(actions.into_iter().map(Command::Design));
            }
            Panel::Search if self.workspace.search.is_running() => {
                ui.spinner();
            }
            _ => {}
        }
    }

    /// O que fica no meio dos painéis: as abas e o arquivo aberto.
    fn middle(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        if self.workspace.lazarus_problem.is_some() {
            egui::Panel::top("lazarus").show(ui, |ui| self.lazarus_banner(ui));
        }
        if self.welcome_tab || !self.workspace.documents.is_empty() {
            let frame = bar().inner_margin(egui::Margin { left: 6, right: 6, top: 1, bottom: 0 });
            let tabs = egui::Panel::top("tabs").frame(frame).show_separator_line(false);
            tabs.show(ui, |ui| self.tabs(ui, commands));
        }
        self.find_bar(ui, commands);
        egui::CentralPanel::default()
            .frame(card().fill(theme::background()).inner_margin(1))
            .show(ui, |ui| self.center(ui, commands));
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
                        let row = |ui: &mut Ui| {
                            if ui.selectable_label(false, text).clicked() {
                                commands.push(Command::GoTo {
                                    file: file.clone(),
                                    line: message.line,
                                    column: message.column,
                                });
                            }
                        };
                        match self.workspace.fix_of(message) {
                            Some(fix) => {
                                let chosen = ui.horizontal(|ui| {
                                    row(ui);
                                    missing(ui, fix)
                                });
                                commands.extend(chosen.inner);
                            }
                            None => row(ui),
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
                let here = document.problems.iter().filter(|p| p.line == cursor.line + 1);
                // Se há mais de um na linha, vale o que tem conserto
                let here = here.min_by_key(|p| self.workspace.fix_of(p).is_none());
                if let Some(problem) = here
                    && self.workspace.status.is_empty()
                {
                    ui.colored_label(theme::severity_color(problem.severity), &problem.text);
                    commands.extend(self.workspace.fix_of(problem).and_then(|fix| missing(ui, fix)));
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
            Some(Choice::New) => self.new_project.open(&self.workspace),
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
            fixes,
            ..
        } = &mut self.workspace;
        let document = &mut documents[index];
        for (shortcut, command) in [
            (Shortcut::Complete, Command::Ask(Question::Complete)),
            (Shortcut::Counterpart, Command::Ask(Question::Counterpart)),
            (Shortcut::Declaration, Command::Ask(Question::Declaration)),
            (Shortcut::OrganizeUses, Command::OrganizeUses),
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
            fixes,
            shortcuts: Some(&options.options.shortcuts),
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
        self.menu_keys.extend(requests.shortcut);
        commands.extend(requests.command);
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

        let loose = std::mem::take(&mut self.loose_keys);
        ui.input_mut(|i| {
            for event in &loose {
                if let egui::Event::Key { modifiers, .. } = event {
                    i.modifiers = *modifiers;
                }
            }
            i.events.extend(loose);
        });
        let shortcuts = &mut self.workspace.options.options.shortcuts;
        self.options.shortcuts.capture(ui.ctx(), shortcuts);
        self.escape(ui.ctx());
        let shortcuts = &self.workspace.options.options.shortcuts;
        self.keys = pressed(ui.ctx(), shortcuts);
        self.keys.append(&mut self.menu_keys);

        let active = self.workspace.document().map(|d| d.id);
        // Ir a um arquivo sai das boas-vindas; sem nenhum aberto, só resta ela
        if active != self.last_active {
            self.last_active = active;
            self.on_welcome = false;
        }
        // Um projeto que acabou de abrir fecha as boas-vindas; pelo menu ela volta
        let project = self.workspace.project.as_ref().map(|p| p.file.clone());
        if project != self.last_project {
            self.welcome_tab &= project.is_none();
            self.project_options.draft = None;
            self.last_project = project;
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
        let menus = egui::Panel::top("menus").frame(bar()).show_separator_line(false);
        menus.show(ui, |ui| self.menu_bar(ui, &mut commands));
        let toolbar = egui::Panel::top("toolbar").frame(bar()).show_separator_line(false);
        toolbar.show(ui, |ui| self.toolbar(ui, &mut commands));
        let (debugger, watches) = (self.workspace.debugger.as_ref(), &self.workspace.watches);
        self.debug.follow(ui.ctx(), debugger, watches, &mut commands);
        let status = egui::Panel::bottom("status").frame(bar()).show_separator_line(false);
        status.show(ui, |ui| self.status(ui, &mut commands));
        if std::mem::take(&mut self.workspace.wants_attention) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if let Some(folder) = self.options.lazarus.take() {
            self.workspace.choose_lazarus(&folder);
        }
        if self.keys.contains(&Shortcut::OnlyEditor) {
            self.toggle_only_editor();
        }
        self.follow_events();
        let mut ready = self.ready_panels(form);
        if let Some(called) = &self.only_editor {
            ready.retain(|panel| called.contains(panel));
        }
        // Saem daqui enquanto os painéis usam o resto da janela
        let mut dock = std::mem::take(&mut self.dock);
        let mut layout = std::mem::take(self.workspace.options.options.layout_of(self.desk));
        let mut inspected = false;
        let closed = dock.show(ui, &mut layout, &ready, &mut |ui, part| match part {
            Part::Center => self.middle(ui, &mut commands),
            Part::Panel(panel) => {
                inspected |= panel == Panel::Inspector;
                self.panel(ui, panel, &mut commands);
            }
            Part::Header(panel) => self.panel_header(ui, panel, &mut commands),
            Part::Window => self.window_keys(ui.ctx(), form),
        });
        self.dock = dock;
        // O Inspetor saiu da tela com um valor digitado: vale como sair do campo
        if form && !inspected {
            let mut actions = Vec::new();
            self.inspector.confirm(&self.workspace.designer, &mut actions);
            commands.extend(actions.into_iter().map(Command::Design));
        }
        if closed.contains(&Panel::Search) {
            // Os resultados acabam aqui; a próxima busca abre o painel de novo
            layout.open(Panel::Search);
            commands.push(Command::ClearSearch);
        }
        if let Some(called) = &mut self.only_editor {
            // Fechar aqui só dispensa o painel: no layout ele continua aberto
            called.retain(|panel| !closed.contains(panel));
            closed.iter().for_each(|panel| layout.open(*panel));
        }
        *self.workspace.options.options.layout_of(self.desk) = layout;

        let workspace = &mut self.workspace;
        self.packages.show(ui.ctx(), &mut workspace.packages, &workspace.plugins, &mut commands);

        if let Some((folder, name, kind)) = self.new_project.show(ui.ctx())
            && self.can_discard()
        {
            commands.push(Command::NewProject(folder.join(&name).join(name), kind));
            self.workspace.options.options.projects = Some(folder);
            self.new_project.draft = None;
        }
        if self.keys.contains(&Shortcut::FindUnit) && !form && !self.on_welcome {
            self.find_unit.open(&mut self.workspace);
        }
        let searching = self.find_unit.draft.is_some();
        self.find_unit.show(ui.ctx(), &self.workspace, &mut commands);
        // Ao fechar, o teclado volta para o código
        self.workspace.reveal_cursor |= searching && self.find_unit.draft.is_none();
        self.new_unit.show(ui.ctx(), &self.workspace, &mut commands);
        self.rename.show(ui.ctx(), &self.workspace, &mut commands);
        self.remove.show(ui.ctx(), &mut commands);
        self.project_options.show(ui.ctx(), &self.workspace, &mut commands);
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
                Command::SearchProject(_) => {
                    self.bring(Panel::Search);
                }
                Command::Compile | Command::Run | Command::Debug => {
                    self.bring(Panel::Messages);
                }
                Command::Activate(_) | Command::Open(_) | Command::NewProject(..) | Command::ShowForm(_)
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
