//! Controller: compila e executa o projeto, sem parar a janela.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

use super::pascraft_host_build::{CREATE_NO_WINDOW, find_fpc, path_with};
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_packages::PackageFinder;
use crate::model::pascraft_project::{Project, manifest_resource};

const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub enum BuildEvent {
    Message(Message),
    Finished { success: bool },
}

pub struct Build {
    pub events: Receiver<BuildEvent>,
    child: Arc<Mutex<Option<Child>>>,
}

impl Build {
    pub fn start(project: Project, lazarus: PathBuf, wake: impl Fn() + Send + 'static) -> Self {
        let (sender, events) = mpsc::channel();
        let child = Arc::new(Mutex::new(None));
        let shared = child.clone();
        thread::spawn(move || {
            let send = |event| {
                let _ = sender.send(event);
                wake();
            };
            let success = compile(&project, &lazarus, &shared, &send).unwrap_or_else(|error| {
                send(BuildEvent::Message(Message::new(Severity::Error, error)));
                false
            });
            send(BuildEvent::Finished { success });
        });
        Self { events, child }
    }
}

impl Drop for Build {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.lock().ok().and_then(|mut c| c.take()) {
            kill_tree(&mut child);
        }
    }
}

fn kill_tree(child: &mut Child) {
    if matches!(child.try_wait(), Ok(None)) {
        // O fpc.exe chama o compilador, e o console chama o programa
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// A saída do FPC usa a página de código do Windows quando não é UTF-8.
fn decode(bytes: &[u8]) -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MultiByteToWideChar(
            page: u32,
            flags: u32,
            text: *const u8,
            len: i32,
            out: *mut u16,
            out_len: i32,
        ) -> i32;
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    let Ok(len) = i32::try_from(bytes.len()) else {
        return String::from_utf8_lossy(bytes).into_owned();
    };
    // Nessas páginas, um caractere nunca ocupa mais unidades do que bytes
    let mut wide = vec![0u16; bytes.len()];
    // SAFETY: os ponteiros e tamanhos são os dos vetores acima, vivos durante a chamada.
    let count = unsafe { MultiByteToWideChar(0, 0, bytes.as_ptr(), len, wide.as_mut_ptr(), len) };
    String::from_utf16_lossy(&wide[..usize::try_from(count).unwrap_or(0)])
}

fn compile(
    project: &Project,
    lazarus: &Path,
    shared: &Mutex<Option<Child>>,
    send: &dyn Fn(BuildEvent),
) -> Result<bool, String> {
    let bin = find_fpc(lazarus)?;
    let config = std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("lazarus"));
    let packages = PackageFinder::new(lazarus, config.as_deref()).resolve(&project.packages);
    for warning in &packages.warnings {
        send(BuildEvent::Message(Message::new(Severity::Warning, warning)));
    }

    let folder = |path: &Path| {
        std::fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))
    };
    folder(&project.unit_output)?;
    folder(project.executable.parent().unwrap_or(Path::new("")))?;
    create_resource(project)?;
    drop_stale_units(project);

    let mut command = Command::new(bin.join("fpc.exe"));
    command
        .current_dir(project.folder())
        .env("PATH", path_with(&bin)?)
        .args(&project.options)
        .args(&packages.options)
        .arg("-vewnhb")
        .arg(if project.graphical { "-WG" } else { "-WC" });
    if packages.uses_lcl {
        command.args(["-dLCL", "-dLCLwin32"]);
    }
    let mut path = |option: &str, path: &Path| {
        command.arg(format!("{option}{}", path.display()));
    };
    for include in &project.include_paths {
        path("-Fi", include);
    }
    // Sem barra no fim: o Windows leria \" como aspas dentro do argumento
    path("-Fu", project.folder());
    for units in project.unit_paths.iter().chain(&packages.unit_paths) {
        path("-Fu", units);
    }
    path("-FU", &project.unit_output);
    path("-o", &project.executable);
    let mut child = command
        .arg(&project.main)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Não foi possível executar o FPC: {e}"))?;
    let output = child.stdout.take().ok_or("O FPC abriu sem saída.")?;
    *shared.lock().map_err(|e| e.to_string())? = Some(child);

    let mut output = BufReader::new(output);
    let mut line = Vec::new();
    while output.read_until(b'\n', &mut line).map_err(|e| e.to_string())? > 0 {
        if let Some(message) = Message::parse(&decode(&line), project.folder()) {
            send(BuildEvent::Message(message));
        }
        line.clear();
    }
    let child = shared.lock().map_err(|e| e.to_string())?.take();
    let Some(mut child) = child else { return Ok(false) }; // cancelada
    Ok(child.wait().map_err(|e| e.to_string())?.success())
}

/// O FPC guarda a hora do código com precisão de 2 segundos: salvar logo depois de compilar
/// passaria despercebido, e o programa sairia com o código antigo. Apaga as units compiladas
/// que podem estar nessa situação.
fn drop_stale_units(project: &Project) {
    let precision = Duration::from_secs(3);
    let modified = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let name = |path: &Path| {
        path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
    };
    let mut sources: HashMap<String, SystemTime> = HashMap::new();
    let mut includes = SystemTime::UNIX_EPOCH;
    let folders = [project.folder()].into_iter().chain(project.unit_paths.iter().map(|p| &**p));
    let folders = folders.chain(project.include_paths.iter().map(|p| &**p));
    for entry in folders.flat_map(std::fs::read_dir).flatten().flatten() {
        let path = entry.path();
        let extension = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let Some(time) = modified(&path) else { continue };
        match extension.as_str() {
            "pas" | "pp" | "lfm" => {
                let newest = sources.entry(name(&path)).or_insert(time);
                *newest = time.max(*newest);
            }
            "inc" => includes = includes.max(time),
            _ => {}
        }
    }
    for entry in std::fs::read_dir(&project.unit_output).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "ppu")
            && let Some(source) = sources.get(&name(&path))
            && let Some(compiled) = modified(&path)
            && includes.max(*source) + precision > compiled
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// O Lazarus gera este arquivo ao compilar, então um projeto baixado pode vir sem ele.
fn create_resource(project: &Project) -> Result<(), String> {
    let res = project.main.with_extension("res");
    let source = std::fs::read(&project.main).unwrap_or_default();
    let source = String::from_utf8_lossy(&source).to_lowercase();
    if !project.manifest || res.exists() || !source.contains("{$r *.res}") {
        return Ok(());
    }
    std::fs::write(&res, manifest_resource()).map_err(|e| format!("{}: {e}", res.display()))
}

/// O programa da pessoa, em execução.
pub struct Program {
    child: Child,
}

impl Program {
    pub fn start(project: &Project) -> Result<Self, String> {
        let exe = &project.executable;
        let mut command;
        if project.graphical {
            command = Command::new(exe);
        } else {
            // O console espera uma tecla, para dar tempo de ler o resultado
            command = Command::new("cmd");
            command
                .raw_arg(format!("/c \"\"{}\" & pause\"", exe.display()))
                .creation_flags(CREATE_NEW_CONSOLE);
        }
        command
            .current_dir(exe.parent().unwrap_or(Path::new("")))
            .spawn()
            .map(|child| Self { child })
            .map_err(|e| format!("Não foi possível executar {}: {e}", exe.display()))
    }

    /// O código de saída, se já acabou.
    pub fn finished(&mut self) -> Option<i32> {
        self.child.try_wait().ok().flatten().map(|status| status.code().unwrap_or(-1))
    }

    pub fn stop(&mut self) {
        kill_tree(&mut self.child);
    }
}
