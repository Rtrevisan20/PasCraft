//! Controller: os plugins, cada um em um processo próprio.
//!
//! Um plugin nunca mexe na IDE diretamente: manda pedidos, e o workspace os executa com os
//! mesmos comandos dos botões. Se ele travar ou fechar, só os comandos dele param.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread;

use super::pascraft_designer::Wake;
use super::pascraft_host_build::{CREATE_NO_WINDOW, data_dir, find_fpc, lazarus_dir, path_with};
use crate::model::pascraft_plugin_api::{API_VERSION, Event, Manifest, MenuItem, PluginRequest};

/// A unit que os plugins em Pascal usam.
const LIBRARY: &str = include_str!("../../plugins/PasCraftPlugin.pas");
/// Pedidos à espera. Um plugin que manda sem parar espera a IDE, e não enche a memória.
const MAX_PENDING: usize = 64;
const MAX_LINE: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum PluginState {
    /// Compilando ou abrindo.
    Starting,
    Running,
    Stopped(String),
}

enum FromPlugin {
    Started,
    Request(PluginRequest),
    Stopped(String),
}

#[derive(Default)]
struct Process {
    child: Option<Child>,
    closed: bool,
}

pub struct Plugin {
    /// O plugin.json, que também identifica o plugin.
    pub file: PathBuf,
    pub manifest: Manifest,
    pub state: PluginState,
    pub menu: Vec<MenuItem>,
    events: Sender<String>,
    requests: Receiver<FromPlugin>,
    process: Arc<Mutex<Process>>,
}

