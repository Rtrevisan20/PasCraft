//! View: as janelas da conexão e do SQL dos componentes de banco de dados.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use eframe::egui::{self, FontId, Key, Modifiers, RichText, ScrollArea, TextEdit, Ui, vec2};
use serde_json::{Map, Value, json};

use super::pascraft_fields_view::{PasCraftFieldsView, cancelled};
use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::controller::pascraft_database_tool::{Question, Reply, Table};
use crate::controller::pascraft_designer::{Action, PasCraftDesigner};
use crate::model::pascraft_design::Design;
use crate::model::pascraft_files::read_text;
use crate::model::pascraft_packages::DATABASE;
use crate::model::pascraft_sql::tokens;

const CONNECTION: &str = "TCDConnection";
pub(super) const QUERY: &str = "TCDQuery";
const MEMORY: &str = "TCDMemTable";
pub(super) const TABLE: &str = "TCDTable";
const SCRIPT: &str = "TCDScript";
const SQLITE: &str = "dkSQLite";
const FIREBIRD: &str = "dkFirebird";
/// O valor de Database, o nome e a porta usual.
const KINDS: &[(&str, &str, &str)] = &[
    (SQLITE, "SQLite", ""),
    ("dkPostgreSQL", "PostgreSQL", "5432"),
    (FIREBIRD, "Firebird", "3050"),
    ("dkMySQL", "MySQL / MariaDB", "3306"),
];
const SAVE_PASSWORD: &str = "SavePassword";
/// O que a janela da conexão edita. SavePassword vem antes: sem ela, a senha não fica no .lfm.
const FIELDS: &[&str] = &[
    "Database", "DatabaseName", "HostName", "Port", "UserName", SAVE_PASSWORD, "Password",
    "SQLite.CreateIfMissing", "SQLite.LibraryFile", "Server.LibraryFile",
];
const LIMIT: usize = 200;

/// Componente, propriedade e valor.
pub type Change = (String, String, String);

struct ConnectionEdit {
    component: String,
    /// O formulário e o componente, para lembrar a senha.
    key: String,
    text: String,
    values: HashMap<&'static str, String>,
    before: HashMap<&'static str, String>,
    question: Option<Question>,
    result: Option<Result<String, String>>,
}

struct SqlEdit {
    component: String,
    key: String,
    /// O TCDConnection no texto do .lfm, ou por que não há um.
    connection: Result<String, String>,
    needs_password: bool,
    /// Vários comandos: não há como testar aqui, porque nem todo banco desfaz um CREATE ou um DROP.
    script: bool,
    /// Só a escolha de uma tabela: `sql` é o nome dela.
    table: bool,
    sql: String,
    params: Vec<(String, String)>,
    tables: Vec<Table>,
    loading: Option<Question>,
    question: Option<Question>,
    result: Option<Result<Reply, String>>,
}

/// O que a pessoa decidiu em uma janela.
enum Answer {
    Waiting,
    Cancelled,
    Chosen(Vec<Change>),
}

#[derive(Default)]
pub struct PasCraftDatabaseView {
    /// De onde partem os caminhos relativos: a pasta do programa, como quando ele roda.
    pub folder: PathBuf,
    /// O componente a abrir assim que o designer o selecionar.
    pub wanted: Option<String>,
    /// Senhas digitadas nesta sessão. Só vão para o disco se a pessoa pedir.
    passwords: HashMap<String, String>,
    pub fields: PasCraftFieldsView,
    connection: Option<ConnectionEdit>,
    sql: Option<SqlEdit>,
    /// A janela do SQL acabou de abrir.
    load_tables: bool,
}

/// Uma pergunta ao banco, com a conexão que os dois tipos de janela usam.
pub(super) struct Asker<'a> {
    ctx: &'a egui::Context,
    package: &'a Path,
    folder: &'a Path,
}

