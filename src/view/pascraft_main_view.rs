//! View: a janela principal.

use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, RichText, Ui};

use super::pascraft_debug_view::PasCraftDebugView;
use super::pascraft_designer_view::PasCraftDesignerView;
use super::pascraft_editor_view::{EditorMarks, PasCraftEditorView};
use super::pascraft_icons::Tool;
use super::pascraft_inspector_view::PasCraftInspectorView;
use super::pascraft_options_view::PasCraftOptionsView;
use super::pascraft_packages_view::PasCraftPackagesView;
use super::{pascraft_icons as icons, pascraft_theme as theme};
use crate::controller::pascraft_assistant::Question;
use crate::controller::pascraft_debugger::Step;
use crate::controller::pascraft_designer::{Action, HostStatus};
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_options::{EditorOptions, Options};

const fn key(modifiers: Modifiers, key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(modifiers, key)
}

const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const NEW: KeyboardShortcut = key(CTRL_SHIFT, Key::N);
const OPEN: KeyboardShortcut = key(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = key(Modifiers::COMMAND, Key::S);
const SAVE_ALL: KeyboardShortcut = key(CTRL_SHIFT, Key::S);
const FIND: KeyboardShortcut = key(Modifiers::COMMAND, Key::F);
const CLOSE: KeyboardShortcut = key(Modifiers::COMMAND, Key::W);
// Os mesmos atalhos do Lazarus
const FIND_NEXT: KeyboardShortcut = key(Modifiers::NONE, Key::F3);
const DEBUG: KeyboardShortcut = key(Modifiers::NONE, Key::F9);
const RUN: KeyboardShortcut = key(CTRL_SHIFT, Key::F9);
const STEP_OVER: KeyboardShortcut = key(Modifiers::NONE, Key::F8);
const STEP_INTO: KeyboardShortcut = key(Modifiers::NONE, Key::F7);
const STEP_OUT: KeyboardShortcut = key(Modifiers::SHIFT, Key::F8);
const RUN_TO_CURSOR: KeyboardShortcut = key(Modifiers::NONE, Key::F4);
const BREAKPOINT: KeyboardShortcut = key(Modifiers::NONE, Key::F5);
const COMPILE: KeyboardShortcut = key(Modifiers::COMMAND, Key::F9);
const STOP: KeyboardShortcut = key(Modifiers::COMMAND, Key::F2);
const TOGGLE_FORM: KeyboardShortcut = key(Modifiers::NONE, Key::F12);
const BIGGER: KeyboardShortcut = key(Modifiers::COMMAND, Key::Plus);
/// O + sem Shift, em muitos teclados.
const BIGGER_EQUALS: KeyboardShortcut = key(Modifiers::COMMAND, Key::Equals);
const SMALLER: KeyboardShortcut = key(Modifiers::COMMAND, Key::Minus);
const NORMAL_SIZE: KeyboardShortcut = key(Modifiers::COMMAND, Key::Num0);
const COMPLETE: KeyboardShortcut = key(Modifiers::COMMAND, Key::Space);
const DECLARATION: KeyboardShortcut = key(Modifiers::ALT, Key::ArrowUp);
const COUNTERPART_UP: KeyboardShortcut = key(CTRL_SHIFT, Key::ArrowUp);
const COUNTERPART_DOWN: KeyboardShortcut = key(CTRL_SHIFT, Key::ArrowDown);
const BACK: KeyboardShortcut = key(Modifiers::ALT, Key::ArrowLeft);

pub struct PasCraftMainView {
    pub workspace: PasCraftWorkspace,
    pub editor: PasCraftEditorView,
    designer: PasCraftDesignerView,
    inspector: PasCraftInspectorView,
    debug: PasCraftDebugView,
    pub packages: PasCraftPackagesView,
    pub options: PasCraftOptionsView,
    /// As opções que a janela já usa.
    applied: Option<Options>,
    /// Quadros até refazer a moldura da janela, depois de trocar o tema.
    refresh_frame: u8,
    tool: Option<String>,
    palette_filter: String,
    window_title: String,
    /// Texto procurado, quando a busca está aberta.
    find: Option<String>,
    focus_find: bool,
}

/// Um botão sem moldura com um ícone nosso antes do texto.
fn icon_button(
    ui: &mut Ui,
    selected: bool,
    text: &str,
    draw: impl FnOnce(&egui::Painter, egui::Rect),
) -> egui::Response {
    let icon = egui::IdSalt::new("icon");
    let atom = egui::Atom::custom(icon, egui::Vec2::splat(16.0));
    let button = egui::Button::selectable(selected, (atom, text)).atom_ui(ui);
    if let Some(rect) = button.rect(icon) {
        draw(ui.painter(), rect);
    }
    button.response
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

impl PasCraftMainView {
    pub fn new(ctx: &egui::Context, workspace: PasCraftWorkspace) -> Self {
        // Ctrl+ e Ctrl- mudam a letra do editor
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let mut view = Self {
            workspace,
            editor: PasCraftEditorView::default(),
            designer: PasCraftDesignerView::default(),
            inspector: PasCraftInspectorView::default(),
            debug: PasCraftDebugView::default(),
            packages: PasCraftPackagesView::default(),
            options: PasCraftOptionsView::default(),
            applied: None,
            refresh_frame: 0,
            tool: None,
            palette_filter: String::new(),
            window_title: String::new(),
            find: None,
            focus_find: false,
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
        let pressed =
            |ui: &Ui, shortcut: &KeyboardShortcut| ui.input_mut(|i| i.consume_shortcut(shortcut));
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            let button = |ui: &mut Ui, icon: Tool, text: &str, enabled: bool, shortcut| {
                let hint = ui.ctx().format_shortcut(shortcut);
                let response = ui.add_enabled_ui(enabled, |ui| {
                    icon_button(ui, false, text, |painter, rect| icons::tool(painter, rect, icon))
                });
                let clicked = response.inner.on_hover_text(hint).clicked();
                clicked || (pressed(ui, shortcut) && enabled)
            };
            let has_document = self.workspace.document().is_some();
            if button(ui, Tool::New, "Novo projeto", true, &NEW) {
                commands.extend(self.new_project().map(Command::NewProject));
            }
            if button(ui, Tool::Open, "Abrir...", true, &OPEN) {
                commands.extend(self.open().map(Command::Open));
            }
            // O mais específico primeiro: Ctrl+S também aceitaria Ctrl+Shift+S
            if button(ui, Tool::SaveAll, "Salvar tudo", has_document, &SAVE_ALL) {
                commands.push(Command::SaveAll { overwrite: false });
            }
            if button(ui, Tool::Save, "Salvar", has_document, &SAVE) {
                commands.push(Command::Save { overwrite: false });
            }
            ui.separator();
            let busy = self.workspace.is_building();
            let running = self.workspace.is_running();
            let can_build = has_document && !busy && !running;
            // O mais específico primeiro, como em Salvar
            let run = can_build && pressed(ui, &RUN);
            if button(ui, Tool::Compile, "Compilar", can_build, &COMPILE) {
                commands.push(Command::Compile);
            }
            let debugger = self.workspace.debugger.as_ref();
            let can_debug = can_build || debugger.is_some_and(|d| d.is_paused());
            let text = if debugger.is_some() { "Continuar" } else { "Depurar" };
            if button(ui, Tool::Debug, text, can_debug, &DEBUG) {
                commands.push(Command::Debug);
            }
            if button(ui, Tool::Run, "Executar", can_build, &RUN) || run {
                commands.push(Command::Run);
            }
            for (shortcut, command) in [
                (&STEP_OUT, Command::Step(Step::Out)),
                (&STEP_OVER, Command::Step(Step::Over)),
                (&STEP_INTO, Command::Step(Step::Into)),
                (&RUN_TO_CURSOR, Command::RunToCursor),
            ] {
                if debugger.is_some() && pressed(ui, shortcut) {
                    commands.push(command);
                }
            }
            if button(ui, Tool::Stop, "Parar", busy || running, &STOP) {
                commands.push(Command::Stop);
            }
            ui.separator();
            let packages = icon_button(ui, false, "Pacotes", |painter, rect| {
                icons::tool(painter, rect, Tool::Packages);
            });
            if packages.on_hover_text("Instalar componentes e plugins").clicked() {
                self.packages.open = true;
            }
            let options = icon_button(ui, false, "", |painter, rect| {
                icons::tool(painter, rect, Tool::Options);
            });
            if options.on_hover_text("Opções: temas, cores, fonte").clicked() {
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
            let form = self.workspace.document().filter(|d| d.form.is_some());
            if let Some(show_form) = form.map(|d| d.show_form) {
                ui.separator();
                let toggle = pressed(ui, &TOGGLE_FORM);
                if ui.selectable_label(!show_form, "Código").on_hover_text("F12").clicked() {
                    commands.push(Command::ShowForm(false));
                }
                if ui.selectable_label(show_form, "Formulário").on_hover_text("F12").clicked() {
                    commands.push(Command::ShowForm(true));
                }
                if toggle {
                    commands.push(Command::ShowForm(!show_form));
                }
            }
        });
    }

    fn tabs(&self, ui: &mut Ui, commands: &mut Vec<Command>) {
        if ui.input_mut(|i| i.consume_shortcut(&CLOSE))
            && let Some(active) = self.workspace.active
        {
            self.close(active, commands);
        }
        egui::ScrollArea::horizontal().id_salt("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (index, document) in self.workspace.documents.iter().enumerate() {
                    let mark = if self.workspace.is_modified(document) { "*" } else { "" };
                    let title = format!("{mark}{}", document.name());
                    let active = self.workspace.active == Some(index);
                    let tab = ui
                        .selectable_label(active, title)
                        .on_hover_text(document.path.display().to_string());
                    if tab.clicked() {
                        commands.push(Command::Activate(index));
                    }
                    if ui.small_button("×").on_hover_text("Fechar").clicked() || tab.middle_clicked()
                    {
                        self.close(index, commands);
                    }
                    ui.add_space(6.0);
                }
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

    fn project(&self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let Some(project) = &self.workspace.project else {
            ui.label(RichText::new("Nenhum projeto aberto.").color(theme::weak_text()));
            return;
        };
        ui.strong(project.name());
        ui.add_space(4.0);
        let active = self.workspace.document().map(|d| &d.path);
        for unit in &project.units {
            let name = unit.file_name().unwrap_or_default().to_string_lossy();
            if ui.selectable_label(active == Some(unit), name).clicked() {
                commands.push(Command::Open(unit.clone()));
            }
        }
    }

    fn palette(&mut self, ui: &mut Ui) {
        ui.strong("Componentes");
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

    fn find_bar(&mut self, ui: &mut Ui) {
        let code = self.workspace.document().is_some_and(|d| !d.show_form);
        if code && ui.input_mut(|i| i.consume_shortcut(&FIND)) {
            let selected = self.workspace.document().map(|d| d.buffer.selected_text());
            let selected = selected.filter(|t| !t.is_empty() && !t.contains('\n'));
            self.find = selected.or_else(|| self.find.take()).or(Some(String::new()));
            self.focus_find = true;
        }
        let next = ui.input_mut(|i| i.consume_shortcut(&FIND_NEXT));
        let Some(text) = &mut self.find else { return };
        if !code {
            return;
        }
        let mut search = next;
        let mut close = false;
        egui::Panel::top("find").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Procurar:");
                let field = ui.add(egui::TextEdit::singleline(text).desired_width(260.0));
                if std::mem::take(&mut self.focus_find) {
                    field.request_focus();
                }
                if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    search = true;
                    field.request_focus();
                }
                close |= field.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape));
                search |= ui.button("Próximo").on_hover_text("F3").clicked();
                close |= ui.small_button("×").clicked();
            });
        });
        let document = self.workspace.active.and_then(|i| self.workspace.documents.get_mut(i));
        if search && let Some(document) = document {
            if document.buffer.find_next(text) {
                self.workspace.status.clear();
                self.editor.scroll_to_cursor();
            } else {
                self.workspace.status = format!("\"{text}\" não foi encontrado.");
            }
        }
        if close {
            self.find = None;
        }
    }

    fn welcome(&self, ui: &mut Ui, commands: &mut Vec<Command>) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.2);
            let (logo, _) =
                ui.allocate_exact_size(egui::Vec2::splat(112.0), egui::Sense::hover());
            icons::logo(ui.painter(), logo);
            ui.add_space(20.0);
            ui.heading(RichText::new("PasCraft").size(30.0));
            ui.add_space(12.0);
            if ui.button("Novo projeto").clicked() {
                commands.extend(self.new_project().map(Command::NewProject));
            }
            if ui.button("Abrir projeto ou arquivo...").clicked() {
                commands.extend(self.open().map(Command::Open));
            }
        });
    }

    fn center(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let Some(active) = self.workspace.active else {
            self.welcome(ui, commands);
            return;
        };
        let PasCraftWorkspace {
            documents,
            designer,
            completion,
            reveal_cursor,
            breakpoints,
            execution,
            debugger,
            options,
            ..
        } = &mut self.workspace;
        let document = &mut documents[active];
        if document.show_form {
            let mut actions = Vec::new();
            self.designer.show(ui, designer, &mut self.tool, &mut actions);
            commands.extend(actions.into_iter().map(Command::Design));
        } else {
            for (shortcut, command) in [
                (COMPLETE, Command::Ask(Question::Complete)),
                (COUNTERPART_UP, Command::Ask(Question::Counterpart)),
                (COUNTERPART_DOWN, Command::Ask(Question::Counterpart)),
                (DECLARATION, Command::Ask(Question::Declaration)),
                (BACK, Command::Back),
                (BREAKPOINT, Command::ToggleBreakpoint(None)),
            ] {
                if ui.input_mut(|i| i.consume_shortcut(&shortcut)) {
                    commands.push(command);
                }
            }
            let completion = completion.take().filter(|(id, _)| *id == document.id);
            let answer = completion.map(|(_, completion)| completion);
            let own = breakpoints.iter().filter(|b| b.file == document.path);
            let marks = EditorMarks {
                breakpoints: own.map(|b| (b.line - 1, b.valid)).collect(),
                execution: execution.as_ref().filter(|e| e.0 == document.path).map(|e| e.1),
                values: debugger.as_ref().filter(|d| d.is_paused()).map(|d| &d.values),
            };
            let options = &mut options.options.editor;
            let mut step = 0.0;
            for (shortcut, value) in [(BIGGER, 1.0), (BIGGER_EQUALS, 1.0), (SMALLER, -1.0)] {
                if ui.input_mut(|i| i.consume_shortcut(&shortcut)) {
                    step = value;
                }
            }
            if ui.input_mut(|i| i.consume_shortcut(&NORMAL_SIZE)) {
                options.font_size = EditorOptions::default().font_size;
            }
            let requests =
                self.editor.show(ui, document, answer, reveal_cursor, &marks, options);
            options.font_size += step + requests.font_step;
            commands.extend(requests.question.map(Command::Ask));
            commands.extend(requests.breakpoint.map(|l| Command::ToggleBreakpoint(Some(l))));
            commands.extend(requests.evaluate.map(Command::Evaluate));
        }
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

        let mut commands = Vec::new();
        let form = self.workspace.document().is_some_and(|d| d.show_form);
        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui, &mut commands));
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui, &mut commands));
        egui::Panel::left("left").default_size(200.0).resizable(true).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_space(6.0);
                self.project(ui, &mut commands);
                if form {
                    ui.separator();
                    self.palette(ui);
                }
            });
        });
        if std::mem::take(&mut self.workspace.wants_attention) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if let Some(debugger) = &self.workspace.debugger {
            egui::Panel::right("debug").default_size(340.0).resizable(true).show(ui, |ui| {
                let (watches, stop) = (&self.workspace.watches, self.workspace.stop_on_exceptions);
                self.debug.show(ui, debugger, watches, stop, &mut commands);
            });
        } else if form {
            egui::Panel::right("inspector").default_size(300.0).resizable(true).show(ui, |ui| {
                let mut actions = Vec::new();
                self.inspector.show(ui, &self.workspace.designer, &mut actions);
                commands.extend(actions.into_iter().map(Command::Design));
            });
        }
        if !self.workspace.messages.is_empty() {
            egui::Panel::bottom("messages")
                .default_size(130.0)
                .resizable(true)
                .show(ui, |ui| self.messages(ui, &mut commands));
        }
        if !self.workspace.documents.is_empty() {
            egui::Panel::top("tabs").show(ui, |ui| self.tabs(ui, &mut commands));
        }
        self.find_bar(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::background()))
            .show(ui, |ui| self.center(ui, &mut commands));

        let workspace = &mut self.workspace;
        self.packages.show(ui.ctx(), &mut workspace.packages, &workspace.plugins, &mut commands);

        self.options.show(ui.ctx(), &mut self.workspace.options.options);
        self.apply_options(ui.ctx());

        let acted = !commands.is_empty();
        for command in commands {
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

impl eframe::App for PasCraftMainView {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
