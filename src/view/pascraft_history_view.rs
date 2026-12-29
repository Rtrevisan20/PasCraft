//! View: as versões gravadas de um arquivo, comparadas com o que está no editor.

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use eframe::egui::{self, Color32, Layout, RichText, Sense, Ui, pos2, vec2};

use super::pascraft_theme as theme;
use super::pascraft_welcome_view::ago;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_versions::Version;
use crate::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use crate::model::pascraft_changes::{DiffKind, DiffLine, diff};

/// Linhas iguais mostradas em volta de cada mudança.
const CONTEXT: usize = 3;

enum Row {
    Line(DiffLine),
    /// Linhas iguais que ficaram de fora.
    Gap(usize),
    /// O nome do arquivo comparado a seguir.
    File(String),
}

#[derive(Default)]
pub struct PasCraftHistoryView {
    pub versions: Vec<Version>,
    /// De que arquivo, e em que momento do histórico, `versions` foi lida.
    source: Option<(PathBuf, u64)>,
    pub selected: usize,
    /// O texto da versão contra o de agora, e para o que isso foi calculado.
    rows: Vec<Row>,
    compared: Option<(u64, u64, Option<String>)>,
    counts: (usize, usize),
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn FileTimeToLocalFileTime(utc: *const u64, local: *mut u64) -> i32;
    fn FileTimeToSystemTime(time: *const u64, parts: *mut [u16; 8]) -> i32;
}

/// "29/12/2026 15:32", no horário do computador.
fn local_time(millis: u64) -> String {
    // O Windows conta de 1601, em passos de 100 ns
    let utc = (millis + 11_644_473_600_000) * 10_000;
    let (mut local, mut p) = (0u64, [0u16; 8]);
    // SAFETY: os ponteiros são de variáveis vivas. FILETIME são 8 bytes, com a metade baixa
    // primeiro, como o u64 no Windows; SYSTEMTIME são 8 números de 16 bits.
    let ok = unsafe {
        FileTimeToLocalFileTime(&utc, &mut local) != 0 && FileTimeToSystemTime(&local, &mut p) != 0
    };
    if !ok {
        return String::new();
    }
    format!("{:02}/{:02}/{} {:02}:{:02}", p[3], p[1], p[0], p[4], p[5])
}

fn lines(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_owned).collect()
}

/// Só as mudanças, com algumas linhas em volta.
fn changes_only(list: Vec<DiffLine>) -> Vec<Row> {
    let mut near = vec![false; list.len()];
    for (at, _) in list.iter().enumerate().filter(|(_, l)| l.kind != DiffKind::Same) {
        let end = (at + CONTEXT + 1).min(list.len());
        near[at.saturating_sub(CONTEXT)..end].fill(true);
    }
    let (mut rows, mut hidden) = (Vec::new(), 0);
    for (line, near) in list.into_iter().zip(near) {
        if !near {
            hidden += 1;
            continue;
        }
        if hidden > 0 {
            rows.push(Row::Gap(std::mem::take(&mut hidden)));
        }
        rows.push(Row::Line(line));
    }
    if hidden > 0 && !rows.is_empty() {
        rows.push(Row::Gap(hidden));
    }
    rows
}

impl PasCraftHistoryView {
    fn load(&mut self, workspace: &PasCraftWorkspace, path: &Path) {
        let source = (path.to_owned(), workspace.versions.revision);
        if self.source.as_ref() == Some(&source) {
            return;
        }
        let same_file = self.source.as_ref().is_some_and(|(old, _)| old == path);
        let time = self.versions.get(self.selected).filter(|_| same_file).map(|v| v.time);
        self.versions = workspace.versions.list(path);
        // A versão escolhida continua escolhida quando outra entra
        let kept = time.and_then(|time| self.versions.iter().position(|v| v.time == time));
        self.selected = kept.unwrap_or(0);
        self.source = Some(source);
        self.compared = None;
    }

    fn compare(&mut self, workspace: &PasCraftWorkspace) {
        let (Some(document), Some(version)) = (workspace.document(), self.versions.get(self.selected))
        else {
            return;
        };
        let form = workspace.designer.form(document.id).map(|f| f.lfm.replace("\r\n", "\n"));
        let key = (version.time, document.buffer.revision, form);
        if self.compared.as_ref() == Some(&key) {
            return;
        }
        let code = diff(&lines(&version.code), document.buffer.lines());
        let form = version.form.as_ref().zip(key.2.as_ref());
        let form = form.filter(|(old, new)| old != new).map(|(old, new)| diff(&lines(old), &lines(new)));
        let count = |kind| {
            code.iter().chain(form.iter().flatten()).filter(|l| l.kind == kind).count()
        };
        self.counts = (count(DiffKind::Added), count(DiffKind::Removed));
        self.rows = changes_only(code);
        if let Some(form) = form {
            let name = document.path.with_extension("lfm");
            self.rows.push(Row::File(name.file_name().unwrap_or_default().to_string_lossy().into()));
            self.rows.extend(changes_only(form));
        }
        self.compared = Some(key);
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        workspace: &PasCraftWorkspace,
        commands: &mut Vec<Command>,
    ) {
        let Some(document) = workspace.document() else { return };
        self.load(workspace, &document.path);
        if self.versions.is_empty() {
            ui.centered_and_justified(|ui| {
                let text = "Ainda não há versões deste arquivo.\nCada vez que você salvar, uma \
                            fica guardada aqui.";
                ui.label(RichText::new(text).color(theme::weak_text()));
            });
            return;
        }
        self.compare(workspace);
        let full = ui.available_rect_before_wrap();
        let (left, right) = full.split_left_right_at_x(full.left() + 210.0);
        let mut side = ui.new_child(egui::UiBuilder::new().id_salt("versions").max_rect(left.shrink(6.0)));
        self.list(&mut side);
        ui.painter().vline(right.left(), full.y_range(), egui::Stroke::new(1.0, theme::border()));
        let area = right.shrink2(vec2(8.0, 6.0));
        let mut body = ui.new_child(
            egui::UiBuilder::new().id_salt("diff").max_rect(area).layout(Layout::top_down(egui::Align::Min)),
        );
        self.changes(&mut body, workspace.options.options.editor.font_size, commands);
    }