impl Asker<'_> {
    pub(super) fn ask(&self, request: Value) -> Question {
        let ctx = self.ctx.clone();
        let wake = move || ctx.request_repaint();
        Question::ask(self.package.to_owned(), self.folder.to_owned(), request, wake)
    }
}

/// O texto do botão que abre a janela de um componente, se ele tiver uma.
pub fn editor_name(class: &str) -> Option<&'static str> {
    match class {
        CONNECTION => Some("Conexão..."),
        QUERY | SCRIPT => Some("Editar SQL..."),
        MEMORY => Some("Campos..."),
        TABLE => Some("Escolher tabela..."),
        _ => None,
    }
}

/// Se ele tem também a janela dos campos, além da janela dele.
pub fn has_fields_window(class: &str) -> bool {
    [QUERY, TABLE].contains(&class)
}

/// O TCDConnection no texto do .lfm, ou por que não há um.
pub(super) fn connection_text(controller: &PasCraftDesigner, used: &str) -> Result<String, String> {
    match controller.component_text(used) {
        Some(text) => Ok(text),
        None if used.is_empty() => Err("Escolha a conexão em Connection primeiro.".to_owned()),
        None => Err(format!("{used} não está neste formulário: daqui não dá para usá-la.")),
    }
}

pub(super) fn needs_password(connection: &str) -> bool {
    let has = |start: &str| connection.lines().any(|l| l.trim_start().starts_with(start));
    // Sem Database no texto, é o padrão: SQLite
    has("Database =") && !has("Password =")
}

/// O SQL da consulta ou o nome da tabela.
pub(super) fn source_text(design: &Design, class: &str) -> String {
    value(design, if class == TABLE { "TableName" } else { "SQL" }).replace('\r', "").trim_end_matches('\n').to_owned()
}

pub(super) fn value(design: &Design, name: &str) -> String {
    design.props.iter().find(|p| p.name == name).map(|p| p.value.clone()).unwrap_or_default()
}

pub(super) fn error_label(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).color(theme::error())).wrap().selectable(true));
}

fn weak(text: &str) -> RichText {
    RichText::new(text).color(theme::weak_text())
}

impl PasCraftDatabaseView {
    /// Abre a janela do componente selecionado.
    pub fn open(&mut self, controller: &PasCraftDesigner) {
        let design = &controller.design;
        let Some(component) = design.find(&design.selected) else { return };
        let key = |name: &str| format!("{}.{name}", design.form);
        if component.class == MEMORY {
            self.fields.open(&design.form, &component.name);
        } else if component.class == CONNECTION {
            let key = key(&component.name);
            let before: HashMap<_, _> = FIELDS.iter().map(|f| (*f, value(design, f))).collect();
            let mut values = before.clone();
            if let Some(password) = self.passwords.get(&key) {
                values.insert("Password", password.clone());
            }
            self.connection = Some(ConnectionEdit {
                component: component.name.clone(),
                key,
                text: controller.component_text(&component.name).unwrap_or_default(),
                values,
                before,
                question: None,
                result: None,
            });
        } else if [QUERY, SCRIPT, TABLE].contains(&component.class.as_str()) {
            let used = value(design, "Connection");
            let connection = connection_text(controller, &used);
            let needs_password = connection.as_ref().is_ok_and(|text| needs_password(text));
            self.sql = Some(SqlEdit {
                component: component.name.clone(),
                key: key(&used),
                connection,
                needs_password,
                script: component.class == SCRIPT,
                table: component.class == TABLE,
                sql: source_text(design, &component.class),
                params: Vec::new(),
                tables: Vec::new(),
                loading: None,
                question: None,
                result: None,
            });
            self.load_tables = true;
        }
    }

    /// Abre os campos do componente selecionado.
    pub fn open_fields(&mut self, controller: &PasCraftDesigner) {
        self.fields.open(&controller.design.form, &controller.design.selected);
    }

