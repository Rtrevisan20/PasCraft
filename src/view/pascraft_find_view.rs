//! View: a barra de procurar e substituir, no arquivo ou no projeto, e a lista do que foi achado.

use eframe::egui::{self, Key, RichText, TextFormat, Ui, text::LayoutJob};

use super::pascraft_theme as theme;
use crate::controller::pascraft_project_search::SearchResults;
use crate::controller::pascraft_workspace::{Command, Document};
use crate::model::pascraft_search::{Found, Query, counted};
use crate::model::pascraft_shortcuts::{Shortcut, Shortcuts};
use crate::model::pascraft_text::{Pos, TextBuffer};

/// Onde estão as ocorrências do arquivo, para contar sem procurar a cada quadro.
#[derive(Default)]
struct Matches {
    of: Option<(u64, u64, Query)>,
    list: Vec<Pos>,
}

#[derive(Default)]
pub struct PasCraftFindView {
    pub open: bool,
    pub query: Query,
    pub with: String,
    pub replacing: bool,
    pub in_project: bool,
    focus: bool,
    matches: Matches,
}

/// O que a barra pediu.
#[derive(Default)]
pub struct FindOutcome {
    /// O cursor andou: a tela precisa acompanhar.
    pub moved: bool,
    pub status: Option<String>,
}

impl PasCraftFindView {
    /// `selected`: o texto selecionado no editor, se for de uma linha só.
    pub fn open(&mut self, selected: Option<String>, replacing: bool, in_project: bool) {
        if let Some(text) = selected {
            self.query.text = text;
        }
        (self.open, self.focus) = (true, true);
        (self.replacing, self.in_project) = (replacing, in_project);
    }

    /// O que destacar no editor.
    pub fn highlight(&self) -> Option<&Query> {
        (self.open && !self.query.text.is_empty()).then_some(&self.query)
    }

    /// "3 de 12", para o arquivo atual.
    fn count(&mut self, document: &Document) -> String {
        let key = (document.id, document.buffer.revision, self.query.clone());
        if self.matches.of.as_ref() != Some(&key) {
            let matcher = self.query.matcher();
            let lines = document.buffer.lines().iter().enumerate();
            self.matches.list = lines
                .flat_map(|(n, line)| matcher.matches(line).into_iter().map(move |r| Pos::new(n, r.start)))
                .collect();
            self.matches.of = Some(key);
        }
        let list = &self.matches.list;
        let here = document.buffer.selection().and_then(|(start, _)| list.binary_search(&start).ok());
        match (here, list.len()) {
            (_, 0) => "Nada encontrado".into(),
            (Some(at), total) => format!("{} de {total}", at + 1),
            (None, total) => counted(total, "encontrado"),
        }
    }

    fn step(&self, buffer: &mut TextBuffer, back: bool, outcome: &mut FindOutcome) {
        if buffer.find(&self.query, back) {
            outcome.moved = true;
        } else {
            outcome.status = Some(format!("\"{}\" não foi encontrado.", self.query.text));
        }
    }

