//! View: os campos de uma tabela, com a janela que cria um campo.

use std::collections::HashMap;

use eframe::egui::{self, Align2, Event, EventFilter, Id, Key, Modifiers, RichText, ScrollArea, Sense, TextEdit, Ui, vec2};

use serde_json::{Value, json};

use super::pascraft_database_view::{
    Asker, TABLE, connection_text, error_label, has_fields_window, needs_password, source_text, value,
};
use super::pascraft_theme as theme;
use super::pascraft_widgets::{primary_button, section};
use crate::controller::pascraft_database_tool::Question;
use crate::controller::pascraft_designer::{Action, PasCraftDesigner};
use crate::model::pascraft_design::{Component, Design};
use crate::model::pascraft_fields::{
    DATA, FieldInfo, KINDS, LOOKUP, NewField, TYPES, adapt, component_name, default_size, problem,
};

/// A largura das caixas da janela de um campo.
const LINE: f32 = 340.0;

struct Draft {
    new: NewField,
    /// O nome do componente acompanha o do campo, até a pessoa mudar.
    follows: bool,
    error: Option<String>,
    opening: bool,
}

/// O que a pessoa pediu, pelo teclado, pelo menu ou por um botão.
#[derive(Clone, PartialEq)]
enum Ask {
    New,
    Choose,
    All,
    Cut,
    Copy,
    Paste(String),
    Delete,
    SelectAll,
    /// O campo de antes ou o de depois.
    Step(i32),
    Close,
}

/// Os campos que o banco diz que a consulta tem: no designer ela nunca abre.
#[derive(Default)]
struct Remote {
    /// O nome da conexão e o SQL, ou o nome da tabela, de quando a consulta estava selecionada.
    connection: String,
    source: String,
    /// O último pedido, sem a senha.
    asked: Option<Value>,
    needs_password: bool,
    question: Option<Question>,
    found: Vec<FieldInfo>,
    /// O que falta preencher, ou o que o banco respondeu.
    missing: Option<String>,
    error: Option<String>,
}

impl Remote {
    /// Pergunta de novo quando a conexão ou o SQL muda, ou se `again`.
    fn update(
        &mut self, controller: &PasCraftDesigner, table: &Component, asker: &Asker, passwords: &mut HashMap<String, String>, again: bool,
    ) {
        if let Some(result) = self.question.as_ref().and_then(Question::poll) {
            self.question = None;
            match result {
                Ok(reply) => self.found = reply.fields,
                Err(error) => self.error = Some(error),
            }
        }
        if controller.busy() {
            return;
        }
        let design = &controller.design;
        // Com um campo selecionado, as propriedades são as dele
        if design.selection.len() == 1 && design.selected == table.name {
            self.connection = value(design, "Connection");
            self.source = source_text(design, &table.class);
        }
        let is_table = table.class == TABLE;
        let text = match connection_text(controller, &self.connection) {
            Ok(_) if self.source.trim().is_empty() => {
                Err(if is_table { "Escolha a tabela primeiro." } else { "Escreva o SQL primeiro." }.to_owned())
            }
            other => other,
        };
        let text = match text {
            Ok(text) => text,
            Err(missing) => {
                *self = Self {
                    connection: std::mem::take(&mut self.connection),
                    source: std::mem::take(&mut self.source),
                    missing: Some(missing),
                    ..Default::default()
                };
                return;
            }
        };
        self.missing = None;
        self.needs_password = needs_password(&text);
        let mut request = json!({"cmd": "fields", "connection": text});
        request[if is_table { "table" } else { "sql" }] = self.source.clone().into();
        if !again && self.asked.as_ref() == Some(&request) {
            return;
        }
        self.asked = Some(request.clone());
        (self.question, self.error) = (None, None);
        self.found.clear();
        if self.needs_password {
            let password = passwords.entry(format!("{}.{}", design.form, self.connection)).or_default();
            // Tentar sem a senha só mostraria um erro
            if password.is_empty() {
                return;
            }
            request["set"] = json!({"Password": password});
        }
        self.question = Some(asker.ask(request));
    }