    pub fn show_fields(&mut self, ctx: &egui::Context, controller: &PasCraftDesigner, actions: &mut Vec<Action>) {
        let package = controller.package_file(DATABASE).unwrap_or(Path::new(""));
        let asker = Asker { ctx, package, folder: &self.folder };
        self.fields.show(ctx, controller, &asker, &mut self.passwords, actions);
    }

    /// Mostra a janela aberta. Devolve o que mudar, quando a pessoa confirma.
    pub fn show(&mut self, ctx: &egui::Context, controller: &PasCraftDesigner) -> Vec<Change> {
        // As propriedades só são as dele depois que o designer responde à seleção
        if self.wanted.is_some() && !controller.busy() {
            let design = &controller.design;
            if self.wanted.take().is_some_and(|w| w == design.selected) && design.selection.len() == 1 {
                self.open(controller);
            }
        }
        if self.connection.is_none() && self.sql.is_none() {
            return Vec::new();
        }
        let package = controller.package_file(DATABASE).unwrap_or(Path::new(""));
        let asker = Asker { ctx, package, folder: &self.folder };
        let answer = if let Some(edit) = &mut self.connection {
            let answer = edit.show(&asker);
            // Também ao cancelar: quem acabou de testar não precisa digitar de novo
            let password = edit.values["Password"].clone();
            self.passwords.insert(edit.key.clone(), password);
            answer
        } else if let Some(edit) = &mut self.sql {
            let password = self.passwords.entry(edit.key.clone()).or_default();
            if std::mem::take(&mut self.load_tables) {
                edit.load_tables(&asker, password);
            }
            edit.show(&asker, password)
        } else {
            Answer::Waiting
        };
        match answer {
            Answer::Waiting => Vec::new(),
            Answer::Cancelled => {
                (self.connection, self.sql) = (None, None);
                Vec::new()
            }
            Answer::Chosen(changes) => {
                (self.connection, self.sql) = (None, None);
                changes
            }
        }
    }
}

impl ConnectionEdit {
    fn is_on(&self, field: &str) -> bool {
        self.values[field] == "True"
    }

    fn line(&mut self, ui: &mut Ui, label: &str, field: &'static str, hint: &str) {
        ui.label(label);
        let value = self.values.entry(field).or_default();
        ui.add(TextEdit::singleline(value).hint_text(hint).desired_width(f32::INFINITY));
        ui.end_row();
    }

    /// Um caminho, com o botão que procura no disco.
    fn file(&mut self, ui: &mut Ui, label: &str, field: &'static str, hint: &str, ends: &[&str]) {
        ui.label(label);
        let right = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(right, |ui| {
            let search = ui.button("Procurar...").clicked();
            let value = self.values.entry(field).or_default();
            ui.add(TextEdit::singleline(value).hint_text(hint).desired_width(f32::INFINITY));
            if search {
                let dialog = rfd::FileDialog::new()
                    .add_filter(label, ends)
                    .add_filter("Todos os arquivos", &["*"]);
                if let Some(file) = dialog.pick_file() {
                    *value = file.to_string_lossy().into_owned();
                }
            }
        });
        ui.end_row();
    }

    fn check(&mut self, ui: &mut Ui, text: &str, field: &'static str) {
        let mut on = self.is_on(field);
        if ui.checkbox(&mut on, text).changed() {
            self.values.insert(field, if on { "True" } else { "False" }.into());
        }
    }

