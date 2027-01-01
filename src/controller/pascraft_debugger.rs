//! Controller: a depuração de um programa.
//!
//! Quem controla o programa é outro processo, em Pascal, sobre o FpDebug do Lazarus. Fechá-lo
//! encerra também o programa. A janela só manda comandos e recolhe eventos.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

use serde::Deserialize;
use serde_json::{Value, json};

use super::pascraft_build::CREATE_NEW_CONSOLE;
use super::pascraft_designer::Wake;
use super::pascraft_host_build::{CREATE_NO_WINDOW, data_dir, find_fpc, run_compiler, run_fpc};
use super::pascraft_lazarus::{can_build, compiler_name, lazarus_dir};
use super::pascraft_linux::{Linux, Running, explain_ssh};
use crate::model::pascraft_build_modes::Platform;
use crate::model::pascraft_linux_targets::quote;
use crate::model::pascraft_missing_password::explain_exception;
use crate::model::pascraft_packages::PackageFinder;
use crate::model::pascraft_project::Project;

const EXE: &str = "PasCraftDebugger.exe";
const LINUX_EXE: &str = "PasCraftDebugger";
/// No lugar da unit da LCL, que o FpDebug pede e que não existe para o Linux daqui.
const LINUX_SOURCES: &[(&str, &str)] =
    &[("LCLType.pas", include_str!("../../debugger/linux/LCLType.pas"))];
