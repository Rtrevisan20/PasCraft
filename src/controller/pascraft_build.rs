//! Controller: compila e executa o projeto, sem parar a janela.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

use super::pascraft_client_libraries as client_libraries;
use super::pascraft_host_build::{CREATE_NO_WINDOW, find_fpc, fpc_command};
use super::pascraft_lazarus::can_build;
use crate::model::pascraft_build_modes::Platform;
use crate::model::pascraft_compile_progress::Step;
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_missing_password::missing_passwords;
use crate::model::pascraft_packages::{PackageFinder, copy_libraries};
use crate::model::pascraft_project_list::same_path;
use crate::model::pascraft_project::Project;
use crate::model::pascraft_resource::{self, project_resource};
use crate::model::pascraft_settings::Settings;
use crate::model::pascraft_unit_sync::has_resource;
use crate::model::pascraft_files::read_text;

pub const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub enum BuildEvent {
    Message(Message),
    Step(Step),
    Finished { success: bool },
}

pub struct Build {
    pub events: Receiver<BuildEvent>,
    child: Arc<Mutex<Option<Child>>>,
}

impl Build {
    /// `rebuild`: compila de novo também o que não mudou.
    pub fn start(project: Project, lazarus: PathBuf, rebuild: bool, wake: impl Fn() + Send + 'static) -> Self {
        let (sender, events) = mpsc::channel();
        let child = Arc::new(Mutex::new(None));
        let shared = child.clone();
        thread::spawn(move || {
            let send = |event| {
                let _ = sender.send(event);
                wake();
            };
            let success = compile(&project, &lazarus, rebuild, &shared, &send).unwrap_or_else(|error| {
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

/// A página de código do Windows e a do console, para `decode`.
const ANSI: u32 = 0;
const CONSOLE: u32 = 1;

/// Uma mensagem do FPC. Os caminhos com acento vêm na página do console; o resto pode vir na outra.
fn read_message(line: &[u8], folder: &Path) -> Option<Message> {
    let read = |page| Message::parse(&decode(line, page), folder);
    let found = |m: &Message| m.file.as_ref().is_some_and(|f| f.is_file());
    read(CONSOLE).filter(found).or_else(|| read(ANSI))
}

/// Uma dica sobre o código de um pacote, compilado junto com o projeto. Quem usa o pacote não tem o
/// que fazer com ela. Os erros e os avisos dele continuam.
fn is_package_hint(message: &Message, project: &Project, packages: &[PathBuf]) -> bool {
    let plain = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
    let Some(file) = message.file.as_deref().filter(|_| message.severity == Severity::Hint) else { return false };
    let folder = file.parent().map(plain);
    let file = plain(file);
    let ours = folder == Some(plain(project.folder())) || project.units.iter().any(|u| plain(u) == file);
    !ours && packages.iter().any(|p| folder.as_ref() == Some(&plain(p)))
}

/// O que o FPC começou a fazer. Um arquivo vem sem a pasta quando está na do projeto.
fn read_step(line: &[u8], folders: &[&Path]) -> Option<Step> {
    let find = |page| match Step::parse(&decode(line, page))? {
        Step::File { file, .. } => {
            let path = folders.iter().map(|f| f.join(&file)).find(|p| p.is_file());
            let lines = path.as_ref().and_then(|p| std::fs::read(p).ok());
            let lines = lines.map_or(0, |text| text.split(|b| *b == b'\n').count());
            Some(Step::File { file: path.unwrap_or_else(|| file.into()), lines })
        }
        Step::Line(line) => Some(Step::Line(line)),
        Step::Link => Some(Step::Link),
    };
    let found = |step: &Step| !matches!(step, Step::File { lines: 0, .. });
    find(CONSOLE).filter(found).or_else(|| find(ANSI))
}

/// A saída do FPC usa a página de código `page` quando não é UTF-8.
fn decode(bytes: &[u8], page: u32) -> String {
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
    let count = unsafe { MultiByteToWideChar(page, 0, bytes.as_ptr(), len, wide.as_mut_ptr(), len) };
    String::from_utf16_lossy(&wide[..usize::try_from(count).unwrap_or(0)])
}

fn compile(
    project: &Project,
    lazarus: &Path,
    rebuild: bool,
    shared: &Mutex<Option<Child>>,
    send: &dyn Fn(BuildEvent),
) -> Result<bool, String> {
    let bin = find_fpc(lazarus)?;
    can_build(lazarus, project.platform)?;
    let packages = PackageFinder::for_user(lazarus).for_platform(project.platform).resolve(&project.packages);
    for warning in &packages.warnings {
        send(BuildEvent::Message(Message::new(Severity::Warning, warning)));
    }
    for file in project.units.iter().map(|unit| unit.with_extension("lfm")) {
        for missing in read_text(&file).map(|text| missing_passwords(&text)).unwrap_or_default() {
            let mut message = Message::new(Severity::Warning, missing.text());
            (message.file, message.line, message.column) = (Some(file.clone()), missing.line, 1);
            send(BuildEvent::Message(message));
        }
    }

    let folder = |path: &Path| {
        std::fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))
    };
    folder(&project.unit_output)?;
    let target = project.executable.parent().unwrap_or(Path::new(""));
    folder(target)?;
    if project.is_lmx() {
        if project.platform != Platform::Win64 {
            return Err("O LMX só compila para 64 bits por enquanto. Troque a plataforma do projeto.".into());
        }
        if copy_libraries(&packages, target)? == 0 {
            return Err("Falta a libSkiaSharp.dll na pasta do LMX. Reinstale o PasCraft ou, no \
                        repositório, rode: sh componentes/LMX/baixar-skia.sh".into());
        }
    }
    create_resource(project)?;
    drop_stale_units(project);

    let mut command = fpc_command(&bin)?;
    command
        .current_dir(project.folder())
        .args(&project.options)
        .args(&packages.options)
        .args(match project.platform {
            Platform::Win32 => &["-Pi386", "-Twin32"][..],
            Platform::Win64 => &[],
        })
        // O i e o l dizem o arquivo e a linha em que ele está
        .arg("-vewnhbil")
        // "marked as inline is not inlined": só interessa a quem faz o compilador, e um Variant
        // no código gera uma a cada valor
        .arg("-vm6058")
        .arg(if project.graphical { "-WG" } else { "-WC" });
    if rebuild {
        command.arg("-B");
    }
    if packages.uses_lcl {
        command.args(["-dLCL", "-dLCLwin32"]);
    }
    let mut path = |option: &str, path: &Path| {
        command.arg(format!("{option}{}", path.display()));
    };
    for include in project.include_paths.iter().chain(&packages.include_paths) {
        path("-Fi", include);
    }
    // Sem barra no fim: o Windows leria \" como aspas dentro do argumento
    path("-Fu", project.folder());
    // O FPC usa a primeira em que achar: as do projeto ganham das que valem para todos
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

    let sources: Vec<&Path> = [project.folder()]
        .into_iter()
        .chain(project.unit_paths.iter().chain(&packages.unit_paths).map(|p| &**p))
        .collect();
    let mut output = BufReader::new(output);
    let mut line = Vec::new();
    while output.read_until(b'\n', &mut line).map_err(|e| e.to_string())? > 0 {
        if let Some(message) = read_message(&line, project.folder()) {
            if !is_package_hint(&message, project, &packages.sources) {
                send(BuildEvent::Message(message));
            }
        } else if let Some(step) = read_step(&line, &sources) {
            send(BuildEvent::Step(step));
        }
        line.clear();
    }
    let child = shared.lock().map_err(|e| e.to_string())?.take();
    let Some(mut child) = child else { return Ok(false) }; // cancelada
    let success = child.wait().map_err(|e| e.to_string())?.success();
    if success {
        for message in client_libraries::copy_beside(project, &client_libraries::folder()) {
            send(BuildEvent::Message(message));
        }
    }
    Ok(success)
}

/// Apaga o executável e o que o FPC gerou, na plataforma e no modo do projeto. Uma unit
/// compilada sem o código por perto fica: ninguém conseguiria gerá-la de novo.
pub fn clean(project: &Project) -> Result<usize, String> {
    let kind = |path: &Path| path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let name = |path: &Path| path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let folders = [project.folder()].into_iter().chain(project.unit_paths.iter().map(|p| &**p));
    let near = folders.flat_map(std::fs::read_dir).flatten().flatten().map(|e| e.path());
    let sources: HashSet<String> = near
        .filter(|p| matches!(kind(p).as_str(), "pas" | "pp" | "lpr" | "dpr"))
        .chain(project.units.iter().filter(|u| u.is_file()).cloned())
        .map(|p| name(&p))
        .collect();
    let compiled = std::fs::read_dir(&project.unit_output).into_iter().flatten().flatten().map(|e| e.path());
    let mut files: Vec<PathBuf> = compiled
        .filter(|p| matches!(kind(p).as_str(), "ppu" | "o" | "or" | "rsj" | "rst" | "compiled"))
        .filter(|p| sources.contains(&name(p)))
        .collect();
    if matches!(kind(&project.executable).as_str(), "exe" | "dll") {
        files.extend([project.executable.clone(), project.executable.with_extension("dbg")]);
    }
    let mut count = 0;
    for file in files.iter().filter(|f| f.is_file()) {
        std::fs::remove_file(file).map_err(|e| format!("{} não foi apagado: {e}", file.display()))?;
        count += 1;
    }
    Ok(count)
}

/// O FPC guarda a hora do código com precisão de 2 segundos: salvar logo depois de compilar
/// passaria despercebido, e o programa sairia com o código antigo. Apaga as units compiladas
/// que podem estar nessa situação. Ele também não nota que as opções mudaram: nesse caso, todas.
fn drop_stale_units(project: &Project) {
    let precision = Duration::from_secs(3);
    let stamp = project.unit_output.join("pascraft.opcoes");
    let options = format!("{} {}", project.platform.target(), project.options.join(" "));
    let changed = std::fs::read_to_string(&stamp).is_ok_and(|old| old != options);
    let _ = std::fs::write(&stamp, &options);
    let modified = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let name = |path: &Path| {
        path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
    };
    let mut sources: HashMap<String, SystemTime> = HashMap::new();
    let mut includes = SystemTime::UNIX_EPOCH;
    let folders = [project.folder()].into_iter().chain(project.unit_paths.iter().map(|p| &**p));
    let folders = folders.chain(project.include_paths.iter().map(|p| &**p));
    // O FPC deixa uma cópia do .lfm junto das units compiladas, sempre mais nova do que elas
    let folders = folders.filter(|p| !same_path(p, &project.unit_output));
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
            && (changed || includes.max(*source) + precision > compiled)
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Refaz o .res quando o .lpi ou o ícone mudou, como o Lazarus. Os recursos que a pessoa pôs
/// nele ficam.
fn create_resource(project: &Project) -> Result<(), String> {
    let res = project.main.with_extension("res");
    let source = std::fs::read(&project.main).unwrap_or_default();
    let name = project.main.file_stem().unwrap_or_default().to_string_lossy();
    if !has_resource(&String::from_utf8_lossy(&source), &name) {
        return Ok(());
    }
    let failed = |e: std::io::Error| format!("{}: {e}", res.display());
    let is_project = project.file.extension().is_some_and(|e| e.eq_ignore_ascii_case("lpi"));
    let lpi = is_project.then(|| read_text(&project.file).ok()).flatten();
    let Some(lpi) = lpi else {
        if res.exists() {
            return Ok(());
        }
        return std::fs::write(&res, project_resource(project.manifest)).map_err(failed);
    };
    let ico = project.main.with_extension("ico");
    let time = |path: &Path| path.metadata().and_then(|m| m.modified()).ok();
    if time(&res).is_some_and(|made| Some(made) > time(&project.file) && Some(made) > time(&ico)) {
        return Ok(());
    }
    let old = std::fs::read(&res).ok();
    let entries = match &old {
        // Um arquivo que não entendemos não é nosso para trocar
        Some(data) => match pascraft_resource::parse(data) {
            Some(entries) => entries,
            None => return Ok(()),
        },
        None => Vec::new(),
    };
    let settings = Settings::read(&lpi);
    let icon = std::fs::read(&ico).ok();
    let new = pascraft_resource::update(entries, &settings, &lpi, icon.as_deref());
    std::fs::write(&res, pascraft_resource::write(&new)).map_err(failed)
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
