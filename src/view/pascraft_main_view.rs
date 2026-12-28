//! View: a janela principal.

use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, Ui};

use super::pascraft_designer_view::PasCraftDesignerView;
use super::pascraft_inspector_view::PasCraftInspectorView;
use super::pascraft_theme as theme;
use crate::controller::pascraft_controller::{Action, HostStatus, PasCraftController};
use crate::model::pascraft_design::PALETTE;

const NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);

pub struct PasCraftMainView {
    pub controller: PasCraftController,
    designer: PasCraftDesignerView,
    inspector: PasCraftInspectorView,
    tool: Option<&'static str>,
    window_title: String,
}

impl PasCraftMainView {
    pub fn new(ctx: &egui::Context, controller: PasCraftController) -> Self {
        theme::apply(ctx);
        Self {
            controller,
            designer: PasCraftDesignerView::default(),
            inspector: PasCraftInspectorView::default(),
            tool: None,
            window_title: String::new(),
        }
    }

    /// Canto do formulário na janela.
    pub fn form_origin(&self) -> Option<egui::Pos2> {
        self.designer.origin
    }

    /// Arma um componente da paleta para o próximo clique no formulário.
    pub fn choose_tool(&mut self, class: &'static str) {
        self.tool = Some(class);
    }

    /// Verdadeiro se nada se perde ou se a pessoa aceitou descartar.
    fn can_discard(&self) -> bool {
        !self.controller.modified
            || rfd::MessageDialog::new()
                .set_title("PasCraft")
                .set_description("O formulário tem mudanças que não foram salvas. Descartar?")
                .set_buttons(rfd::MessageButtons::YesNo)
                .set_level(rfd::MessageLevel::Warning)
                .show()
                == rfd::MessageDialogResult::Yes
    }

    fn open(&self) -> Option<PathBuf> {
        self.can_discard()
            .then(|| rfd::FileDialog::new().add_filter("Formulário", &["lfm"]).pick_file())
            .flatten()
    }

    fn save_path(&self, ask: bool) -> Option<PathBuf> {
        match &self.controller.file {
            Some(file) if !ask => Some(file.clone()),
            _ => rfd::FileDialog::new()
                .add_filter("Formulário", &["lfm"])
                .set_file_name("unit1.lfm")
                .save_file(),
        }
    }

    fn toolbar(&self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let (new, open, save) = ui.input_mut(|i| {
            (i.consume_shortcut(&NEW), i.consume_shortcut(&OPEN), i.consume_shortcut(&SAVE))
        });
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            if (ui.button("Novo").clicked() || new) && self.can_discard() {
                actions.push(Action::New);
            }
            if ui.button("Abrir...").clicked() || open {
                actions.extend(self.open().map(Action::Open));
            }
            if ui.button("Salvar").clicked() || save {
                actions.extend(self.save_path(false).map(Action::Save));
            }
            if ui.button("Salvar como...").clicked() {
                actions.extend(self.save_path(true).map(Action::Save));
            }
        });
    }

    fn palette(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        ui.strong("Componentes");
        ui.add_space(4.0);
        for class in PALETTE {
            let selected = self.tool == Some(class);
            if ui.selectable_label(selected, *class).clicked() {
                self.tool = if selected { None } else { Some(class) };
            }
        }
        ui.add_space(8.0);
        let help = "Escolha um e clique no formulário.";
        ui.label(egui::RichText::new(help).small().color(theme::WEAK_TEXT));
    }

    fn status(&self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let problem = match &self.controller.status {
            HostStatus::Stopped(reason) => Some(reason.as_str()),
            _ if self.controller.stuck() => Some("O designer não está respondendo."),
            _ => None,
        };
        ui.horizontal(|ui| {
            if let Some(problem) = problem {
                ui.colored_label(theme::WARNING, problem);
                if ui.button("Reiniciar o designer").clicked() {
                    actions.push(Action::Restart);
                }
            } else if self.controller.status == HostStatus::Starting {
                ui.spinner();
                ui.label("Preparando o designer...");
            } else {
                ui.label(&self.controller.message);
            }
        });
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let file = self.controller.file.as_ref().and_then(|f| f.file_name());
        let name = file.map_or("Formulário novo".into(), |f| f.to_string_lossy());
        let mark = if self.controller.modified { "*" } else { "" };
        let title = format!("{mark}{name} - PasCraft");
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.controller.poll();
        let mut actions = Vec::new();

        if ui.input(|i| i.viewport().close_requested()) && !self.can_discard() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.tool = None;
        }

        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui, &mut actions));
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui, &mut actions));
        egui::Panel::left("palette").default_size(150.0).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.palette(ui));
        });
        egui::Panel::right("inspector").default_size(300.0).show(ui, |ui| {
            self.inspector.show(ui, &self.controller, &mut actions);
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(
            ui,
            |ui| self.designer.show(ui, &self.controller, &mut self.tool, &mut actions),
        );

        for action in actions {
            self.controller.run(action);
        }
        self.update_title(ui.ctx());
        if self.controller.busy() {
            // Só para notar um processo travado: as respostas já acordam a janela
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
    }
}

impl eframe::App for PasCraftMainView {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