const SOURCES: &[(&str, &str)] = &[
    ("PasCraftDebugger.lpr", include_str!("../../debugger/PasCraftDebugger.lpr")),
    ("PasCraftDebuggerMain.pas", include_str!("../../debugger/PasCraftDebuggerMain.pas")),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Breakpoint {
    pub file: PathBuf,
    /// A partir de 1.
    pub line: usize,
    /// Falso se não há código nessa linha. Só se sabe durante a depuração.
    pub valid: bool,
}

/// Uma rotina na pilha de chamadas.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub name: String,
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Variable {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub value: String,
    /// A expressão que chega nele. A de um objeto pode ter o endereço, com a classe de verdade.
    pub path: String,
    /// A do código, quando `path` é outra.
    pub declared: String,
    /// Em uma classe de cima, qual delas.
    pub owner: String,
    /// Tem campos ou itens para mostrar.
    pub open: bool,
}

impl Variable {
    /// Com o que perguntar o que há dentro dele.
    fn inside(&self) -> (String, String) {
        (self.path.clone(), self.owner.clone())
    }
}

#[derive(Debug, Deserialize)]
struct Placed {
    file: PathBuf,
    line: usize,
    valid: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
enum Event {
    Running,
    Paused {
        reason: String,
        text: String,
        stack: Vec<Frame>,
        frame: usize,
        locals: Vec<Variable>,
    },
    Locals { frame: usize, locals: Vec<Variable> },
    Value { text: String, value: String, ok: bool },
    Members { path: String, owner: String, members: Vec<Variable> },
    Breaks { breaks: Vec<Placed> },
    NoDebugInfo,
    Exited { code: i32 },
    Error { text: String },
    /// O processo acabou. Vem daqui, e não dele.
    Closed { reason: Option<String> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DebugStatus {
    /// Compilando o depurador ou abrindo o programa.
    Starting,
    Running,
    Paused,
    /// O programa acabou, e o console espera uma tecla.
    Finished,
}

/// O que o workspace precisa fazer.
#[derive(Debug)]
pub enum DebugEvent {
    /// Mostrar a rotina selecionada.
    Paused,
    NoDebugInfo,
    /// Pontos de parada em linhas com ou sem código.
    Placed(Vec<(PathBuf, usize, bool)>),
    Exited(i32),
    Failed(String),
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    Continue,
    Pause,
    Over,
    Into,
    Out,
}

pub struct PasCraftDebugger {
    pub status: DebugStatus,
    /// Por que parou, quando não é óbvio.
    pub text: String,
    pub stack: Vec<Frame>,
    pub frame: usize,
    pub locals: Vec<Variable>,
    /// Expressões já avaliadas nesta parada. None: a resposta ainda não chegou.
    pub values: HashMap<String, Option<Result<String, String>>>,
    /// O que há dentro do que foi aberto nesta parada. None: a resposta ainda não chegou.
    members: HashMap<(String, String), Option<Vec<Variable>>>,
    /// As variáveis da rotina escolhida ainda não chegaram.
    pub choosing: bool,
    /// Quantas vezes já parou.
    pub pauses: u32,
    /// Muda junto com qualquer coisa daqui.
    pub revision: u64,
    commands: Sender<String>,
    events: Receiver<Event>,
    process: Arc<Mutex<Running>>,
}

impl PasCraftDebugger {
    pub fn start(project: &Project, breaks: &[Breakpoint], exceptions: bool, linux: &Linux, wake: Wake) -> Self {
        let (commands, queue) = mpsc::channel();
        let (sender, events) = mpsc::channel();
        let process = Arc::new(Mutex::new(Running::default()));
        let shared = process.clone();
        let console = !project.graphical;
        let remote = project.platform.is_linux().then(|| (linux.clone(), project.executable.clone()));
        // No Linux, os caminhos são os de lá
        let (exe, dir) = match &remote {
            Some((linux, exe)) => {
                let folder = linux.folder(exe).unwrap_or_default();
                (format!("{folder}/{}", exe.file_name().unwrap_or_default().to_string_lossy()).into(), folder.into())
            }
            None => (project.executable.clone(), project.executable.parent().unwrap_or(Path::new("")).to_owned()),
        };
        thread::spawn(move || {
            let send = |event| {
                let _ = sender.send(event);
                wake();
            };
            let reason = match &remote {
                Some((linux, exe)) => run_linux(linux, exe, console, queue, &shared, &send),
                None => run(console, queue, &shared, &send),
            }
            .err();
            send(Event::Closed { reason });
        });
        let debugger = Self {
            status: DebugStatus::Starting,
            text: String::new(),
            stack: Vec::new(),
            frame: 0,
            locals: Vec::new(),
            values: HashMap::new(),
            members: HashMap::new(),
            choosing: false,
            pauses: 0,
            revision: 0,
            commands,
            events,
            process,
        };
        debugger.send(json!({
            "cmd": "start",
            "exe": exe,
            "dir": dir,
            "exceptions": exceptions,
            "breaks": list(breaks),
        }));
        debugger
    }

    fn send(&self, command: Value) {
        let _ = self.commands.send(command.to_string());
    }

    pub fn is_paused(&self) -> bool {
        self.status == DebugStatus::Paused
    }

    /// O programa vai rodar: o que se sabia dele deixa de valer.
    fn resume(&mut self) {
        self.status = DebugStatus::Running;
        self.text.clear();
        self.stack.clear();
        self.locals.clear();
        self.values.clear();
        self.members.clear();
        self.choosing = false;
        self.revision += 1;
    }

    pub fn step(&mut self, step: Step) {
        if (step == Step::Pause) == self.is_paused() {
            return;
        }
        let name = match step {
            Step::Continue => "continue",
            Step::Pause => "pause",
            Step::Over => "over",
            Step::Into => "into",
            Step::Out => "out",
        };
        self.send(json!({"cmd": name}));
        if step != Step::Pause {
            self.resume();
        }
    }

    pub fn run_to(&mut self, file: &Path, line: usize) {
        if self.is_paused() {
            self.send(json!({"cmd": "runto", "file": file, "line": line}));
            self.resume();
        }
    }

    pub fn set_breaks(&self, breaks: &[Breakpoint]) {
        self.send(json!({"cmd": "breaks", "breaks": list(breaks)}));
    }

    pub fn set_exceptions(&self, on: bool) {
        self.send(json!({"cmd": "exceptions", "on": on}));
    }

    pub fn select_frame(&mut self, index: usize) {
        if self.is_paused() && index < self.stack.len() {
            self.frame = index;
            self.locals.clear();
            self.values.clear();
            self.members.clear();
            self.choosing = true;
            self.revision += 1;
            self.send(json!({"cmd": "frame", "index": index}));
        }
    }

    /// Pede o valor de uma expressão, uma vez por parada.
    pub fn evaluate(&mut self, text: &str) {
        if self.is_paused() && !self.values.contains_key(text) {
            self.values.insert(text.to_owned(), None);
            self.send(json!({"cmd": "eval", "text": text, "frame": self.frame}));
        }
    }

    /// Pede o que há dentro de um objeto, registro ou vetor, uma vez por parada.
    pub fn expand(&mut self, variable: &Variable) {
        if self.is_paused() && !self.members.contains_key(&variable.inside()) {
            self.members.insert(variable.inside(), None);
            self.send(json!({
                "cmd": "members",
                "path": variable.path,
                "declared": variable.declared,
                "owner": variable.owner,
                "frame": self.frame,
            }));
        }
    }

    /// None: ninguém pediu. Some(None): a resposta ainda não chegou.
    pub fn members(&self, variable: &Variable) -> Option<Option<&[Variable]>> {
        self.members.get(&variable.inside()).map(Option::as_deref)
    }

    pub fn poll(&mut self) -> Vec<DebugEvent> {
        let mut result = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            self.revision += 1;
            match event {
                Event::Running => self.resume(),
                Event::Paused { reason, text, stack, frame, locals } => {
                    self.status = DebugStatus::Paused;
                    self.text = match reason.as_str() {
                        "exception" => explain_exception(text),
                        "pause" => "Pausado.".into(),
                        _ => String::new(),
                    };
                    self.values.clear();
                    self.members.clear();
                    self.choosing = false;
                    self.pauses += 1;
                    (self.stack, self.frame, self.locals) = (stack, frame, locals);
                    result.push(DebugEvent::Paused);
                }
                Event::Locals { frame, locals } => {
                    if frame == self.frame {
                        self.locals = locals;
                        self.choosing = false;
                    }
                }
                Event::Members { path, owner, members } => {
                    if let Some(slot) = self.members.get_mut(&(path, owner)) {
                        *slot = Some(members);
                    }
                }
                Event::Value { text, value, ok } => {
                    // Uma resposta de antes do último passo não vale mais
                    if let Some(slot) = self.values.get_mut(&text) {
                        *slot = Some(if ok { Ok(value) } else { Err(value) });
                    }
                }
                Event::Breaks { breaks } => {
                    let placed = breaks.into_iter().map(|b| (b.file, b.line, b.valid));
                    result.push(DebugEvent::Placed(placed.collect()));
                }
                Event::NoDebugInfo => result.push(DebugEvent::NoDebugInfo),
                Event::Exited { code } => {
                    self.resume();
                    self.status = DebugStatus::Finished;
                    result.push(DebugEvent::Exited(code));
                }
                Event::Error { text } => result.push(DebugEvent::Failed(text)),
                Event::Closed { reason } => {
                    result.extend(reason.map(DebugEvent::Failed));
                    result.push(DebugEvent::Closed);
                }
            }
        }
        result
    }
}

impl Drop for PasCraftDebugger {
    fn drop(&mut self) {
        if let Ok(mut process) = self.process.lock() {
            process.stop();
        }
    }
}

fn list(breaks: &[Breakpoint]) -> Vec<Value> {
    breaks.iter().map(|b| json!({"file": b.file, "line": b.line})).collect()
}

/// O executável do depurador, compilado só quando algo mudou.
fn build(root: &Path) -> Result<PathBuf, String> {
    let lazarus = lazarus_dir();
    let bin = find_fpc(&lazarus)?;
    let packages = PackageFinder::for_user(&lazarus).resolve(&[("fpdebug".to_owned(), None)]);
    let units = |path: &&PathBuf| path.join("fpdbgcontroller.ppu").is_file();
    let Some(folder) = packages.unit_paths.iter().find(units) else {
        return Err("O FpDebug não foi encontrado compilado na pasta do Lazarus.".into());
    };
    let mut hasher = DefaultHasher::new();
    (SOURCES, &bin).hash(&mut hasher);
    let info = std::fs::metadata(folder.join("fpdbgcontroller.ppu")).map_err(|e| e.to_string())?;
    (folder, info.len(), info.modified().ok()).hash(&mut hasher);

    let target = root.join(format!("{:016x}", hasher.finish()));
    let exe = target.join(EXE);
    if exe.is_file() {
        return Ok(exe);
    }
    // Uma pasta para cada compilação: parar e depurar de novo pode começar outra antes do fim desta
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let work = root.join(format!("tmp-{}-{id}", std::process::id()));
    let compile = || {
        let failed = |e: std::io::Error| format!("{}: {e}", work.display());
        std::fs::create_dir_all(&work).map_err(failed)?;
        for (name, text) in SOURCES {
            std::fs::write(work.join(name), text).map_err(failed)?;
        }
        run_fpc(&bin, &work, "o depurador", |command| {
            command.args(["-Scghi", "-FU.", "-FE."]);
            command.args(packages.unit_paths.iter().map(|p| format!("-Fu{}", p.display())));
            command.arg("PasCraftDebugger.lpr");
        })?;
        std::fs::create_dir_all(&target).map_err(failed)?;
        std::fs::rename(work.join(EXE), &exe).or_else(|e| match exe.is_file() {
            true => Ok(()), // outra IDE terminou antes
            false => Err(failed(e)),
        })
    };
    let result = compile();
    let _ = std::fs::remove_dir_all(&work);
    result.map(|()| exe)
}

fn run(
    console: bool,
    commands: Receiver<String>,
    process: &Mutex<Running>,
    send: &dyn Fn(Event),
) -> Result<(), String> {
    let exe = build(&data_dir().join("debugger"))?;
    let (input, output) = {
        let mut process = process.lock().map_err(|e| e.to_string())?;
        if process.closed {
            return Ok(()); // a pessoa parou durante a compilação
        }
        let mut command = Command::new(&exe);
        if console {
            command.arg("--console").creation_flags(CREATE_NEW_CONSOLE);
        } else {
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Não foi possível abrir o depurador: {e}"))?;
        let pipes = child.stdin.take().zip(child.stdout.take());
        process.child = Some(child);
        pipes.ok_or("O depurador abriu sem entrada e saída.")?
    };
    obey(input, commands);
    for line in BufReader::new(output).split(b'\n') {
        send(parse(&line.map_err(|e| e.to_string())?)?);
    }
    Ok(())
}

/// Passa os comandos da janela para o depurador.
fn obey(mut input: impl Write + Send + 'static, commands: Receiver<String>) {
    thread::spawn(move || {
        while let Ok(command) = commands.recv() {
            if input.write_all(command.as_bytes()).and_then(|()| input.write_all(b"\n")).is_err() {
                break;
            }
        }
    });
}

fn parse(line: &[u8]) -> Result<Event, String> {
    // O texto do programa pode não ser UTF-8
    serde_json::from_str(&String::from_utf8_lossy(line))
        .map_err(|e| format!("Resposta inválida do depurador: {e}"))
}

/// O depurador para Linux, compilado do código dos pacotes: as units prontas são as do Windows.
fn build_linux(root: &Path) -> Result<PathBuf, String> {
    let lazarus = lazarus_dir();
    can_build(&lazarus, Platform::Linux64)?;
    let bin = find_fpc(&lazarus)?;
    let packages = PackageFinder::for_user(&lazarus).resolve(&[("fpdebug".to_owned(), None)]);
    let Some(main) = packages.sources.iter().map(|p| p.join("fpdbgcontroller.pas")).find(|f| f.is_file()) else {
        return Err("O código do FpDebug não foi encontrado, e a depuração no Linux precisa dele.".into());
    };
    let mut hasher = DefaultHasher::new();
    (SOURCES, LINUX_SOURCES, &bin).hash(&mut hasher);
    for file in [main, bin.join(compiler_name(Platform::Linux64))] {
        let info = std::fs::metadata(&file).map_err(|e| e.to_string())?;
        (file, info.len(), info.modified().ok()).hash(&mut hasher);
    }
    let target = root.join(format!("linux-{:016x}", hasher.finish()));
    let exe = target.join(LINUX_EXE);
    if exe.is_file() {
        return Ok(exe);
    }
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let work = root.join(format!("tmp-linux-{}-{id}", std::process::id()));
    let compile = || {
        let failed = |e: std::io::Error| format!("{}: {e}", work.display());
        std::fs::create_dir_all(&work).map_err(failed)?;
        for (name, text) in SOURCES.iter().chain(LINUX_SOURCES) {
            std::fs::write(work.join(name), text).map_err(failed)?;
        }
        let compiler = compiler_name(Platform::Linux64);
        run_compiler(&bin, compiler, &work, "o depurador para Linux", |command| {
            command.args(["-Tlinux", "-FU.", "-FE."]);
            for folder in &packages.sources {
                command.arg(format!("-Fu{}", folder.display())).arg(format!("-Fi{}", folder.display()));
                let process = folder.join("fcl-proc331");
                if process.is_dir() {
                    command.arg(format!("-Fu{}", process.display())).arg(format!("-Fi{}", process.display()));
                }
            }
            command.arg("PasCraftDebugger.lpr");
        })?;
        std::fs::create_dir_all(&target).map_err(failed)?;
        std::fs::rename(work.join(LINUX_EXE), &exe).or_else(|e| match exe.is_file() {
            true => Ok(()),
            false => Err(failed(e)),
        })
    };
    let result = compile();
    let _ = std::fs::remove_dir_all(&work);
    result.map(|()| exe)
}

/// Um nome para o terminal que o depurador e a janela de console combinam.
fn terminal_id() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis();
    format!("{}-{time}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Manda o programa e o depurador para o Linux, e conversa com ele pela mesma conexão. Quando ela
/// acaba, o depurador encerra o programa.
fn run_linux(
    linux: &Linux,
    program: &Path,
    console: bool,
    commands: Receiver<String>,
    process: &Mutex<Running>,
    send: &dyn Fn(Event),
) -> Result<(), String> {
    let helper = build_linux(&data_dir().join("debugger"))?;
    linux.send(program, &linux.folder(program)?, process)?;
    let folder = linux.helper_folder(&helper)?;
    linux.send_once(&helper, &folder, process)?;
    let path = quote(&format!("{folder}/{LINUX_EXE}"));
    let id = terminal_id();
    let script = if console { format!("exec {path} --console {id}") } else { format!("exec {path}") };
    let (input, output, errors) = {
        let mut process = process.lock().map_err(|e| e.to_string())?;
        if process.closed {
            return Ok(());
        }
        let failed = |e| format!("Não foi possível abrir o {}: {e}", linux.title());
        if console {
            let mut terminal = linux.command(&format!("exec {path} --terminal {id}"), true)?;
            process.terminal = Some(terminal.spawn().map_err(failed)?);
        }
        let mut command = linux.command(&script, false)?;
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().map_err(failed)?;
        let pipes = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        process.child = Some(child);
        match pipes {
            (Some(input), Some(output), Some(errors)) => (input, output, errors),
            _ => return Err("O depurador abriu sem entrada e saída.".into()),
        }
    };
    let errors = thread::spawn(move || {
        let mut text = Vec::new();
        for line in BufReader::new(errors).split(b'\n').map_while(Result::ok) {
            if text.len() < 16 * 1024 {
                text.extend(line);
                text.push(b'\n');
            }
        }
        String::from_utf8_lossy(&text).replace('\0', "")
    });
    obey(input, commands);
    let mut answered = false;
    for line in BufReader::new(output).split(b'\n') {
        let line = line.map_err(|e| e.to_string())?;
        // O shell da pessoa pode escrever algo ao entrar
        if !answered && !line.starts_with(b"{") {
            continue;
        }
        answered = true;
        send(local(parse(&line)?));
    }
    let child = {
        let mut process = process.lock().map_err(|e| e.to_string())?;
        if process.closed {
            return Ok(());
        }
        process.child.take()
    };
    let code = child.and_then(|mut c| c.wait().ok()).and_then(|status| status.code()).unwrap_or(-1);
    if code != 0 {
        let text = errors.join().unwrap_or_default();
        return Err(match code {
            255 if matches!(linux, Linux::Ssh(_)) => explain_ssh(&text, linux.title()),
            126 | 127 if !answered => format!(
                "O depurador não abriu em {}. Ele precisa de um Linux de 64 bits. {}", linux.title(), text.trim()
            ),
            _ => format!("O depurador parou em {} com o código {code}. {}", linux.title(), text.trim()),
        });
    }
    // O console espera o Enter, para dar tempo de ler o resultado
    loop {
        {
            let mut process = process.lock().map_err(|e| e.to_string())?;
            let open = process.terminal.as_mut().is_some_and(|t| matches!(t.try_wait(), Ok(None)));
            if process.closed || !open {
                return Ok(());
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// No Linux, as barras dos nomes dos arquivos chegam ao contrário.
fn local(mut event: Event) -> Event {
    if let Event::Paused { stack, .. } = &mut event {
        for frame in stack.iter_mut().filter(|f| f.file.get(1..2) == Some(":")) {
            frame.file = frame.file.replace('/', "\\");
        }
    }
    event
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parar e depurar de novo antes de o depurador ficar pronto compila duas vezes ao mesmo tempo.
    #[test]
    fn builds_at_the_same_time() {
        let root = std::env::temp_dir().join(format!("pascraft-depurador-{}", std::process::id()));
        let builds: Vec<_> = (0..4)
            .map(|_| {
                let root = root.clone();
                thread::spawn(move || build(&root))
            })
            .collect();
        let results: Vec<_> = builds.into_iter().map(|b| b.join().unwrap()).collect();
        let _ = std::fs::remove_dir_all(&root);
        assert!(results.iter().all(Result::is_ok), "{results:?}");
    }
}