    /// Verdadeiro se a pessoa pediu para buscar de novo.
    fn show(&self, ui: &mut Ui, form: &str, passwords: &mut HashMap<String, String>) -> bool {
        if let Some(missing) = &self.missing {
            ui.label(RichText::new(missing).color(theme::warning()));
            return false;
        }
        let mut again = false;
        if self.needs_password {
            ui.horizontal(|ui| {
                ui.label("Senha do banco");
                let password = passwords.entry(format!("{form}.{}", self.connection)).or_default();
                ui.add(TextEdit::singleline(password).password(true).desired_width(120.0));
            });
        }
        ui.horizontal(|ui| {
            if self.question.is_some() {
                ui.spinner();
                ui.label(RichText::new("Buscando os campos no banco...").color(theme::weak_text()));
            } else {
                again = ui.button("Buscar no banco").on_hover_text("Busca de novo os campos que ele tem").clicked();
            }
        });
        if let Some(error) = &self.error {
            error_label(ui, error);
        }
        again
    }
}

#[derive(Default)]
pub struct PasCraftFieldsView {
    /// Só em uma consulta.
    remote: Option<Remote>,
    /// Buscar os campos de novo.
    again: bool,
    /// O formulário e a tabela.
    table: Option<(String, String)>,
    draft: Option<Draft>,
    /// Os campos que só têm a definição, e quais a pessoa marcou.
    choosing: Option<Vec<(FieldInfo, bool)>>,
    asked: Vec<Ask>,
    focus: bool,
}

/// Esc cancela, mas um clique fora não: ele perderia o que a pessoa digitou.
pub(super) fn cancelled<T>(ctx: &egui::Context, modal: &egui::ModalResponse<T>) -> bool {
    modal.is_top_modal
        && !modal.any_popup_open
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

fn list_id() -> Id {
    Id::unique("table fields")
}

fn taken(design: &Design, name: &str) -> bool {
    design.form.eq_ignore_ascii_case(name) || design.components.iter().any(|c| c.name.eq_ignore_ascii_case(name))
}

/// Transforma as definições em campos do formulário.
fn from_definitions(design: &Design, table: &str, fields: &[&FieldInfo]) -> Action {
    let mut items: Vec<NewField> = Vec::new();
    for field in fields {
        let used = |n: &str| taken(design, n) || items.iter().any(|i| i.component.eq_ignore_ascii_case(n));
        items.push(NewField {
            field: field.field.clone(),
            component: component_name(table, &field.field, used),
            data_type: field.kind.clone(),
            size: field.size,
            kind: DATA.into(),
            ..Default::default()
        });
    }
    Action::AddFields { table: table.to_owned(), items }
}

fn combo<'a>(ui: &mut Ui, id: &str, value: &mut String, options: impl Iterator<Item = &'a str>) -> bool {
    let options: Vec<&str> = options.collect();
    if options.is_empty() {
        // Uma consulta fechada ainda não diz os campos dela
        return ui.add(TextEdit::singleline(value).desired_width(LINE)).changed();
    }
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).selected_text(value.as_str()).width(LINE).show_ui(ui, |ui| {
        for option in options {
            if ui.selectable_label(value == option, option).clicked() && value != option {
                *value = option.to_owned();
                changed = true;
            }
        }
    });
    changed
}

impl Draft {
    fn new(table: &str) -> Self {
        let new = NewField { kind: DATA.into(), component: table.to_owned(), ..Default::default() };
        Self { new, follows: true, error: None, opening: true }
    }

