//! Controller: pergunta ao banco de dados por um programa à parte.
//!
//! O PasCraftDBTool usa os próprios componentes. Um servidor que não responde prende só ele, e
//! desistir da pergunta encerra o programa.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use serde::Deserialize;
use serde_json::Value;

use super::pascraft_client_libraries as client_libraries;
use super::pascraft_host_build::{CREATE_NO_WINDOW, compile_apart, data_dir, find_fpc, run_fpc};
use super::pascraft_lazarus::lazarus_dir;
use crate::model::pascraft_fields::FieldInfo;

const SOURCE: &[u8] = include_bytes!("../../host/PasCraftDBTool.lpr");

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Table {
    pub name: String,
    pub columns: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Reply {
    error: Option<String>,
    pub ms: u64,
    pub tables: Vec<Table>,
    /// Os campos que um SELECT ou uma tabela tem.
    pub fields: Vec<FieldInfo>,
    /// Parâmetros sem valor: o comando ainda não foi executado.
    pub missing: Vec<String>,
    /// Quantos registros o comando mudaria.
    pub affected: Option<i64>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    /// Há mais registros além destes.
    pub more: bool,
}

#[derive(Default)]
struct Running {
    cancelled: bool,
    child: Option<Child>,
}

fn lock(running: &Mutex<Running>) -> MutexGuard<'_, Running> {
    running.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Uma pergunta em andamento. Largar dela encerra o programa.
pub struct Question {
    receiver: Receiver<Result<Reply, String>>,
    running: Arc<Mutex<Running>>,
}

impl Question {
    /// `package`: o .lpk dos componentes. `folder`: de onde partem os caminhos relativos.
    pub fn ask(
        package: PathBuf,
        folder: PathBuf,
        request: Value,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (sender, receiver) = mpsc::channel();
        let running = Arc::new(Mutex::new(Running::default()));
        let shared = running.clone();
        thread::spawn(move || {
            let result = build_tool(&package)
                .and_then(|exe| run(&exe, &folder, &request.to_string(), &shared));
            let _ = sender.send(result);
            wake();
        });
        Self { receiver, running }
    }

    pub fn poll(&self) -> Option<Result<Reply, String>> {
        match self.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("O teste foi interrompido.".into())),
        }
    }
}

impl Drop for Question {
    fn drop(&mut self) {
        let mut running = lock(&self.running);
        running.cancelled = true;
        if let Some(child) = &mut running.child {
            let _ = child.kill();
        }
    }
}

fn run(exe: &Path, folder: &Path, request: &str, running: &Mutex<Running>) -> Result<Reply, String> {
    let failed = |e: std::io::Error| format!("Não foi possível executar {}: {e}", exe.display());
    let (stdin, stdout) = {
        let mut running = lock(running);
        if running.cancelled {
            return Err("Cancelado.".into());
        }
        let mut child = Command::new(exe)
            .current_dir(folder)
            .env("PATH", client_libraries::search_path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(failed)?;
        let pipes = (child.stdin.take(), child.stdout.take());
        running.child = Some(child);
        pipes
    };
    // A senha vai por aqui, e não na linha de comando, que os outros programas veem
    if let Some(mut stdin) = stdin {
        stdin.write_all(request.as_bytes()).map_err(failed)?;
    }
    let mut text = Vec::new();
    if let Some(mut stdout) = stdout {
        std::io::Read::read_to_end(&mut stdout, &mut text).map_err(failed)?;
    }
    if let Some(mut child) = lock(running).child.take() {
        let _ = child.wait();
    }
    let reply: Reply = serde_json::from_slice(&text)
        .map_err(|_| "O programa de teste fechou sem responder.".to_owned())?;
    match reply.error {
        Some(error) => Err(error),
        None => Ok(reply),
    }
}

/// Compila só quando o programa, os componentes ou o compilador mudaram.
fn build_tool(package: &Path) -> Result<PathBuf, String> {
    let bin = find_fpc(&lazarus_dir())?;
    let units = package.parent().unwrap_or(Path::new(""));
    let mut hasher = DefaultHasher::new();
    (SOURCE, &bin, units).hash(&mut hasher);
    let mut files: Vec<PathBuf> =
        fs::read_dir(units).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("pas")));
    files.sort();
    files.push(bin.join("ppcx64.exe"));
    for file in files {
        let info = fs::metadata(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        (file, info.len(), info.modified().ok()).hash(&mut hasher);
    }
    let folder = data_dir().join("banco").join(format!("{:016x}", hasher.finish()));
    let exe = folder.join("PasCraftDBTool.exe");
    if exe.is_file() {
        return Ok(exe);
    }
    compile_apart(&exe, |work| {
        fs::create_dir_all(work)
            .and_then(|()| fs::write(work.join("PasCraftDBTool.lpr"), SOURCE))
            .map_err(|e| format!("{}: {e}", work.display()))?;
        run_fpc(&bin, work, "o teste do banco de dados", |command| {
            command
                .args(["-FU.", "-FE."])
                .arg(format!("-Fu{}", units.display()))
                .arg("PasCraftDBTool.lpr");
        })
    })
}