    /// `document`: o código na tela. `project`: há um projeto, ou arquivos abertos, para procurar.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        mut document: Option<&mut Document>,
        keys: &[Shortcut],
        shortcuts: &Shortcuts,
        commands: &mut Vec<Command>,
        confirm: impl Fn(&str) -> bool,
    ) -> FindOutcome {
        let mut outcome = FindOutcome::default();
        let (mut next, mut back) =
            (keys.contains(&Shortcut::FindNext), keys.contains(&Shortcut::FindPrevious));
        if !self.open || (document.is_none() && !self.in_project) {
            // F3 repete a última busca, mesmo com a barra fechada
            if let Some(document) = document
                && (next || back)
                && !self.query.text.is_empty()
            {
                self.step(&mut document.buffer, back, &mut outcome);
            }
            return outcome;
        }
        let (mut one, mut all, mut project, mut close) = (false, false, false, false);
        egui::Panel::top("find").show(ui, |ui| {
            ui.add_space(3.0);
            egui::Grid::new("find grid").num_columns(2).show(ui, |ui| {
                ui.label("Procurar");
                ui.horizontal(|ui| {
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.query.text).desired_width(260.0),
                    );
                    if std::mem::take(&mut self.focus) {
                        field.request_focus();
                    }
                    if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        match (self.in_project, ui.input(|i| i.modifiers.shift)) {
                            (true, _) => project = true,
                            (false, true) => back = true,
                            (false, false) => next = true,
                        }
                        field.request_focus();
                    }
                    close |= field.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape));
                    ui.toggle_value(&mut self.query.match_case, "Aa")
                        .on_hover_text("Diferenciar maiúsculas de minúsculas");
                    ui.toggle_value(&mut self.query.whole_word, "Palavra")
                        .on_hover_text("Só palavras inteiras");
                    ui.toggle_value(&mut self.in_project, "No projeto")
                        .on_hover_text("Em todos os arquivos do projeto");
                    ui.separator();
                    if self.in_project {
                        project |= ui.button("Procurar").clicked();
                    } else {
                        let hint = |s| shortcuts.label(s);
                        back |= ui
                            .button("Anterior")
                            .on_hover_text(hint(Shortcut::FindPrevious))
                            .clicked();
                        next |=
                            ui.button("Próximo").on_hover_text(hint(Shortcut::FindNext)).clicked();
                    }
                    ui.toggle_value(&mut self.replacing, "Substituir");
                    close |= ui.small_button("×").on_hover_text("Fechar").clicked();
                    if !self.in_project
                        && !self.query.text.is_empty()
                        && let Some(document) = &document
                    {
                        let count = self.count(document);
                        ui.label(RichText::new(count).color(theme::weak_text()));
                    }
                });
                ui.end_row();
                if self.replacing {
                    ui.label("Trocar por");
                    ui.horizontal(|ui| {
                        let field =
                            ui.add(egui::TextEdit::singleline(&mut self.with).desired_width(260.0));
                        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        close |= field.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape));
                        if enter && !self.in_project {
                            one = true;
                            field.request_focus();
                        }
                        let ready = !self.query.text.is_empty();
                        if !self.in_project {
                            one |= ui.add_enabled(ready, egui::Button::new("Trocar esta")).clicked();
                        }
                        all = ui.add_enabled(ready, egui::Button::new("Trocar todas")).clicked();
                    });
                    ui.end_row();
                }
            });
            ui.add_space(3.0);
        });

        if self.query.text.is_empty() {
            (next, back, one, all, project) = (false, false, false, false, false);
        }
        if project {
            commands.push(Command::SearchProject(self.query.clone()));
        }
        if all && self.in_project {
            let question = format!(
                "Trocar \"{}\" por \"{}\" em todos os arquivos do projeto?\n\nOs arquivos mudados \
                 ficam abertos e sem salvar, para você conferir.",
                self.query.text, self.with
            );
            if confirm(&question) {
                let (query, with) = (self.query.clone(), self.with.clone());
                commands.push(Command::ReplaceInProject { query, with });
            }
        }
        if let Some(document) = &mut document
            && !self.in_project
        {
            let buffer = &mut document.buffer;
            if (one || all) && buffer.read_only {
                outcome.status = Some("Este arquivo é somente leitura.".into());
            } else if one {
                buffer.replace_found(&self.query, &self.with);
                self.step(buffer, false, &mut outcome);
            } else if all {
                let count = buffer.replace_all(&self.query, &self.with);
                outcome.status = Some(match count {
                    0 => format!("\"{}\" não foi encontrado.", self.query.text),
                    _ => format!("{}.", counted(count, "troca")),
                });
            } else if next || back {
                self.step(buffer, back, &mut outcome);
            }
        }
        if close {
            self.open = false;
        }
        outcome
    }
}

fn row_text(found: &Found) -> LayoutJob {
    let font = egui::FontId::monospace(12.5);
    let mut job = LayoutJob::default();
    let line = format!("{:>5}  ", found.line + 1);
    for (text, color) in [
        (&line, theme::line_number()),
        (&found.before, theme::text()),
        (&found.text, theme::warning()),
        (&found.after, theme::text()),
    ] {
        job.append(text, 0.0, TextFormat::simple(font.clone(), color));
    }
    job
}

/// A lista do que foi achado no projeto.
pub fn show_results(ui: &mut Ui, results: &SearchResults, commands: &mut Vec<Command>) {
    let shown: usize = results.files.iter().map(|f| f.found.len()).sum();
    let mut summary = match results.total {
        0 => format!("\"{}\" não foi encontrado no projeto.", results.query.text),
        total => {
            let files = counted(results.files.len(), "arquivo");
            format!("\"{}\": {total} em {files}.", results.query.text)
        }
    };
    if shown < results.total {
        summary += &format!(" A lista mostra os primeiros {shown}.");
    }
    ui.label(RichText::new(summary).color(theme::weak_text()));
    if !results.skipped.is_empty() {
        let names: Vec<_> = results.skipped.iter().map(|p| p.display().to_string()).collect();
        let text = format!("Sem conseguir ler: {}.", counted(names.len(), "arquivo"));
        ui.colored_label(theme::warning(), text).on_hover_text(names.join("\n"));
    }
    // Uma linha por arquivo e uma por ocorrência, para desenhar só as visíveis
    let mut rows = Vec::with_capacity(shown + results.files.len());
    for file in results.files.iter().filter(|f| !f.found.is_empty()) {
        rows.push((file, None));
        rows.extend(file.found.iter().map(|found| (file, Some(found))));
    }
    let height = ui.spacing().interact_size.y;
    egui::ScrollArea::both().id_salt("results").auto_shrink(false).show_rows(
        ui,
        height,
        rows.len(),
        |ui, range| {
            for (file, found) in &rows[range] {
                ui.horizontal(|ui| {
                    ui.set_height(height);
                    let Some(found) = found else {
                        let name = file.path.file_name().unwrap_or_default().to_string_lossy();
                        let text = format!("{name}  ({})", file.count);
                        let label = ui.label(RichText::new(text).color(theme::accent()));
                        label.on_hover_text(file.path.display().to_string());
                        return;
                    };
                    if ui.selectable_label(false, row_text(found)).clicked() {
                        commands.push(Command::Select {
                            file: file.path.clone(),
                            from: Pos::new(found.line, found.range.start),
                            to: Pos::new(found.line, found.range.end),
                        });
                    }
                });
            }
        },
    );
}