    fn properties(&mut self, ui: &mut Ui, design: &Design, table: &Component) {
        ui.label("Nome:");
        let name = ui.add(TextEdit::singleline(&mut self.new.field).desired_width(LINE));
        if std::mem::take(&mut self.opening) {
            name.request_focus();
        }
        if name.changed() && self.follows {
            self.new.component = component_name(&table.name, self.new.field.trim(), |n| taken(design, n));
        }
        ui.end_row();

        ui.label("Componente:");
        let component = ui.add(TextEdit::singleline(&mut self.new.component).desired_width(LINE));
        if component.changed() {
            self.follows = self.new.component.is_empty();
        }
        ui.end_row();

        ui.label("Tipo:");
        ui.horizontal(|ui| {
            let new = &mut self.new;
            let shown = TYPES.iter().find(|t| t.0 == new.data_type).map_or("", |t| t.1);
            egui::ComboBox::from_id_salt("field type").width(250.0).selected_text(shown).show_ui(ui, |ui| {
                for (value, text, size) in TYPES {
                    if ui.selectable_label(new.data_type == *value, *text).clicked() {
                        new.data_type = (*value).to_owned();
                        new.size = *size;
                    }
                }
            });
            let sized = default_size(&new.data_type) > 0;
            ui.add_enabled_ui(sized, |ui| {
                let decimal = matches!(new.data_type.as_str(), "ftBCD" | "ftFMTBcd");
                ui.label(if decimal { "Casas:" } else { "Tamanho:" });
                ui.add(egui::DragValue::new(&mut new.size).range(0..=8000));
            });
        });
        ui.end_row();
    }

    fn lookup(&mut self, ui: &mut Ui, design: &Design, table: &Component) {
        let new = &mut self.new;
        let names = |c: Option<&Component>| -> Vec<FieldInfo> {
            c.and_then(|c| c.fields.clone()).unwrap_or_default()
        };
        let own = names(Some(table));
        ui.label("Campo com o código:");
        combo(ui, "keys", &mut new.keys, own.iter().map(|f| f.field.as_str()));
        ui.end_row();
        ui.label("Outra tabela:");
        let others = design.components.iter().filter(|c| c.fields.is_some() && c.name != table.name);
        if combo(ui, "source", &mut new.source, others.map(|c| c.name.as_str())) {
            new.source_keys.clear();
            new.result.clear();
        }
        ui.end_row();
        let theirs = names(design.find(&new.source));
        ui.label("Código na outra:");
        combo(ui, "source keys", &mut new.source_keys, theirs.iter().map(|f| f.field.as_str()));
        ui.end_row();
        ui.label("Campo que aparece:");
        if combo(ui, "result", &mut new.result, theirs.iter().map(|f| f.field.as_str()))
            && let Some(field) = theirs.iter().find(|f| f.field == new.result)
            && TYPES.iter().any(|t| t.0 == field.kind)
        {
            // O tipo é o do campo que aparece
            (new.data_type, new.size) = (field.kind.clone(), field.size);
        }
        ui.end_row();
    }

    /// `Some(None)`: cancelou.
    fn show(&mut self, ctx: &egui::Context, design: &Design, table: &Component) -> Option<Option<NewField>> {
        let mut answer = None;
        let modal = egui::Modal::new(Id::unique("new field")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.strong(format!("Novo campo de {}", table.name));
            ui.add_space(6.0);
            let grid = |id: &str| egui::Grid::new(id.to_owned()).num_columns(2).spacing(vec2(12.0, 8.0)).min_col_width(130.0);
            grid("field properties").show(ui, |ui| self.properties(ui, design, table));
            ui.add_space(6.0);
            section(ui, "De onde vem o valor");
            ui.horizontal_wrapped(|ui| {
                for (value, text, hint) in KINDS {
                    ui.radio_value(&mut self.new.kind, (*value).to_owned(), *text).on_hover_text(*hint);
                }
            });
            ui.add_space(6.0);
            section(ui, "Ligação com outra tabela");
            ui.add_enabled_ui(self.new.kind == LOOKUP, |ui| {
                grid("field lookup").show(ui, |ui| self.lookup(ui, design, table));
            });
            if let Some(error) = &self.error {
                ui.add_space(4.0);
                error_label(ui, error);
            }
            ui.add_space(8.0);
            let enter = !egui::Popup::is_any_open(ui.ctx()) && ui.input(|i| i.key_pressed(Key::Enter));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "OK", false).clicked() || enter {
                    let fields = table.fields.as_deref().unwrap_or_default();
                    self.error = problem(&self.new, fields, |n| taken(design, n));
                    if self.error.is_none() {
                        let mut new = self.new.clone();
                        if new.kind != LOOKUP {
                            for text in [&mut new.keys, &mut new.source, &mut new.source_keys, &mut new.result] {
                                text.clear();
                            }
                        }
                        answer = Some(Some(new));
                    }
                }
                if ui.button("Cancelar").clicked() {
                    answer = Some(None);
                }
            });
        });
        if cancelled(ctx, &modal) && answer.is_none() {
            answer = Some(None);
        }
        answer
    }
}

