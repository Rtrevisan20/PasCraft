//! View: a página das opções com os Linux onde os programas são executados.

use std::sync::{Arc, Mutex};

use eframe::egui::{self, RichText, Ui};

use super::pascraft_theme as theme;
use crate::controller::pascraft_linux::{Probe, Running, prepare};
use crate::model::pascraft_linux_targets::{LinuxOptions, LinuxTarget};

#[derive(Default)]
pub struct PasCraftLinuxView {
    probe: Option<Probe>,
    /// A resposta do último teste, e de qual conexão ela é.
    pub answer: Option<(Option<LinuxTarget>, Result<String, String>)>,
    /// O console em que a pessoa digita a senha.
    console: Option<Arc<Mutex<Running>>>,
}

impl PasCraftLinuxView {
    pub fn show(&mut self, ui: &mut Ui, options: &mut LinuxOptions) {
        let weak = |ui: &mut Ui, text: &str| {
            ui.add(egui::Label::new(RichText::new(text).color(theme::weak_text())).wrap());
        };
        if let Some(probe) = &self.probe
            && let Some(answer) = probe.poll()
        {
            self.answer = Some((probe.target.clone(), answer));
            self.probe = None;
        }
        weak(ui, "Onde o Executar e o Depurar abrem os programas compilados para Linux.");
        ui.add_space(6.0);
        ui.radio_value(&mut options.current, None, "WSL, o Linux deste Windows");
        for (index, target) in options.targets.iter().enumerate() {
            let title = match target.title() {
                "" => "Nova conexão".to_owned(),
                title => title.to_owned(),
            };
            ui.radio_value(&mut options.current, Some(index), title);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("Nova conexão").clicked() {
                options.targets.push(LinuxTarget::default());
                options.current = Some(options.targets.len() - 1);
            }
            if let Some(index) = options.current.filter(|i| *i < options.targets.len())
                && ui.button("Remover").clicked()
            {
                options.remove(index);
            }
        });
        ui.separator();
        let current = options.current;
        if let Some(target) = current.and_then(|i| options.targets.get_mut(i)) {
            fields(ui, target);
            ui.add_space(4.0);
            weak(ui, "A IDE entra com uma chave, e não guarda a senha. O Preparar o acesso abre um console \
                      e põe a chave lá: digite a senha nele, uma vez. Para ver a janela do programa, entre \
                      com este mesmo usuário na área de trabalho do Linux.");
        } else {
            weak(ui, "Não precisa de configuração. As janelas dos programas aparecem aqui no Windows.");
        }
        ui.add_space(6.0);
        let target = options.current().cloned();
        let problem = target.as_ref().and_then(|t| t.check().err());
        ui.horizontal(|ui| {
            let ready = problem.is_none() && self.probe.is_none();
            if ui.add_enabled(ready, egui::Button::new("Testar a conexão")).clicked() {
                let ctx = ui.ctx().clone();
                self.answer = None;
                self.probe = Some(Probe::start(target.clone(), Arc::new(move || ctx.request_repaint())));
            }
            if let Some(target) = &target
                && ui.add_enabled(ready, egui::Button::new("Preparar o acesso")).clicked()
            {
                match prepare(target) {
                    Ok(console) => {
                        self.answer = None;
                        self.console = Some(console);
                    }
                    Err(error) => self.answer = Some((Some(target.clone()), Err(error))),
                }
            }
            if self.probe.is_some() {
                ui.spinner();
                ui.label("Conectando...");
            }
        });
        if let Some(problem) = problem {
            weak(ui, &problem);
            return;
        }
        // Vale só para a conexão testada, como ela estava
        match &self.answer {
            Some((tested, Ok(text))) if *tested == target => {
                ui.add(egui::Label::new(text).wrap());
            }
            Some((tested, Err(text))) if *tested == target => {
                ui.add(egui::Label::new(RichText::new(text).color(theme::error())).wrap());
            }
            _ => {}
        }
    }
}

fn fields(ui: &mut Ui, target: &mut LinuxTarget) {
    egui::Grid::new("linux").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
        let mut text = |label: &str, value: &mut String, hint: &str| {
            let name = ui.label(label);
            ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(300.0)).labelled_by(name.id);
            ui.end_row();
        };
        text("Nome", &mut target.name, "servidor da loja");
        text("Endereço", &mut target.host, "192.168.0.20");
        text("Usuário", &mut target.user, "maria");
        text("Pasta de destino", &mut target.folder, "pascraft");
        text("Chave", &mut target.key, "a do PasCraft");
        let name = ui.label("Porta");
        ui.add(egui::DragValue::new(&mut target.port).range(1..=65535)).labelled_by(name.id);
        ui.end_row();
    });
}
