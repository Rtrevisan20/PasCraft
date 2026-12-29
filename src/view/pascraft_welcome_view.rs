//! View: a página inicial, com os projetos recentes.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use eframe::egui::{self, Align, Layout, RichText, Sense, Ui, vec2};

use super::pascraft_widgets::{bold, primary_button, section};
use super::{pascraft_icons as icons, pascraft_theme as theme};
use crate::controller::pascraft_host_build::find_fpc;
use crate::controller::pascraft_lazarus::lazarus_dir;
use crate::controller::pascraft_workspace::PasCraftWorkspace;
use crate::model::pascraft_project::Project;
use crate::model::pascraft_shortcuts::Shortcut;

const SITE: &str = "https://github.com/Rtrevisan20/PasCraft";
/// Abaixo desta largura, uma coluna só.
const TWO_COLUMNS: f32 = 700.0;

/// O que a pessoa escolheu na página.
#[derive(Debug, PartialEq)]
pub enum Choice {
    New,
    Open,
    Recent(PathBuf),
    /// Tira da lista, e não do disco.
    Forget(PathBuf),
}

struct Recent {
    file: PathBuf,
    forms: usize,
    changed: Option<SystemTime>,
}

#[derive(Default)]
pub struct PasCraftWelcomeView {
    /// Ler os projetos a cada quadro seria lento: só quando a lista muda.
    recent: Vec<Recent>,
    compiler: (PathBuf, String),
}

fn read(file: &Path) -> Recent {
    let units = Project::load(file, &lazarus_dir()).map(|p| p.units).unwrap_or_default();
    let forms: Vec<PathBuf> =
        units.iter().map(|u| u.with_extension("lfm")).filter(|f| f.is_file()).collect();
    let changed = units
        .iter()
        .chain(&forms)
        .map(PathBuf::as_path)
        .chain([file])
        .filter_map(|f| f.metadata().ok()?.modified().ok())
        .max();
    Recent { file: file.to_owned(), forms: forms.len(), changed }
}

pub fn ago(time: Duration) -> String {
    let minutes = time.as_secs() / 60;
    let count = |n: u64, one: &str, many: &str| format!("há {n} {}", if n == 1 { one } else { many });
    match minutes {
        0 => "agora".into(),
        1..60 => count(minutes, "minuto", "minutos"),
        60..1440 => count(minutes / 60, "hora", "horas"),
        1440..43200 => count(minutes / 1440, "dia", "dias"),
        43200..525600 => count(minutes / 43200, "mês", "meses"),
        _ => count(minutes / 525600, "ano", "anos"),
    }
}

fn weak(text: impl Into<String>) -> RichText {
    RichText::new(text).color(theme::weak_text())
}