impl PasCraftFieldsView {
    pub fn open(&mut self, form: &str, table: &str) {
        *self = Self { table: Some((form.to_owned(), table.to_owned())), focus: true, ..Default::default() };
    }

    /// As teclas da lista, antes que virem atalhos da IDE: Ctrl+N também é "Nova unit".
    pub fn take_keys(&mut self, ctx: &egui::Context) {
        let focused = ctx.memory(|m| m.has_focus(list_id()));
        if self.table.is_none() || self.draft.is_some() || self.choosing.is_some() || !focused {
            return;
        }
        let asked = &mut self.asked;
        ctx.input_mut(|i| {
            for (key, modifiers, ask) in [
                (Key::A, Modifiers::COMMAND, Ask::Choose),
                (Key::N, Modifiers::COMMAND, Ask::New),
                (Key::F, Modifiers::COMMAND, Ask::All),
                (Key::L, Modifiers::COMMAND, Ask::SelectAll),
                (Key::Insert, Modifiers::NONE, Ask::New),
                (Key::Delete, Modifiers::NONE, Ask::Delete),
                (Key::ArrowUp, Modifiers::NONE, Ask::Step(-1)),
                (Key::ArrowDown, Modifiers::NONE, Ask::Step(1)),
                (Key::Escape, Modifiers::NONE, Ask::Close),
            ] {
                if i.consume_key(modifiers, key) {
                    asked.push(ask);
                }
            }
            i.events.retain(|event| {
                asked.push(match event {
                    Event::Copy => Ask::Copy,
                    Event::Cut => Ask::Cut,
                    Event::Paste(text) => Ask::Paste(text.clone()),
                    _ => return true,
                });
                false
            });
        });
    }

    fn menu(&mut self, ui: &mut Ui, some: bool, definitions: bool) {
        for (ask, text, key, on) in [
            (Ask::New, "Novo campo...", "Ctrl+N", true),
            (Ask::Choose, "Adicionar campos...", "Ctrl+A", definitions),
            (Ask::All, "Adicionar todos os campos", "Ctrl+F", definitions),
            (Ask::Cut, "Recortar", "Ctrl+X", some),
            (Ask::Copy, "Copiar", "Ctrl+C", some),
            (Ask::Paste(String::new()), "Colar", "Ctrl+V", true),
            (Ask::Delete, "Apagar", "Del", some),
            (Ask::SelectAll, "Selecionar todos", "Ctrl+L", true),
        ] {
            if ask == Ask::Cut {
                ui.separator();
            }
            if ui.add_enabled(on, egui::Button::new(text).shortcut_text(key)).clicked() {
                self.focus = true;
                if matches!(ask, Ask::Paste(_)) {
                    // O texto chega como se fosse um Ctrl+V
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                } else {
                    self.asked.push(ask);
                }
                ui.close();
            }
        }
    }

