//! Controller: o projeto, os arquivos abertos, a compilação e a execução.

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::pascraft_assistant::{Answer, PasCraftAssistant, Question, Request};
use super::pascraft_build::{Build, BuildEvent, Program};
use super::pascraft_check::{OpenFile, PasCraftCheck};
use super::pascraft_designer::{Action, HostStatus, PasCraftDesigner, Wake};
use super::pascraft_host_build::lazarus_dir;
use crate::model::pascraft_analysis::Completion;
use crate::model::pascraft_files;
use crate::model::pascraft_highlight::{Language, LineStates};
use crate::model::pascraft_library::Overlay;
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_project::{Project, create_project};
use crate::model::pascraft_text::{Pos, TextBuffer};
use crate::model::pascraft_unit_sync::{add_method, empty_methods, missing_methods, sync_fields};

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    NewProject(PathBuf),
    Open(PathBuf),
    Activate(usize),
    Close(usize),
    Save { overwrite: bool },
    SaveAll { overwrite: bool },
    Compile,
    Run,
    Stop,
    ShowForm(bool),
    GoTo { file: PathBuf, line: usize, column: usize },
    /// Pergunta sobre o código no cursor.
    Ask(Question),
    /// Volta para onde o cursor estava antes de ir a uma declaração.
    Back,
    Design(Action),
}

/// Pausa na digitação antes de verificar o código.
const CHECK_DELAY: Duration = Duration::from_millis(700);

pub struct Document {
    pub id: u64,
    pub path: PathBuf,
    pub buffer: TextBuffer,
    pub language: Language,
    pub states: LineStates,
    /// O .lfm desta unit, se ela tiver um.
    pub form: Option<PathBuf>,
    pub show_form: bool,
    /// O que havia no disco na última leitura ou gravação.
    disk: u64,
    form_disk: u64,
    /// Erros e avisos do código como está na tela.
    pub problems: Vec<Message>,
    /// Linhas que havia quando `problems` foi atualizado.
    problem_lines: usize,
    /// Última versão verificada, ou em verificação.
    checked: u64,
    /// Última versão vista, e quando apareceu.
    seen: (u64, Instant),
}

impl Document {
    pub fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// Linhas criadas ou apagadas movem os erros de baixo, até a próxima verificação.
    fn shift_problems(&mut self) {
        let lines = self.buffer.lines().len();
        let added = lines as isize - self.problem_lines as isize;
        self.problem_lines = lines;
        let first = self.buffer.cursor().line + 1 - added.max(0).unsigned_abs().min(self.buffer.cursor().line);
        for problem in self.problems.iter_mut().filter(|p| p.line > first) {
            problem.line = problem.line.saturating_add_signed(added);
        }
    }
}

enum SaveError {
    /// Outro programa mudou o arquivo depois que ele foi aberto aqui.
    Conflict(PathBuf),
    Failed(String),
}

pub struct PasCraftWorkspace {
    pub designer: PasCraftDesigner,
    assistant: PasCraftAssistant,
    check: PasCraftCheck,
    /// Resposta para o editor mostrar, com o documento.
    pub completion: Option<(u64, Completion)>,
    history: Vec<(PathBuf, Pos)>,
    pub documents: Vec<Document>,
    pub active: Option<usize>,
    pub project: Option<Project>,
    pub messages: Vec<Message>,
    pub status: String,
    /// Arquivo mudado por fora: a janela pergunta e repete o comando.
    pub conflict: Option<(PathBuf, Command)>,
    /// O cursor mudou por comando da IDE, e a tela precisa ir até ele.
    pub reveal_cursor: bool,
    build: Option<(Build, Instant)>,
    run_after_build: bool,
    building: Option<Project>,
    program: Option<Program>,
    /// Comandos que esperam o designer terminar.
    queue: VecDeque<Command>,
    next_id: u64,
    wake: Wake,
}