    fn fields(&mut self, ui: &mut Ui) {
        ui.label("Banco de dados");
        let current = self.values["Database"].clone();
        let kind = KINDS.iter().find(|(kind, ..)| *kind == current).unwrap_or(&KINDS[0]);
        egui::ComboBox::from_id_salt("database kind").selected_text(kind.1).show_ui(ui, |ui| {
            for (kind, name, _) in KINDS {
                if ui.selectable_label(*kind == current, *name).clicked() {
                    self.values.insert("Database", (*kind).into());
                    self.result = None;
                }
            }
        });
        ui.end_row();

        if kind.0 == SQLITE {
            let ends = ["db", "sqlite", "sqlite3", "db3"];
            self.file(ui, "Arquivo", "DatabaseName", "dados.db, ao lado do programa", &ends);
            ui.label("");
            self.check(ui, "O programa cria o arquivo se ele não existir", "SQLite.CreateIfMissing");
            ui.end_row();
            self.file(ui, "DLL", "SQLite.LibraryFile", "Vazio: a que vem no Windows", &["dll"]);
            return;
        }
        self.line(ui, "Servidor", "HostName", "localhost");
        ui.label("Porta");
        let mut port = self.values["Port"].clone();
        // 0 é a porta usual
        if port == "0" {
            port.clear();
        }
        ui.add(TextEdit::singleline(&mut port).hint_text(kind.2).desired_width(80.0));
        port.retain(|c| c.is_ascii_digit());
        self.values.insert("Port", if port.is_empty() { "0".into() } else { port });
        ui.end_row();
        if kind.0 == FIREBIRD {
            // No servidor, e não neste computador
            self.line(ui, "Banco", "DatabaseName", "Caminho no servidor, ou o apelido");
        } else {
            self.line(ui, "Banco", "DatabaseName", "O nome do banco");
        }
        self.line(ui, "Usuário", "UserName", "");
        ui.label("Senha");
        let password = self.values.entry("Password").or_default();
        ui.add(TextEdit::singleline(password).password(true).desired_width(f32::INFINITY));
        ui.end_row();
        ui.label("");
        ui.vertical(|ui| {
            self.check(ui, "Guardar a senha no formulário", SAVE_PASSWORD);
            if self.is_on(SAVE_PASSWORD) {
                let text = "Ela fica legível no .lfm e dentro do programa.";
                ui.label(RichText::new(text).color(theme::warning()));
            } else {
                ui.label(weak("O programa precisa informar Password antes de abrir."));
            }
        });
        ui.end_row();
        self.file(ui, "DLL", "Server.LibraryFile", "Vazio: a IDE e o programa procuram sozinhos", &["dll"]);
    }

    fn request(&self) -> Value {
        let set: Map<String, Value> =
            FIELDS.iter().map(|f| ((*f).to_owned(), self.values[f].clone().into())).collect();
        json!({"cmd": "test", "connection": self.text, "set": set})
    }

    fn changes(&self) -> Vec<Change> {
        let mut values = self.values.clone();
        if !self.is_on(SAVE_PASSWORD) {
            values.insert("Password", String::new());
        }
        FIELDS
            .iter()
            .filter(|f| values[*f] != self.before[*f])
            .map(|f| (self.component.clone(), (*f).to_owned(), values[f].clone()))
            .collect()
    }

    fn show(&mut self, asker: &Asker) -> Answer {
        if let Some(result) = self.question.as_ref().and_then(Question::poll) {
            self.question = None;
            self.result = Some(result.map(|r| format!("Conectou em {} ms.", r.ms)));
        }
        let mut answer = Answer::Waiting;
        let modal = egui::Modal::new(egui::Id::unique("database connection")).show(asker.ctx, |ui| {
            ui.set_width(500.0);
            ui.strong(format!("Conexão de {}", self.component));
            ui.add_space(8.0);
            let grid = egui::Grid::new("connection fields").num_columns(2).spacing(vec2(12.0, 8.0));
            grid.min_col_width(100.0).show(ui, |ui| {
                self.fields(ui);
            });
            ui.add_space(8.0);
            match &self.result {
                Some(Ok(text)) => {
                    ui.label(RichText::new(text).color(theme::added()));
                }
                Some(Err(text)) => error_label(ui, text),
                None => {}
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if self.question.is_some() {
                    ui.spinner();
                    if ui.button("Interromper").clicked() {
                        self.question = None;
                    }
                } else if ui.button("Testar").clicked() {
                    self.result = None;
                    self.question = Some(asker.ask(self.request()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, "OK", false).clicked() {
                        answer = Answer::Chosen(self.changes());
                    }
                    if ui.button("Cancelar").clicked() {
                        answer = Answer::Cancelled;
                    }
                });
            });
        });
        if cancelled(asker.ctx, &modal) && matches!(answer, Answer::Waiting) {
            answer = Answer::Cancelled;
        }
        answer
    }
}