    fn list(&mut self, ui: &mut Ui, design: &Design, fields: &[&FieldInfo], definitions: bool, actions: &mut Vec<Action>) {
        let some = fields.iter().any(|f| design.is_selected(&f.component));
        let size = vec2(ui.available_width(), (ui.available_height() - 24.0).max(80.0));
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let area = ui.interact(rect, list_id(), Sense::click());
        ui.painter().rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
        if std::mem::take(&mut self.focus) || area.clicked() || area.secondary_clicked() {
            area.request_focus();
        }
        // As setas andam na lista, e não entre os botões
        let filter = EventFilter { vertical_arrows: true, escape: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(list_id(), filter));
        area.context_menu(|ui| self.menu(ui, some, definitions));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(4.0)));
        ScrollArea::vertical().auto_shrink(false).show(&mut inside, |ui| {
            if fields.is_empty() {
                let text = if self.remote.is_some() {
                    "Nenhum campo criado: a consulta usa todos os que o banco devolver."
                } else {
                    "Nenhum campo. Clique em \"Novo campo\"."
                };
                ui.label(RichText::new(text).color(theme::weak_text()));
            }
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                for (at, field) in fields.iter().enumerate() {
                    let selected = design.is_selected(&field.component);
                    let row = ui.selectable_label(selected, &field.field).on_hover_text(&field.component);
                    if row.clicked() {
                        let modifiers = ui.input(|i| i.modifiers);
                        let first = fields.iter().position(|f| f.component == design.selected);
                        let names = match first {
                            Some(first) if modifiers.shift => {
                                let range = first.min(at)..=first.max(at);
                                fields[range].iter().map(|f| f.component.as_str()).collect::<Vec<_>>().join(",")
                            }
                            Some(_) if modifiers.command => design.toggled(&field.component),
                            _ => field.component.clone(),
                        };
                        actions.push(Action::Select(names));
                        self.focus = true;
                    }
                    if row.secondary_clicked() && !selected {
                        actions.push(Action::Select(field.component.clone()));
                    }
                    row.context_menu(|ui| self.menu(ui, true, definitions));
                }
            });
        });
    }

    fn choose(&mut self, ctx: &egui::Context, design: &Design, table: &str, actions: &mut Vec<Action>) {
        let Some(list) = &mut self.choosing else { return };
        let (mut done, mut add) = (false, false);
        let modal = egui::Modal::new(Id::unique("choose fields")).show(ctx, |ui| {
            ui.set_width(300.0);
            ui.strong(format!("Adicionar campos de {table}"));
            ui.add_space(6.0);
            ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for (field, on) in list.iter_mut() {
                    ui.checkbox(on, &field.field);
                }
            });
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                add = primary_button(ui, "OK", false).clicked() || ui.input(|i| i.key_pressed(Key::Enter));
                done = add || ui.button("Cancelar").clicked();
            });
        });
        if add {
            let chosen: Vec<&FieldInfo> = list.iter().filter(|(_, on)| *on).map(|(f, _)| f).collect();
            if !chosen.is_empty() {
                actions.push(from_definitions(design, table, &chosen));
            }
        }
        if done || cancelled(ctx, &modal) {
            self.choosing = None;
            self.focus = true;
        }
    }

    fn answer(&mut self, ctx: &egui::Context, controller: &PasCraftDesigner, table: &Component, actions: &mut Vec<Action>) {
        let design = &controller.design;
        let all = table.fields.as_deref().unwrap_or_default();
        let (fields, definitions): (Vec<_>, Vec<_>) = all.iter().partition(|f| !f.component.is_empty());
        let names = |only: bool| {
            let names = fields.iter().map(|f| f.component.as_str());
            names.filter(|n| !only || design.is_selected(n)).collect::<Vec<_>>().join(",")
        };
        for ask in std::mem::take(&mut self.asked) {
            match ask {
                Ask::New => self.draft = Some(Draft::new(&table.name)),
                Ask::Choose if !definitions.is_empty() => {
                    self.choosing = Some(definitions.iter().map(|f| ((*f).clone(), true)).collect());
                }
                Ask::All if !definitions.is_empty() => {
                    actions.push(from_definitions(design, &table.name, &definitions));
                }
                Ask::Choose | Ask::All => {}
                Ask::Copy | Ask::Cut | Ask::Delete => {
                    let selected = names(true);
                    if selected.is_empty() {
                        continue;
                    }
                    if ask != Ask::Delete {
                        let list: Vec<String> = selected.split(',').map(str::to_owned).collect();
                        ctx.copy_text(controller.fields_text(&list));
                    }
                    if ask != Ask::Copy {
                        // A tabela fica selecionada, para o Inspetor não ir para o formulário
                        actions.push(Action::Delete(selected));
                        actions.push(Action::Select(table.name.clone()));
                    }
                }
                Ask::Paste(text) => {
                    if let Some(text) = adapt(&text, &table.name, all, |n| taken(design, n)) {
                        actions.push(Action::PasteInto { parent: table.name.clone(), text });
                    }
                }
                Ask::SelectAll if !fields.is_empty() => actions.push(Action::Select(names(false))),
                Ask::SelectAll => {}
                Ask::Step(step) if !fields.is_empty() => {
                    let at = fields.iter().position(|f| f.component == design.selected);
                    let to = at.map_or(0, |at| (at as i32 + step).clamp(0, fields.len() as i32 - 1) as usize);
                    actions.push(Action::Select(fields[to].component.clone()));
                }
                Ask::Step(_) => {}
                Ask::Close => self.table = None,
            }
        }
    }

    pub(super) fn show(
        &mut self, ctx: &egui::Context, controller: &PasCraftDesigner, asker: &Asker, passwords: &mut HashMap<String, String>,
        actions: &mut Vec<Action>,
    ) {
        let design = &controller.design;
        // Em outro formulário, ou enquanto ele carrega, ela espera
        let Some((form, name)) = self.table.clone().filter(|(form, _)| *form == design.form) else { return };
        let is_table = |c: &&Component| c.fields.is_some();
        let Some(table) = design.find(&name).or_else(|| design.find(&design.selected)).filter(is_table) else {
            self.table = None; // a tabela foi apagada
            return;
        };
        if table.name != name {
            self.table = Some((form.clone(), table.name.clone())); // só mudou de nome
        }
        let mut known = table.clone();
        if has_fields_window(&table.class) {
            let remote = self.remote.get_or_insert_default();
            remote.update(controller, table, asker, passwords, std::mem::take(&mut self.again));
            let fields = known.fields.get_or_insert_default();
            fields.retain(|f| !f.component.is_empty());
            let new = |f: &&FieldInfo| !fields.iter().any(|own| own.field.to_lowercase() == f.field.to_lowercase());
            let new: Vec<_> = remote.found.iter().filter(new).cloned().collect();
            fields.extend(new);
        }
        let table = &known;
        if !controller.busy() {
            self.answer(ctx, controller, table, actions);
        }
        let all = table.fields.as_deref().unwrap_or_default();
        let (fields, definitions): (Vec<_>, Vec<_>) = all.iter().partition(|f| !f.component.is_empty());

        let mut open = self.table.is_some();
        let place = Align2::CENTER_CENTER.align_size_within_rect(vec2(300.0, 380.0), ctx.content_rect());
        egui::Window::new(format!("{form}.{}", table.name))
            .id(Id::unique("table fields window"))
            .open(&mut open)
            .collapsible(false)
            .default_pos(place.min)
            .default_size([300.0, 380.0])
            .min_size([260.0, 220.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if primary_button(ui, "Novo campo", false).clicked() {
                        self.asked.push(Ask::New);
                    }
                    let one = design.selection.len() == 1 && fields.iter().any(|f| f.component == design.selected);
                    for (text, step, hint) in [("↑", "up", "Antes"), ("↓", "down", "Depois")] {
                        if ui.add_enabled(one, egui::Button::new(text)).on_hover_text(hint).clicked() {
                            actions.push(Action::Reorder { name: design.selected.clone(), step });
                            self.focus = true;
                        }
                    }
                    let some = fields.iter().any(|f| design.is_selected(&f.component));
                    if ui.add_enabled(some, egui::Button::new("Apagar")).clicked() {
                        self.asked.push(Ask::Delete);
                        self.focus = true;
                    }
                });
                if let Some(remote) = &self.remote {
                    self.again |= remote.show(ui, &form, passwords);
                }
                if !definitions.is_empty() {
                    let count = definitions.len();
                    let place = if self.remote.is_some() { "no banco" } else { "em FieldDefs" };
                    let text = if count == 1 { format!("1 campo só {place}") } else { format!("{count} campos só {place}") };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(text).color(theme::weak_text()));
                        if ui.button("Adicionar todos").clicked() {
                            self.asked.push(Ask::All);
                        }
                    });
                }
                self.list(ui, design, &fields, !definitions.is_empty(), actions);
                if !controller.message.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&controller.message).color(theme::warning())).truncate())
                        .on_hover_text(&controller.message);
                }
            });
        if !open {
            self.table = None;
            return;
        }
        self.choose(ctx, design, &table.name, actions);
        if let Some(draft) = &mut self.draft
            && let Some(answer) = draft.show(ctx, design, table)
        {
            self.draft = None;
            self.focus = true;
            if let Some(new) = answer {
                actions.push(Action::AddFields { table: table.name.clone(), items: vec![new] });
            }
        }
    }
}