fn hash_file(path: &Path) -> u64 {
    let mut hasher = DefaultHasher::new();
    std::fs::read(path).ok().hash(&mut hasher);
    hasher.finish()
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn has_extension(path: &Path, list: &[&str]) -> bool {
    path.extension().is_some_and(|e| list.iter().any(|item| e.eq_ignore_ascii_case(item)))
}

impl PasCraftWorkspace {
    pub fn new(wake: Wake) -> Self {
        Self {
            designer: PasCraftDesigner::new(wake.clone()),
            assistant: PasCraftAssistant::new(lazarus_dir(), wake.clone()),
            check: PasCraftCheck::new(lazarus_dir(), wake.clone()),
            completion: None,
            history: Vec::new(),
            documents: Vec::new(),
            active: None,
            project: None,
            messages: Vec::new(),
            status: String::new(),
            conflict: None,
            reveal_cursor: false,
            build: None,
            run_after_build: false,
            building: None,
            program: None,
            queue: VecDeque::new(),
            next_id: 0,
            wake,
        }
    }

    pub fn document(&self) -> Option<&Document> {
        self.documents.get(self.active?)
    }

    pub fn is_modified(&self, document: &Document) -> bool {
        document.buffer.modified() || self.designer.form(document.id).is_some_and(|f| f.modified)
    }

    pub fn any_modified(&self) -> bool {
        self.documents.iter().any(|d| self.is_modified(d))
    }

    pub fn is_building(&self) -> bool {
        self.build.is_some()
    }

    pub fn is_running(&self) -> bool {
        self.program.is_some()
    }

    /// Ainda há algo que esta estrutura espera para terminar.
    pub fn is_waiting(&self) -> bool {
        self.designer.busy()
            || !self.queue.is_empty()
            || self.is_building()
            || self.assistant.busy()
    }

    /// O código mudou e ainda não foi verificado.
    pub fn is_checking(&self) -> bool {
        self.check.busy() || self.document().is_some_and(|d| d.checked != d.buffer.revision)
    }

    pub fn run(&mut self, command: Command) {
        self.status.clear();
        // Salvar no meio de uma mudança do designer perderia essa mudança
        let needs_form = matches!(
            command,
            Command::Save { .. }
                | Command::SaveAll { .. }
                | Command::Compile
                | Command::Run
                | Command::Close(_)
        );
        let waits = self.designer.busy() && !self.designer.stuck();
        if needs_form && (waits || !self.queue.is_empty()) {
            self.queue.push_back(command);
            return;
        }
        self.execute(command);
    }

    fn execute(&mut self, command: Command) {
        match command {
            Command::NewProject(file) => {
                let file = file.with_extension("lpi");
                match create_project(&file) {
                    Ok(()) => self.open(&file),
                    Err(error) => self.status = error,
                }
            }
            Command::Open(path) => self.open(&path),
            Command::Activate(index) => self.activate(index),
            Command::Close(index) => self.close(index),
            Command::Save { overwrite } => {
                if let Some(index) = self.active {
                    self.save(index..index + 1, overwrite, Command::Save { overwrite: true });
                }
            }
            Command::SaveAll { overwrite } => {
                let all = 0..self.documents.len();
                self.save(all, overwrite, Command::SaveAll { overwrite: true });
            }
            Command::Compile => self.compile(false),
            Command::Run => self.compile(true),
            Command::Stop => {
                if let Some(mut program) = self.program.take() {
                    program.stop();
                    self.status = "Programa encerrado.".into();
                }
                if self.build.take().is_some() {
                    self.status = "Compilação cancelada.".into();
                }
            }
            Command::ShowForm(show) => {
                if let Some(document) = self.active.and_then(|i| self.documents.get_mut(i)) {
                    document.show_form = show && document.form.is_some();
                    if document.show_form {
                        self.designer.show(document.id);
                    }
                }
            }
            Command::GoTo { file, line, column } => {
                self.go_to(&file, Pos::new(line.saturating_sub(1), column.saturating_sub(1)));
            }
            Command::Ask(question) => self.ask(question),
            Command::Back => {
                if let Some((file, pos)) = self.history.pop() {
                    self.go_to(&file, pos);
                }
            }
            Command::Design(action) => self.designer.run(action),
        }
    }

    fn go_to(&mut self, file: &Path, pos: Pos) {
        self.open_file(file);
        let Some(document) = self.active.and_then(|i| self.documents.get_mut(i)) else { return };
        if same_file(&document.path, file) {
            document.show_form = false;
            document.buffer.move_to(pos, false);
            self.reveal_cursor = true;
        }
    }

    // ---- ajuda ao escrever ----

    fn ask(&mut self, question: Question) {
        let Some(document) = self.document().filter(|d| d.language == Language::Pascal) else {
            return;
        };
        let overlays = self.documents.iter().filter(|d| d.buffer.modified()).map(|d| Overlay {
            path: d.path.clone(),
            revision: d.buffer.revision,
            text: Arc::from(d.buffer.text()),
        });
        let request = Request {
            document: document.id,
            path: document.path.clone(),
            text: document.buffer.text(),
            cursor: document.buffer.cursor(),
            question,
            project: self.project.clone(),
            overlays: overlays.collect(),
        };
        self.assistant.ask(request);
    }

    fn poll_assistant(&mut self) {
        while let Some(answer) = self.assistant.poll() {
            match answer {
                Answer::Nothing => {}
                Answer::Completion { document, completion } => {
                    if completion.items.is_empty() {
                        self.status = "Nada para completar aqui.".into();
                    }
                    self.completion = Some((document, completion));
                }
                Answer::Target(Ok(target)) => {
                    if let Some(document) = self.document() {
                        self.history.push((document.path.clone(), document.buffer.cursor()));
                    }
                    self.go_to(&target.file, target.pos);
                }
                Answer::Target(Err(reason)) => self.status = reason,
            }
        }
    }

    /// O projeto com que um arquivo é compilado. None: não dá para saber.
    fn project_of(&self, path: &Path) -> Option<Project> {
        let Some(project) = &self.project else { return Some(Project::for_program(path)) };
        let folder = path.parent()?;
        let known = project.units.iter().any(|unit| same_file(unit, path))
            || same_file(folder, project.folder())
            || project.unit_paths.iter().any(|p| same_file(p, folder));
        known.then(|| project.clone())
    }

    fn poll_check(&mut self) {
        if let Some(result) = self.check.poll()
            && let Some(document) = self.documents.iter_mut().find(|d| d.id == result.document)
            && document.buffer.revision == result.revision
        {
            document.problems = result.messages;
            document.problem_lines = document.buffer.lines().len();
        }
        let Some(index) = self.active else { return };
        let document = &mut self.documents[index];
        let revision = document.buffer.revision;
        if document.seen.0 != revision {
            document.seen = (revision, Instant::now());
            document.shift_problems();
        }
        let pascal = document.language == Language::Pascal
            && !has_extension(&document.path, &["inc"])
            && !document.buffer.read_only;
        if !pascal {
            document.checked = revision;
        }
        let idle = document.seen.1.elapsed() >= CHECK_DELAY;
        if document.checked == revision || !idle || self.build.is_some() || self.designer.busy() {
            return;
        }
        document.checked = revision;
        let document = &self.documents[index];
        let Some(project) = self.project_of(&document.path) else { return };
        let open = |d: &Document| OpenFile {
            path: d.path.clone(),
            text: d.buffer.file_text(),
            lfm: self.designer.form(d.id).map(|f| f.lfm.clone()),
        };
        let others = self.documents.iter().filter(|d| {
            d.id != document.id && d.buffer.modified() && d.language == Language::Pascal
        });
        let (id, main, others) = (document.id, open(document), others.map(open).collect());
        if let Err(error) = self.check.start(id, revision, &project, main, others) {
            self.status = format!("Não foi possível verificar o código: {error}");
        }
    }

    // ---- arquivos ----

    fn open(&mut self, path: &Path) {
        let project = path.with_extension("lpi");
        if has_extension(path, &["lpi", "lpr"]) && project.is_file() {
            self.open_project(&project);
        } else if has_extension(path, &["lfm"]) && path.with_extension("pas").is_file() {
            self.open_file(&path.with_extension("pas"));
            self.execute(Command::ShowForm(true));
        } else {
            self.open_file(path);
        }
    }

    fn open_project(&mut self, file: &Path) {
        let project = match Project::load(file, &lazarus_dir()) {
            Ok(project) => project,
            Err(error) => {
                self.status = format!("Não foi possível abrir {}: {error}", file.display());
                return;
            }
        };
        for document in std::mem::take(&mut self.documents) {
            self.designer.close(document.id);
        }
        self.active = None;
        self.history.clear();
        self.check.cancel();
        self.messages.clear();
        let form = project.units.iter().find(|u| u.with_extension("lfm").is_file());
        let first = form.unwrap_or(&project.main).clone();
        let has_form = form.is_some();
        self.project = Some(project);
        self.open_file(&first);
        self.execute(Command::ShowForm(has_form));
    }

    fn open_file(&mut self, path: &Path) {
        if let Some(index) = self.documents.iter().position(|d| same_file(&d.path, path)) {
            self.activate(index);
            return;
        }
        let form_path = path.with_extension("lfm");
        // C:\lazarus é só para consultar
        let read_only = path.canonicalize().ok().is_some_and(|path| {
            lazarus_dir().canonicalize().is_ok_and(|lazarus| path.starts_with(lazarus))
        });
        let has_form = !read_only && has_extension(path, &["pas", "pp"]) && form_path.is_file();
        let form = has_form.then_some(form_path);
        let read = |path: &Path| {
            pascraft_files::read_text(path).map_err(|e| format!("{}: {e}", path.display()))
        };
        let texts = read(path).and_then(|text| Ok((text, form.as_deref().map(read).transpose()?)));
        let (text, lfm) = match texts {
            Ok(texts) => texts,
            Err(error) => {
                self.status = format!("Não foi possível abrir {error}");
                return;
            }
        };
        self.next_id += 1;
        let id = self.next_id;
        if let Some(lfm) = lfm {
            self.designer.open(id, lfm);
        }
        let mut buffer = TextBuffer::new(&text);
        buffer.read_only = read_only;
        self.documents.push(Document {
            id,
            path: path.to_owned(),
            problems: Vec::new(),
            problem_lines: buffer.lines().len(),
            checked: buffer.revision,
            seen: (buffer.revision, Instant::now()),
            buffer,
            language: Language::of(path),
            states: LineStates::default(),
            disk: hash_file(path),
            form_disk: form.as_deref().map_or(0, hash_file),
            form,
            show_form: false,
        });
        self.activate(self.documents.len() - 1);
        self.ask(Question::WarmUp);
    }

    fn activate(&mut self, index: usize) {
        if let Some(document) = self.documents.get(index) {
            self.active = Some(index);
            if document.show_form {
                self.designer.show(document.id);
            }
        }
    }

    fn close(&mut self, index: usize) {
        if index >= self.documents.len() {
            return;
        }
        let document = self.documents.remove(index);
        self.designer.close(document.id);
        let last = self.documents.len().checked_sub(1);
        self.active = match (self.active, last) {
            (Some(active), Some(last)) => {
                Some(if active > index { active - 1 } else { active.min(last) })
            }
            _ => None,
        };
        if let Some(active) = self.active {
            self.activate(active);
        }
    }

    fn save_document(&mut self, index: usize, overwrite: bool) -> Result<(), SaveError> {
        let document = &mut self.documents[index];
        let form = self.designer.form(document.id).filter(|f| f.modified);
        let form = document.form.clone().zip(form);
        let code = document.buffer.modified();
        // Confere tudo antes de gravar, para não salvar só metade
        if !overwrite {
            if code && hash_file(&document.path) != document.disk {
                return Err(SaveError::Conflict(document.path.clone()));
            }
            if let Some((path, _)) = &form
                && hash_file(path) != document.form_disk
            {
                return Err(SaveError::Conflict(path.clone()));
            }
        }
        let failed = |path: &Path, e: std::io::Error| {
            SaveError::Failed(format!("Não foi possível salvar {}: {e}", path.display()))
        };
        if code {
            pascraft_files::write_text(&document.path, &document.buffer.file_text())
                .map_err(|e| failed(&document.path, e))?;
            document.disk = hash_file(&document.path);
            document.buffer.mark_saved();
        }
        if let Some((path, form)) = form {
            pascraft_files::write_lfm(&path, &form.lfm).map_err(|e| failed(&path, e))?;
            document.form_disk = hash_file(&path);
            let id = document.id;
            self.designer.mark_saved(id);
        }
        Ok(())
    }

    /// Apaga os eventos criados e nunca escritos. Só em arquivos mudados aqui: compilar um
    /// projeto não pode alterar o que ninguém editou.
    fn remove_empty_events(&mut self, index: usize) {
        let document = &self.documents[index];
        if !self.is_modified(document) {
            return;
        }
        let Some(class) = self.designer.form(document.id).and_then(|f| form_class(&f.lfm)) else {
            return;
        };
        let id = document.id;
        let mut text = document.buffer.text();
        let methods = empty_methods(&text, &class);
        // De trás para a frente, para as posições continuarem valendo
        let mut ranges: Vec<_> =
            methods.iter().flat_map(|m| [m.declaration.clone(), m.body.clone()]).collect();
        ranges.sort_by_key(|r| std::cmp::Reverse(r.start));
        for range in ranges {
            let mut next = text.clone();
            next.replace_range(range, "");
            replace_changed_part(&mut self.documents[index].buffer, &text, &next);
            text = next;
        }
        let names: Vec<String> = methods.into_iter().map(|m| m.name).collect();
        self.designer.unlink(id, &names);
    }

    /// Desliga eventos de métodos que não existem mais: o programa nem abriria. Só depois de
    /// compilar, quando se sabe que o código está inteiro. Devolve os métodos desligados.
    fn remove_broken_links(&mut self, project: &Project) -> Vec<String> {
        let mut removed = Vec::new();
        for document in &self.documents {
            if !project.units.iter().any(|unit| same_file(unit, &document.path)) {
                continue;
            }
            let Some(form) = self.designer.form(document.id) else { continue };
            let Some(class) = form_class(&form.lfm) else { continue };
            let missing = missing_methods(&document.buffer.text(), &class, &form.events);
            if self.designer.unlink(document.id, &missing) {
                removed.extend(missing);
            }
        }
        removed
    }

    /// Devolve falso se algo não foi salvo.
    fn save(&mut self, range: std::ops::Range<usize>, overwrite: bool, retry: Command) -> bool {
        for index in range.clone() {
            self.remove_empty_events(index);
        }
        for index in range {
            match self.save_document(index, overwrite) {
                Ok(()) => {}
                Err(SaveError::Conflict(path)) => {
                    self.conflict = Some((path, retry));
                    return false;
                }
                Err(SaveError::Failed(error)) => {
                    self.status = error;
                    return false;
                }
            }
        }
        self.status = "Salvo.".into();
        true
    }

    // ---- compilar e executar ----

    fn compile(&mut self, run: bool) {
        if self.is_building() {
            return;
        }
        if self.is_running() {
            self.status = "O programa ainda está aberto. Pare-o antes de compilar.".into();
            return;
        }
        let project = match (&self.project, self.document()) {
            (Some(project), _) => match Project::load(&project.file, &lazarus_dir()) {
                Ok(project) => project, // o .lpi pode ter mudado no Lazarus
                Err(error) => {
                    self.status = error;
                    return;
                }
            },
            (None, Some(document)) if document.language == Language::Pascal => {
                Project::for_program(&document.path)
            }
            _ => {
                self.status = "Abra um projeto ou um programa para compilar.".into();
                return;
            }
        };
        let retry = if run { Command::Run } else { Command::Compile };
        if !self.save(0..self.documents.len(), false, retry) {
            return;
        }
        self.check.cancel();
        self.messages = vec![Message::new(
            Severity::Info,
            format!("Compilando {}...", project.name()),
        )];
        self.status.clear();
        self.run_after_build = run;
        self.building = Some(project.clone());
        let wake = self.wake.clone();
        let build = Build::start(project, lazarus_dir(), move || wake());
        self.build = Some((build, Instant::now()));
    }

    fn finish_build(&mut self, success: bool) {
        let Some((_, started)) = self.build.take() else { return };
        let seconds = started.elapsed().as_secs_f32();
        let project = self.building.take();
        for document in &mut self.documents {
            let own = self.messages.iter().filter(|m| {
                matches!(m.severity, Severity::Error | Severity::Warning)
                    && m.file.as_ref() == Some(&document.path)
            });
            document.problems = own.cloned().collect();
            document.problem_lines = document.buffer.lines().len();
            if !document.buffer.modified() {
                document.checked = document.buffer.revision;
            }
        }
        if success && let Some(project) = &project {
            let removed = self.remove_broken_links(project);
            if !removed.is_empty() {
                // O formulário vai dentro do executável: compila outra vez
                let run = std::mem::take(&mut self.run_after_build);
                self.compile(run);
                for name in removed {
                    let text = format!(
                        "O método {name} não existe mais no código. O evento que o chamava foi desligado."
                    );
                    self.messages.push(Message::new(Severity::Warning, text));
                }
                return;
            }
        }
        let text = if success {
            format!("Compilado em {seconds:.1} s.")
        } else {
            "A compilação falhou.".to_owned()
        };
        let severity = if success { Severity::Info } else { Severity::Error };
        self.messages.push(Message::new(severity, text));
        if success && self.run_after_build {
            match project.as_ref().map(Program::start) {
                Some(Ok(program)) => self.program = Some(program),
                Some(Err(error)) => self.messages.push(Message::new(Severity::Error, error)),
                None => {}
            }
        } else if !success {
            let first = self
                .messages
                .iter()
                .find(|m| m.severity == Severity::Error && m.file.is_some())
                .cloned();
            if let Some(Message { file: Some(file), line, column, .. }) = first {
                self.execute(Command::GoTo { file, line, column });
            }
        }
    }

    // ---- a cada quadro ----

    pub fn poll(&mut self) {
        self.designer.poll();
        for change in std::mem::take(&mut self.designer.changes) {
            let Some(document) = self.documents.iter_mut().find(|d| d.id == change.form) else {
                continue;
            };
            let source = document.buffer.text();
            match sync_fields(&source, &change.class, &change.old, &change.new) {
                Some(text) => replace_changed_part(&mut document.buffer, &source, &text),
                None => {
                    self.status =
                        format!("A classe {} não está em {}.", change.class, document.name());
                }
            }
        }

        for request in std::mem::take(&mut self.designer.methods) {
            let Some(index) = self.documents.iter().position(|d| d.id == request.form) else {
                continue;
            };
            let document = &mut self.documents[index];
            let source = document.buffer.text();
            let method = &request.method;
            let code =
                add_method(&source, &request.class, &method.name, &method.params, &method.result);
            let Some((text, line)) = code else {
                self.status = format!("A classe {} não está em {}.", request.class, document.name());
                continue;
            };
            replace_changed_part(&mut document.buffer, &source, &text);
            let end = document.buffer.lines()[line].len();
            document.buffer.move_to(Pos::new(line, end), false);
            if self.active == Some(index) {
                document.show_form = false;
                self.reveal_cursor = true;
            }
        }

        self.poll_assistant();
        self.poll_check();

        let ready = !self.designer.busy()
            || self.designer.stuck()
            || matches!(self.designer.status, HostStatus::Stopped(_));
        while ready
            && self.conflict.is_none()
            && let Some(command) = self.queue.pop_front()
        {
            self.execute(command);
        }

        while let Some(event) = self.build.as_ref().and_then(|(b, _)| b.events.try_recv().ok()) {
            match event {
                BuildEvent::Message(message) => self.messages.push(message),
                BuildEvent::Finished { success } => self.finish_build(success),
            }
        }

        if let Some(code) = self.program.as_mut().and_then(Program::finished) {
            self.program = None;
            let text = format!("O programa terminou com o código {code}.");
            self.messages.push(Message::new(Severity::Info, text));
        }
    }
}

/// `object Form1: TForm1`
fn form_class(lfm: &str) -> Option<String> {
    let line = lfm.lines().next()?;
    Some(line.split_once(':')?.1.trim().to_owned())
}

/// Troca só o trecho diferente, para o cursor e o desfazer continuarem úteis.
fn replace_changed_part(buffer: &mut TextBuffer, old: &str, new: &str) {
    let same = |a: (char, char)| a.0 == a.1;
    let prefix: usize =
        old.chars().zip(new.chars()).take_while(|p| same(*p)).map(|(c, _)| c.len_utf8()).sum();
    let (old_rest, new_rest) = (&old[prefix..], &new[prefix..]);
    let suffix: usize = old_rest
        .chars()
        .rev()
        .zip(new_rest.chars().rev())
        .take_while(|p| same(*p))
        .map(|(c, _)| c.len_utf8())
        .sum();
    let pos_at = |text: &str, offset: usize| {
        let before = &text[..offset];
        let line_start = before.rfind('\n').map_or(0, |at| at + 1);
        Pos::new(before.matches('\n').count(), offset - line_start)
    };
    let cursor = buffer.cursor();
    let offset: usize =
        old.split('\n').take(cursor.line).map(|l| l.len() + 1).sum::<usize>() + cursor.byte;
    let end = old.len() - suffix;
    buffer.replace(pos_at(old, prefix), pos_at(old, end), &new_rest[..new_rest.len() - suffix]);
    let offset = if offset >= end { offset + new.len() - old.len() } else { offset.min(prefix) };
    buffer.move_to(pos_at(new, offset), false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_only_what_changed() {
        for (old, new) in [
            ("a\nb\nc", "a\nx\ny\nb\nc"),
            ("a\nb\nc", "a\nc"),
            ("a\nb", "a\nb\nc"),
            ("a\nb\nc", "a"),
            ("a\na\na", "a\na"),
            ("", "x"),
        ] {
            let mut buffer = TextBuffer::new(old);
            replace_changed_part(&mut buffer, old, new);
            assert_eq!(buffer.text(), new, "{old:?}");
            buffer.undo();
            assert_eq!(buffer.text(), old);
        }
        let mut buffer = TextBuffer::new("a\nb\nc");
        buffer.move_to(Pos::new(2, 1), false);
        replace_changed_part(&mut buffer, "a\nb\nc", "a\nx\nb\nc");
        assert_eq!(buffer.cursor(), Pos::new(3, 1), "o cursor acompanha a linha");
    }
}