impl Plugin {
    fn start(file: &Path, project: Option<&Path>, wake: Wake) -> Self {
        let (events, event_queue) = mpsc::channel();
        let (sender, requests) = mpsc::sync_channel(MAX_PENDING);
        let process = Arc::new(Mutex::new(Process::default()));
        let (manifest, state) = match Manifest::load(file) {
            Ok(manifest) => {
                let (file, program, shared) =
                    (file.to_owned(), manifest.program.clone(), process.clone());
                thread::spawn(move || {
                    let result = run(&file, &program, event_queue, &shared, &sender, &wake);
                    // Depois de um erro ele pode ainda estar aberto
                    if let Some(mut child) = shared.lock().ok().and_then(|mut p| p.child.take()) {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                    let reason = result.err().unwrap_or_else(|| "O plugin fechou.".into());
                    let _ = sender.send(FromPlugin::Stopped(reason));
                    wake();
                });
                (manifest, PluginState::Starting)
            }
            Err(error) => {
                let folder = file.parent().and_then(Path::file_name).unwrap_or_default();
                let name = folder.to_string_lossy().into_owned();
                (Manifest { name, ..Default::default() }, PluginState::Stopped(error))
            }
        };
        let plugin =
            Self { file: file.to_owned(), manifest, state, menu: Vec::new(), events, requests, process };
        plugin.send(&Event::Start { api: API_VERSION, project });
        plugin
    }

    fn send(&self, event: &Event) {
        if let Ok(text) = serde_json::to_string(event) {
            // Se o processo acabou, o evento Stopped já avisa
            let _ = self.events.send(text);
        }
    }
}

impl Drop for Plugin {
    fn drop(&mut self) {
        if let Ok(mut process) = self.process.lock() {
            process.closed = true;
            if let Some(mut child) = process.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

pub struct PasCraftPluginManager {
    /// Onde a lista fica guardada.
    file: PathBuf,
    pub plugins: Vec<Plugin>,
    wake: Wake,
}

impl PasCraftPluginManager {
    /// `config`: a pasta de configuração do PasCraft.
    pub fn new(config: &Path, wake: Wake) -> Self {
        let file = config.join("plugins.json");
        let paths: Vec<PathBuf> = std::fs::read(&file)
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        let plugins = paths.iter().map(|p| Plugin::start(p, None, wake.clone())).collect();
        Self { file, plugins, wake }
    }

    pub fn is_starting(&self) -> bool {
        self.plugins.iter().any(|p| p.state == PluginState::Starting)
    }

    pub fn install(&mut self, file: &Path, project: Option<&Path>) -> Result<(), String> {
        Manifest::load(file)?;
        if self.plugins.iter().any(|p| p.file == file) {
            return Err("Este plugin já está instalado.".into());
        }
        self.plugins.push(Plugin::start(file, project, self.wake.clone()));
        self.save()
    }

    pub fn remove(&mut self, file: &Path) -> Result<(), String> {
        self.plugins.retain(|p| p.file != file);
        self.save()
    }

    /// Lê o plugin.json e compila de novo, se o código mudou.
    pub fn restart(&mut self, file: &Path, project: Option<&Path>) {
        if let Some(plugin) = self.plugins.iter_mut().find(|p| p.file == file) {
            *plugin = Plugin::start(file, project, self.wake.clone());
        }
    }

    pub fn send(&self, file: &Path, event: &Event) {
        if let Some(plugin) = self.plugins.iter().find(|p| p.file == file) {
            plugin.send(event);
        }
    }

    pub fn send_all(&self, event: &Event) {
        for plugin in &self.plugins {
            plugin.send(event);
        }
    }

    /// Os pedidos que chegaram, com o plugin de cada um.
    pub fn poll(&mut self) -> Vec<(PathBuf, PluginRequest)> {
        let mut result = Vec::new();
        for plugin in &mut self.plugins {
            // Com limite: um plugin que não para de mandar não pode prender a janela
            for event in plugin.requests.try_iter().take(MAX_PENDING) {
                match event {
                    FromPlugin::Started => plugin.state = PluginState::Running,
                    FromPlugin::Request(PluginRequest::Menu { items }) => plugin.menu = items,
                    FromPlugin::Request(request) => result.push((plugin.file.clone(), request)),
                    FromPlugin::Stopped(reason) => {
                        plugin.menu.clear();
                        plugin.state = PluginState::Stopped(reason);
                    }
                }
            }
        }
        result
    }

    fn save(&self) -> Result<(), String> {
        let paths: Vec<&PathBuf> = self.plugins.iter().map(|p| &p.file).collect();
        let text = serde_json::to_string_pretty(&paths).map_err(|e| e.to_string())?;
        let folder = self.file.parent().unwrap_or(Path::new(""));
        std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&self.file, text))
            .map_err(|e| format!("Não foi possível guardar a lista de plugins: {e}"))
    }
}

/// O executável do plugin. Um programa em Pascal é compilado quando muda.
fn build(folder: &Path, program: &Path) -> Result<PathBuf, String> {
    let source = folder.join(program);
    if !source.is_file() {
        return Err(format!("Arquivo não encontrado: {}", source.display()));
    }
    let extension = source.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if !["lpr", "pas", "pp", "dpr"].contains(&extension.as_str()) {
        return Ok(source);
    }
    let bin = find_fpc(&lazarus_dir())?;
    let mut hasher = DefaultHasher::new();
    (LIBRARY, &bin, &source).hash(&mut hasher);
    let mut files: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().collect();
    files.sort_by_key(std::fs::DirEntry::file_name);
    for file in files {
        let info = file.metadata().ok().filter(std::fs::Metadata::is_file);
        (file.file_name(), info.map(|i| (i.len(), i.modified().ok()))).hash(&mut hasher);
    }
    let target = data_dir().join("plugins").join(format!("{:016x}", hasher.finish()));
    let exe = target.join("plugin.exe");
    if exe.is_file() {
        return Ok(exe);
    }
    let failed = |e: std::io::Error| format!("{}: {e}", target.display());
    std::fs::create_dir_all(&target).map_err(failed)?;
    std::fs::write(target.join("PasCraftPlugin.pas"), LIBRARY).map_err(failed)?;
    let output = Command::new(bin.join("fpc.exe"))
        .current_dir(&target)
        .env("PATH", path_with(&bin)?)
        .args(["-MObjFPC", "-Scghi", "-O1", "-Xs", "-FcUTF8", "-vew", "-FU.", "-Fu."])
        .arg(format!("-Fu{}", folder.display()))
        .arg(format!("-o{}", exe.display()))
        .arg(&source)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Não foi possível executar o FPC: {e}"))?;
    if output.status.success() && exe.is_file() {
        return Ok(exe);
    }
    let _ = std::fs::remove_file(&exe);
    let text = String::from_utf8_lossy(&output.stdout);
    let wrong = |l: &&str| l.contains("Error:") || l.contains("Fatal:");
    let errors: Vec<&str> = text.lines().filter(wrong).take(5).collect();
    Err(format!("O FPC não compilou o plugin:\n{}", errors.join("\n")))
}

fn run(
    file: &Path,
    program: &str,
    events: Receiver<String>,
    process: &Mutex<Process>,
    sender: &SyncSender<FromPlugin>,
    wake: &Wake,
) -> Result<(), String> {
    let folder = file.parent().unwrap_or(Path::new(""));
    let exe = build(folder, Path::new(program))?;
    let (mut input, output) = {
        let mut process = process.lock().map_err(|e| e.to_string())?;
        if process.closed {
            return Ok(()); // removido durante a compilação
        }
        let mut child = Command::new(&exe)
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Não foi possível abrir o plugin: {e}"))?;
        let pipes = child.stdin.take().zip(child.stdout.take());
        process.child = Some(child);
        pipes.ok_or("O plugin abriu sem entrada e saída.")?
    };
    thread::spawn(move || {
        while let Ok(event) = events.recv() {
            if input.write_all(event.as_bytes()).and_then(|()| input.write_all(b"\n")).is_err() {
                break;
            }
        }
    });
    let _ = sender.send(FromPlugin::Started);
    wake();

    let mut output = BufReader::new(output);
    loop {
        let mut line = Vec::new();
        let count = output.by_ref().take(MAX_LINE).read_until(b'\n', &mut line);
        if count.map_err(|e| e.to_string())? == 0 {
            return Ok(());
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        let request = serde_json::from_slice(&line)
            .map_err(|e| format!("O plugin mandou algo que a IDE não entende: {e}"))?;
        if sender.send(FromPlugin::Request(request)).is_err() {
            return Ok(());
        }
        wake();
    }
}