impl PasCraftWelcomeView {
    pub fn show(&mut self, ui: &mut Ui, workspace: &mut PasCraftWorkspace) -> Option<Choice> {
        let files = workspace.session.recent();
        if !self.recent.iter().map(|r| &r.file).eq(&files) {
            self.recent = files.iter().map(|f| read(f)).collect();
        }
        let lazarus = lazarus_dir();
        if self.compiler.0 != lazarus {
            let fpc = find_fpc(&lazarus).ok();
            let version = fpc.and_then(|bin| {
                Some(bin.parent()?.parent()?.file_name()?.to_string_lossy().into_owned())
            });
            self.compiler = (lazarus, version.unwrap_or_default());
        }
        let mut choice = None;
        egui::ScrollArea::vertical().id_salt("welcome").auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(36, 32)).show(ui, |ui| {
                if ui.available_width() < TWO_COLUMNS {
                    self.start(ui, workspace, &mut choice);
                    ui.add_space(28.0);
                    self.projects(ui, &mut choice);
                    return;
                }
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(230.0);
                        self.start(ui, workspace, &mut choice);
                    });
                    ui.add_space(36.0);
                    ui.vertical(|ui| {
                        ui.vertical_centered(|ui| {
                            let (logo, _) = ui.allocate_exact_size(vec2(120.0, 120.0), Sense::hover());
                            icons::logo(ui.painter(), logo);
                        });
                        ui.add_space(24.0);
                        self.projects(ui, &mut choice);
                    });
                });
            });
        });
        choice
    }

    /// A coluna do nome, dos comandos e das escolhas.
    fn start(&self, ui: &mut Ui, workspace: &mut PasCraftWorkspace, choice: &mut Option<Choice>) {
        ui.label(RichText::new("PasCraft").font(bold(30.0)));
        ui.label(weak("Programas em Pascal, com formulários"));
        ui.add_space(4.0);
        let mut version = format!("Versão {}", env!("CARGO_PKG_VERSION"));
        if !self.compiler.1.is_empty() {
            version += &format!("  ·  Free Pascal {}", self.compiler.1);
        }
        ui.label(weak(version).small()).on_hover_text(self.compiler.0.display().to_string());

        ui.add_space(24.0);
        section(ui, "Começar");
        ui.add_space(6.0);
        if primary_button(ui, "Novo projeto...", false).clicked() {
            *choice = Some(Choice::New);
        }
        ui.add_space(2.0);
        if ui.button("Abrir projeto ou arquivo...").clicked() {
            *choice = Some(Choice::Open);
        }

        ui.add_space(24.0);
        section(ui, "Ao iniciar");
        ui.add_space(4.0);
        ui.checkbox(&mut workspace.options.options.reopen, "Reabrir o último projeto");

        ui.add_space(24.0);
        section(ui, "Atalhos");
        ui.add_space(4.0);
        let shortcuts = &workspace.options.options.shortcuts;
        egui::Grid::new("welcome-shortcuts").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
            for (text, shortcut) in [
                ("Executar", Shortcut::Run),
                ("Código ou formulário", Shortcut::ToggleForm),
                ("Novo formulário", Shortcut::NewForm),
                ("Dividir o editor", Shortcut::Split),
                ("Autocompletar", Shortcut::Complete),
            ] {
                let keys = shortcuts.label(shortcut);
                if !keys.is_empty() {
                    ui.label(text);
                    ui.label(weak(keys));
                    ui.end_row();
                }
            }
        });

        ui.add_space(24.0);
        section(ui, "Ajuda");
        ui.add_space(4.0);
        ui.hyperlink_to("Como usar", format!("{SITE}#usar"));
        ui.hyperlink_to("Relatar um problema", format!("{SITE}/issues"));
    }

    fn projects(&self, ui: &mut Ui, choice: &mut Option<Choice>) {
        ui.horizontal(|ui| {
            section(ui, "Projetos recentes");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.recent.is_empty() {
                    ui.label(weak("Última mudança").small());
                }
            });
        });
        ui.add_space(6.0);
        if self.recent.is_empty() {
            ui.label(weak("Nenhum ainda. Os projetos que você abrir aparecem aqui."));
            return;
        }
        let now = SystemTime::now();
        for project in &self.recent {
            if let Some(chosen) = row(ui, project, now) {
                *choice = Some(chosen);
            }
        }
        ui.add_space(6.0);
        ui.label(weak("O × só tira o projeto da lista: nada é apagado do disco.").small());
    }
}

fn row(ui: &mut Ui, project: &Recent, now: SystemTime) -> Option<Choice> {
    let name = project.file.file_stem().unwrap_or_default().to_string_lossy();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, name.as_ref())
    });
    let fill = if response.hovered() { theme::selected() } else { theme::raised() };
    ui.painter().rect(
        rect,
        6.0,
        fill,
        egui::Stroke::new(1.0, theme::border()),
        egui::StrokeKind::Inside,
    );
    let mut forget = false;
    let mut inside = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(12.0, 6.0)))
            .layout(Layout::right_to_left(Align::Center)),
    );
    let ui = &mut inside;
    // Os textos não podem pegar o clique da linha
    let text = |ui: &mut Ui, text: RichText| {
        ui.add(egui::Label::new(text).selectable(false).truncate());
    };
    forget |= ui.button("×").on_hover_text("Tirar da lista").clicked();
    ui.add_space(8.0);
    let since = project.changed.and_then(|c| now.duration_since(c).ok()).unwrap_or_default();
    text(ui, weak(if project.changed.is_some() { ago(since) } else { String::new() }));
    ui.add_space(12.0);
    text(
        ui,
        weak(match project.forms {
            0 => "sem formulário".to_owned(),
            1 => "1 formulário".to_owned(),
            n => format!("{n} formulários"),
        }),
    );
    ui.add_space(12.0);
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        text(ui, RichText::new(name.as_ref()).font(bold(14.0)));
        let folder = project.file.parent().unwrap_or(Path::new(""));
        text(ui, weak(folder.display().to_string()).small());
    });
    if forget {
        return Some(Choice::Forget(project.file.clone()));
    }
    response.clicked().then(|| Choice::Recent(project.file.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_long_ago() {
        let minutes = |n: u64| ago(Duration::from_secs(n * 60));
        assert_eq!((minutes(0).as_str(), minutes(1).as_str()), ("agora", "há 1 minuto"));
        assert_eq!((minutes(125).as_str(), minutes(1440).as_str()), ("há 2 horas", "há 1 dia"));
        assert_eq!((minutes(90000).as_str(), minutes(600000).as_str()), ("há 2 meses", "há 1 ano"));
    }
}
