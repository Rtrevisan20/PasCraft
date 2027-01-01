//! Controller: compila o arquivo aberto em segundo plano, para mostrar os erros enquanto a pessoa
//! digita. Trabalha em uma pasta temporária: nada do projeto é gravado.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::pascraft_build::{Build, BuildEvent};
use super::pascraft_designer::Wake;
use crate::model::pascraft_files::write_text;
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_unused::named_in;
use crate::model::pascraft_project::Project;
use crate::model::pascraft_resource::project_resource;

/// Um arquivo como está na tela.
pub struct OpenFile {
    pub path: PathBuf,
    pub text: String,
    pub lfm: Option<String>,
}

pub struct PasCraftCheck {
    lazarus: PathBuf,
    wake: Wake,
    folder: Option<PathBuf>,
    running: Option<Running>,
}

struct Running {
    build: Build,
    document: u64,
    revision: u64,
    /// Cópia e original.
    copies: Vec<(PathBuf, PathBuf)>,
    messages: Vec<Message>,
}

pub struct Checked {
    pub document: u64,
    pub revision: u64,
    pub messages: Vec<Message>,
}

/// Apaga o que o FPC gerou para uma unit. O código não é tocado.
pub fn remove_compiled(folder: &Path, unit: &str) {
    for extension in ["ppu", "o", "or", "obj", "rst", "rsj", "lfm", "res"] {
        let _ = std::fs::remove_file(folder.join(format!("{unit}.{extension}")));
    }
}

/// O FPC que acabou de ser cancelado pode levar um instante para soltar os arquivos.
fn insist(action: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    for _ in 0..10 {
        match action() {
            // Acesso negado, ou em uso por outro programa
            Err(error) if matches!(error.raw_os_error(), Some(5 | 32)) => {}
            result => return result,
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    action()
}

fn write_if_changed(path: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::read(path).is_ok_and(|old| old == text.as_bytes()) {
        return Ok(());
    }
    write_text(path, text)
}

impl PasCraftCheck {
    pub fn new(lazarus: PathBuf, wake: Wake) -> Self {
        Self { lazarus, wake, folder: None, running: None }
    }

    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    pub fn cancel(&mut self) {
        self.running = None;
    }

    /// Esquece uma unit que foi compilada aqui: o FPC a usaria mesmo sem o código.
    pub fn forget(&mut self, unit: &str) {
        self.cancel();
        if let Some(folder) = &self.folder {
            remove_compiled(&folder.join("units"), unit);
        }
    }

    /// `main`: o arquivo a verificar. `others`: os outros que têm mudanças não salvas.
    pub fn start(
        &mut self,
        document: u64,
        revision: u64,
        project: &Project,
        main: OpenFile,
        others: Vec<OpenFile>,
    ) -> std::io::Result<()> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        self.cancel(); // antes de mexer nos arquivos que ele lê
        let folder = self.folder.get_or_insert_with(|| {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            std::env::temp_dir().join(format!("pascraft-check-{}-{number}", std::process::id()))
        });
        let (sources, units) = (folder.join("src"), folder.join("units"));
        std::fs::create_dir_all(&sources)?;
        std::fs::create_dir_all(&units)?;

        let name = |path: &Path| path.file_name().unwrap_or_default().to_owned();
        let main_path = main.path.clone();
        let mut copies = Vec::new();
        let mut keep = Vec::new();
        for file in std::iter::once(main).chain(others) {
            let copy = sources.join(name(&file.path));
            insist(|| write_if_changed(&copy, &file.text))?;
            if let Some(lfm) = &file.lfm {
                let form = copy.with_extension("lfm");
                insist(|| write_if_changed(&form, lfm))?;
                keep.push(form);
            }
            let resource = copy.with_extension("res");
            if !resource.exists() {
                insist(|| std::fs::write(&resource, project_resource(true)))?;
            }
            keep.extend([copy.clone(), resource]);
            copies.push((copy, file.path));
        }
        // Cópias de arquivos já salvos esconderiam os do projeto
        for entry in std::fs::read_dir(&sources)?.flatten() {
            if !keep.contains(&entry.path()) {
                insist(|| std::fs::remove_file(entry.path()))?;
            }
        }

        let original = main_path.parent().unwrap_or(Path::new("")).to_owned();
        let mut unit_paths = vec![original, project.folder().to_owned()];
        unit_paths.extend(project.units.iter().filter_map(|u| Some(u.parent()?.to_owned())));
        unit_paths.extend(project.unit_paths.iter().cloned());
        let mut unique: Vec<PathBuf> = Vec::new();
        for path in unit_paths {
            if !unique.contains(&path) {
                unique.push(path);
            }
        }
        let mut include_paths = unique.clone();
        include_paths.extend(project.include_paths.iter().cloned());
        let mut options = project.options.clone();
        for option in &mut options {
            // A pasta atual muda, e os caminhos do projeto não podem mudar com ela
            for prefix in ["-Fu", "-Fi", "-Fl", "-Fo"] {
                if let Some(path) = option.strip_prefix(prefix) {
                    *option = format!("{prefix}{}", project.folder().join(path).display());
                    break;
                }
            }
        }
        options.push("-Cn".into()); // sem juntar o executável
        let copy = Project {
            file: sources.join("check.lpi"),
            main: sources.join(name(&main_path)),
            units: Vec::new(),
            executable: units.join("check.exe"),
            unit_output: units,
            unit_paths: unique,
            include_paths,
            manifest: false,
            options,
            ..project.clone()
        };
        let wake = self.wake.clone();
        let build = Build::start(copy, self.lazarus.clone(), false, move || wake());
        self.running = Some(Running { build, document, revision, copies, messages: Vec::new() });
        Ok(())
    }

    pub fn poll(&mut self) -> Option<Checked> {
        let running = self.running.as_mut()?;
        while let Ok(event) = running.build.events.try_recv() {
            let mut message = match event {
                BuildEvent::Message(message) => message,
                BuildEvent::Step(_) => continue,
                BuildEvent::Finished { .. } => {
                    let Running { document, revision, messages, .. } = self.running.take()?;
                    return Some(Checked { document, revision, messages });
                }
            };
            // Recursos só importam na compilação de verdade, e o "Fatal" só conta os erros
            let noise = message.text.contains("resource file") || message.text.starts_with("Fatal: There");
            let severe = matches!(message.severity, Severity::Error | Severity::Warning)
                || named_in(&message.text).is_some();
            let Some(file) = message.file.take().filter(|_| severe && !noise) else { continue };
            let same = |copy: &Path| {
                copy.as_os_str().eq_ignore_ascii_case(file.as_os_str())
            };
            let original = running.copies.iter().find(|(copy, _)| same(copy));
            message.file = Some(original.map_or(file.clone(), |(_, path)| path.clone()));
            running.messages.push(message);
        }
        None
    }
}

impl Drop for PasCraftCheck {
    fn drop(&mut self) {
        self.cancel();
        if let Some(folder) = &self.folder {
            // O FPC pode levar um instante para soltar os arquivos depois de encerrado
            for _ in 0..10 {
                if std::fs::remove_dir_all(folder).is_ok() || !folder.exists() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        }
    }
}