    fn list(&mut self, ui: &mut Ui) {
        let now = UNIX_EPOCH.elapsed().unwrap_or_default();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (index, version) in self.versions.iter().enumerate() {
                let size = vec2(ui.available_width(), 38.0);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                let when = local_time(version.time);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, index == self.selected, &when)
                });
                let fill = match (index == self.selected, response.hovered()) {
                    (true, _) => theme::selected(),
                    (_, true) => theme::raised(),
                    _ => Color32::TRANSPARENT,
                };
                ui.painter().rect_filled(rect, 5.0, fill);
                let text = |y: f32, text: String, style: egui::TextStyle, color| {
                    let at = pos2(rect.left() + 10.0, rect.top() + y);
                    let font = style.resolve(ui.style());
                    ui.painter().text(at, egui::Align2::LEFT_CENTER, text, font, color);
                };
                text(12.0, when, egui::TextStyle::Button, theme::text());
                let since = now.saturating_sub(Duration::from_millis(version.time));
                let first = if index == 0 { "  ·  a mais nova" } else { "" };
                let below = format!("{}{first}", ago(since));
                text(27.0, below, egui::TextStyle::Small, theme::weak_text());
                if response.clicked() {
                    self.selected = index;
                }
            }
        });
    }

    fn changes(&self, ui: &mut Ui, font_size: f32, commands: &mut Vec<Command>) {
        let Some(version) = self.versions.get(self.selected) else { return };
        ui.horizontal(|ui| {
            let same = self.rows.is_empty();
            let text = if same {
                "Igual ao que está no editor.".to_owned()
            } else {
                "O que mudou desta versão até agora:".to_owned()
            };
            ui.label(RichText::new(text).color(theme::weak_text()));
            if !same {
                ui.label(RichText::new(format!("+{}", self.counts.0)).color(theme::added()));
                ui.label(RichText::new(format!("−{}", self.counts.1)).color(theme::error()));
            }
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let button = ui.add_enabled_ui(!same, |ui| primary_button(ui, "Voltar a esta versão", false));
                let hint = "Troca o texto no editor, sem salvar. O de agora também fica no histórico.";
                if button.inner.on_hover_text(hint).clicked() {
                    commands.push(Command::RestoreVersion(version.clone()));
                }
            });
        });
        ui.add_space(4.0);
        let font = egui::FontId::monospace(font_size);
        let height = ui.fonts_mut(|f| f.row_height(&font)) + 2.0;
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::both().auto_shrink(false).show_rows(ui, height, self.rows.len(), |ui, range| {
            for row in &self.rows[range] {
                let number = |n: usize| if n == 0 { String::new() } else { n.to_string() };
                let (text, color, fill) = match row {
                    Row::Gap(n) => (format!("      ⋯ {n} linhas iguais"), theme::weak_text(), None),
                    Row::File(name) => (format!("      {name}"), theme::accent(), None),
                    Row::Line(line) => {
                        let (mark, fill) = match line.kind {
                            DiffKind::Same => (' ', None),
                            DiffKind::Added => ('+', Some(theme::added())),
                            DiffKind::Removed => ('−', Some(theme::error())),
                        };
                        let (old, new) = (number(line.old), number(line.new));
                        let text = line.text.replace('\t', "    ");
                        (format!("{old:>5} {new:>5} {mark} {text}"), theme::text(), fill)
                    }
                };
                let galley = ui.painter().layout_no_wrap(text, font.clone(), color);
                let width = ui.available_width().max(galley.size().x + 8.0);
                let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                if let Some(fill) = fill {
                    ui.painter().rect_filled(rect, 0.0, fill.gamma_multiply(0.18));
                }
                ui.painter().galley(rect.min + vec2(0.0, 1.0), galley, color);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_only_what_changed() {
        let old: Vec<String> = (0..30).map(|n| n.to_string()).collect();
        let mut new = old.clone();
        new[15] = "x".into();
        let rows = changes_only(diff(&old, &new));
        assert!(matches!((&rows[0], rows.last()), (Row::Gap(12), Some(Row::Gap(11)))));
        assert_eq!(rows.len(), 2 + 2 + 2 * CONTEXT);
        assert!(changes_only(diff(&old, &old)).is_empty());
    }

    #[test]
    fn writes_the_local_time() {
        let text = local_time(1_798_560_000_000);
        // 29/12/2026 no fuso de qualquer lugar é dia 28, 29 ou 30
        assert!(text.len() == 16 && text.contains("/12/2026 "), "{text}");
    }
}