fn colored(text: &str, font: FontId, width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for (range, kind) in tokens(text) {
        job.append(&text[range], 0.0, TextFormat::simple(font.clone(), theme::code_color(kind)));
    }
    job
}

impl SqlEdit {
    fn request(&self, cmd: &str, password: &str) -> Option<Value> {
        let connection = self.connection.as_ref().ok()?;
        let mut request = json!({"cmd": cmd, "connection": connection});
        if self.needs_password {
            request["set"] = json!({"Password": password});
        }
        Some(request)
    }

    /// Troca o texto pelo de um arquivo. O OK ou o Cancelar decide se ele fica.
    fn load_file(&mut self) {
        let dialog = rfd::FileDialog::new()
            .add_filter("Script SQL", &["sql"])
            .add_filter("Todos os arquivos", &["*"]);
        let Some(file) = dialog.pick_file() else { return };
        self.result = match read_text(&file) {
            Ok(text) => {
                self.sql = text.trim_start_matches('\u{feff}').replace('\r', "").trim_end().to_owned();
                None
            }
            Err(error) => Some(Err(format!("{}: {error}", file.display()))),
        };
    }

    fn load_tables(&mut self, asker: &Asker, password: &str) {
        // Tentar sem a senha só mostraria um erro
        if self.needs_password && password.is_empty() {
            return;
        }
        self.loading = self.request("tables", password).map(|r| asker.ask(r));
    }

    fn run(&mut self, asker: &Asker, password: &str) {
        let Some(mut request) = self.request("query", password) else { return };
        let params: Map<String, Value> =
            self.params.iter().map(|(name, value)| (name.clone(), value.clone().into())).collect();
        request["sql"] = self.sql.clone().into();
        request["params"] = params.into();
        request["limit"] = LIMIT.into();
        self.result = None;
        self.question = Some(asker.ask(request));
        if self.tables.is_empty() && self.loading.is_none() {
            self.load_tables(asker, password);
        }
    }

    fn poll(&mut self) {
        if let Some(result) = self.loading.as_ref().and_then(Question::poll) {
            self.loading = None;
            match result {
                Ok(reply) => self.tables = reply.tables,
                Err(error) => self.result = Some(Err(error)),
            }
        }
        let Some(result) = self.question.as_ref().and_then(Question::poll) else { return };
        self.question = None;
        if let Ok(reply) = &result {
            for name in &reply.missing {
                if !self.params.iter().any(|(n, _)| n == name) {
                    self.params.push((name.clone(), String::new()));
                }
            }
        }
        self.result = Some(result);
    }

    /// Põe um nome no lugar do cursor.
    fn insert(&mut self, ctx: &egui::Context, editor: egui::Id, name: &str) {
        let count = self.sql.chars().count();
        let mut state = egui::text_edit::TextEditState::load(ctx, editor).unwrap_or_default();
        let range = state.cursor.char_range().map(|r| r.as_sorted_char_range());
        let range = range.map_or(count..count, |r| r.start.0.min(count)..r.end.0.min(count));
        let before: String = self.sql.chars().take(range.start).collect();
        let after: String = self.sql.chars().skip(range.end).collect();
        self.sql = format!("{before}{name}{after}");
        let cursor = CCursor::new(range.start + name.chars().count());
        state.cursor.set_char_range(Some(CCursorRange::one(cursor)));
        state.store(ctx, editor);
        ctx.memory_mut(|m| m.request_focus(editor));
    }

    fn table_list(&self, ui: &mut Ui) -> Option<String> {
        let mut chosen = None;
        ui.label(weak("Clique em um nome para usá-lo"));
        ScrollArea::vertical().id_salt("tables").auto_shrink(false).show(ui, |ui| {
            if self.loading.is_some() {
                ui.spinner();
            }
            for table in &self.tables {
                let id = ui.make_persistent_id(&table.name);
                let state = egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(), id, false,
                );
                let header = state.show_header(ui, |ui| {
                    let label = egui::Label::new(&table.name).truncate().sense(egui::Sense::click());
                    if ui.add(label).clicked() {
                        chosen = Some(table.name.clone());
                    }
                });
                header.body(|ui| {
                    for column in &table.columns {
                        let label = egui::Label::new(weak(column)).truncate();
                        if ui.add(label.sense(egui::Sense::click())).clicked() {
                            chosen = Some(column.clone());
                        }
                    }
                });
            }
        });
        chosen
    }

    /// O nome da tabela, escrito ou escolhido na lista. Verdadeiro com dois cliques em uma.
    fn choose_table(&mut self, ui: &mut Ui, asker: &Asker, password: &mut String) -> bool {
        let mut done = false;
        ui.add(
            TextEdit::singleline(&mut self.sql)
                .hint_text("Nome da tabela")
                .desired_width(f32::INFINITY),
        );
        if self.needs_password {
            ui.horizontal(|ui| {
                ui.label("Senha do banco");
                ui.add(TextEdit::singleline(password).password(true).desired_width(120.0));
                if ui.button("Listar tabelas").clicked() {
                    self.result = None;
                    self.load_tables(asker, password);
                }
            });
        }
        if let Err(error) = &self.connection {
            ui.label(RichText::new(error).color(theme::warning()));
        } else if let Some(Err(error)) = &self.result {
            error_label(ui, error);
        }
        ScrollArea::vertical().id_salt("choose table").auto_shrink(false).show(ui, |ui| {
            if self.loading.is_some() {
                ui.spinner();
            }
            for table in &self.tables {
                let label = ui.selectable_label(self.sql == table.name, &table.name);
                if label.clicked() {
                    self.sql = table.name.clone();
                }
                done |= label.double_clicked();
            }
        });
        done
    }

    fn result(&self, ui: &mut Ui) {
        let reply = match &self.result {
            Some(Ok(reply)) => reply,
            Some(Err(error)) => return error_label(ui, error),
            None => return,
        };
        if !reply.missing.is_empty() {
            ui.label("Preencha os parâmetros e execute de novo.");
            return;
        }
        if let Some(count) = reply.affected {
            let text = if count == 1 { "1 registro mudaria".into() } else { format!("{count} registros mudariam") };
            ui.label(format!("{text}. O teste desfez a mudança."));
            return;
        }
        let count = reply.rows.len();
        let text = match count {
            1 => "1 registro".to_owned(),
            _ if reply.more => format!("Só os primeiros {count} registros"),
            _ => format!("{count} registros"),
        };
        ui.label(weak(&format!("{text}, {} ms", reply.ms)));
        ScrollArea::both().id_salt("rows").auto_shrink(false).show(ui, |ui| {
            egui::Grid::new("rows").striped(true).spacing(vec2(16.0, 4.0)).show(ui, |ui| {
                for column in &reply.columns {
                    ui.strong(column);
                }
                ui.end_row();
                for row in &reply.rows {
                    for cell in row {
                        match cell {
                            // Uma linha só: o texto pode ter várias
                            Some(text) => ui.label(text.replace(['\r', '\n'], " ")),
                            None => ui.label(weak("null")),
                        };
                    }
                    ui.end_row();
                }
            });
        });
    }

    fn work(&mut self, ui: &mut Ui, asker: &Asker, password: &mut String, editor: egui::Id) {
        let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, width: f32| {
            let font = egui::TextStyle::Monospace.resolve(ui.style());
            ui.fonts_mut(|f| f.layout_job(colored(text.as_str(), font, width)))
        };
        // Sem a grade do resultado, o script fica com a altura toda, menos a dos botões
        let height = if self.script { ui.available_height() - 64.0 } else { 200.0 };
        let rows = if self.script { ((height - 12.0) / 18.0) as usize } else { 11 };
        ScrollArea::vertical().id_salt("sql").max_height(height).show(ui, |ui| {
            ui.add(
                TextEdit::multiline(&mut self.sql)
                    .id(editor)
                    .code_editor()
                    .desired_rows(rows)
                    .desired_width(f32::INFINITY)
                    .layouter(&mut layouter),
            );
        });
        if self.script {
            ui.horizontal(|ui| {
                if ui.button("Abrir arquivo...").clicked() {
                    self.load_file();
                }
                ui.label(weak("Todos os comandos rodam quando o programa chama Execute."));
            });
            if let Some(Err(error)) = &self.result {
                ui.label(RichText::new(error).color(theme::warning()));
            }
            return;
        }
        if let Err(error) = &self.connection {
            ui.label(RichText::new(error).color(theme::warning()));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if self.needs_password {
                ui.label("Senha do banco");
                ui.add(TextEdit::singleline(password).password(true).desired_width(120.0));
            }
            for (name, value) in &mut self.params {
                ui.label(format!(":{name}"));
                ui.add(TextEdit::singleline(value).hint_text("null").desired_width(110.0))
                    .on_hover_text("Datas como 2026-12-31. Entre aspas simples, é sempre texto.");
            }
        });
        ui.horizontal(|ui| {
            if self.question.is_some() {
                ui.spinner();
                if ui.button("Interromper").clicked() {
                    self.question = None;
                }
            } else if ui.button("Executar SQL").on_hover_text("F9").clicked()
                || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F9))
            {
                self.run(asker, password);
            }
            ui.label(weak("É um teste: INSERT, UPDATE e DELETE são desfeitos."))
                .on_hover_text("Tabelas MyISAM, do MySQL, não desfazem mudanças.");
        });
        self.result(ui);
    }

    fn show(&mut self, asker: &Asker, password: &mut String) -> Answer {
        self.poll();
        let mut answer = Answer::Waiting;
        let screen = asker.ctx.content_rect().size();
        let mut size = vec2((screen.x - 80.0).clamp(480.0, 920.0), (screen.y - 160.0).clamp(320.0, 560.0));
        if self.table {
            size = vec2(380.0, 340.0);
        }
        let editor = egui::Id::unique("sql editor");
        let mut done = false;
        let modal = egui::Modal::new(egui::Id::unique("sql window")).show(asker.ctx, |ui| {
            ui.set_width(size.x);
            ui.strong(format!("{} de {}", if self.table { "Tabela" } else { "SQL" }, self.component));
            ui.add_space(6.0);
            ui.horizontal_top(|ui| {
                ui.set_height(size.y);
                if self.table {
                    ui.vertical(|ui| done = self.choose_table(ui, asker, password));
                    return;
                }
                let list = (size.x * 0.24).floor();
                let mut chosen = None;
                ui.vertical(|ui| {
                    ui.set_width(list);
                    chosen = self.table_list(ui);
                });
                ui.vertical(|ui| {
                    ui.set_width(size.x - list - ui.spacing().item_spacing.x);
                    self.work(ui, asker, password, editor);
                });
                // Depois do editor, que larga o foco ao ver um clique fora dele
                if let Some(name) = chosen {
                    self.insert(asker.ctx, editor, &name);
                }
            });
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "OK", false).clicked() || done {
                    answer = Answer::Chosen(vec![(
                        self.component.clone(),
                        if self.table { "TableName" } else { "SQL" }.into(),
                        self.sql.trim_end().to_owned(),
                    )]);
                }
                if ui.button("Cancelar").clicked() {
                    answer = Answer::Cancelled;
                }
            });
        });
        if cancelled(asker.ctx, &modal) && matches!(answer, Answer::Waiting) {
            answer = Answer::Cancelled;
        }
        answer
    }
}
