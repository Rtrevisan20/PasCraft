//! Controller: responde às perguntas do editor em outra thread, para a janela não esperar.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

use super::pascraft_designer::Wake;
use super::pascraft_host_build::find_fpc;
use crate::model::pascraft_build_modes::Platform;
use crate::model::pascraft_lexer::ONLY_32;
use crate::model::pascraft_analysis::{Analysis, Completion, Target};
use crate::model::pascraft_library::{Library, Overlay};
use crate::model::pascraft_name_info::NameInfo;
use crate::model::pascraft_packages::{PackageFinder, libraries};
use crate::model::pascraft_project::Project;
use crate::model::pascraft_text::Pos;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Question {
    /// Só lê as units, para a próxima pergunta ser rápida.
    WarmUp,
    Complete,
    Declaration,
    /// Da declaração para o corpo da rotina, ou o contrário.
    Counterpart,
    /// O que um `{$IFDEF}` deixa fora do programa.
    Inactive,
    /// O que é o nome em que o mouse parou, nesta revisão do texto.
    Info(u64),
}

pub struct Request {
    pub document: u64,
    pub path: PathBuf,
    pub text: String,
    pub cursor: Pos,
    pub question: Question,
    pub project: Option<Project>,
    pub overlays: Vec<Overlay>,
}

/// A resposta de `Question::Info`, com o que foi perguntado.
#[derive(Debug, Clone)]
pub struct FoundInfo {
    pub document: u64,
    pub revision: u64,
    pub at: Pos,
    pub info: Option<NameInfo>,
}

pub enum Answer {
    Nothing,
    Completion { document: u64, completion: Completion },
    Target(Result<Target, String>),
    Inactive { document: u64, parts: Vec<(Pos, Pos)> },
    Info(FoundInfo),
}

pub struct PasCraftAssistant {
    lazarus: PathBuf,
    wake: Wake,
    worker: Option<(Sender<Request>, Receiver<Answer>)>,
    pending: usize,
}

impl PasCraftAssistant {
    pub fn new(lazarus: PathBuf, wake: Wake) -> Self {
        Self { lazarus, wake, worker: None, pending: 0 }
    }

    pub fn busy(&self) -> bool {
        self.pending > 0
    }

    pub fn ask(&mut self, request: Request) {
        let (lazarus, wake) = (&self.lazarus, &self.wake);
        let (sender, _) = self.worker.get_or_insert_with(|| {
            let (sender, requests) = mpsc::channel();
            let (answers, receiver) = mpsc::channel();
            let (lazarus, wake) = (lazarus.clone(), wake.clone());
            thread::spawn(move || work(&lazarus, &requests, &answers, &wake));
            (sender, receiver)
        });
        if sender.send(request).is_ok() {
            self.pending += 1;
        }
    }

    pub fn poll(&mut self) -> Option<Answer> {
        match self.worker.as_ref()?.1.try_recv() {
            Ok(answer) => {
                self.pending = self.pending.saturating_sub(1);
                Some(answer)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.worker = None;
                self.pending = 0;
                None
            }
        }
    }
}

/// O que muda as pastas onde o código é procurado.
#[derive(PartialEq)]
pub(super) struct Setup {
    folders: Vec<PathBuf>,
    /// As units do projeto: uma nova pode ter o nome de outra do FPC.
    files: Vec<PathBuf>,
    packages: Vec<(String, Option<PathBuf>)>,
    defines: Vec<String>,
    platform: Platform,
}

impl Setup {
    pub(super) fn new(path: &Path, project: Option<&Project>) -> Self {
        let mut folders = vec![path.parent().unwrap_or(Path::new("")).to_owned()];
        let (mut files, mut packages, mut defines) = (Vec::new(), Vec::new(), Vec::new());
        let mut platform = Platform::default();
        if let Some(project) = project {
            folders.insert(0, project.folder().to_owned());
            folders.extend(project.units.iter().filter_map(|u| Some(u.parent()?.to_owned())));
            folders.extend(project.unit_paths.iter().chain(&project.include_paths).cloned());
            platform = project.platform;
            files.clone_from(&project.units);
            packages.clone_from(&project.packages);
            let options = project.options.iter();
            defines = options.filter_map(|o| o.strip_prefix("-d")).map(str::to_owned).collect();
        }
        let mut unique = Vec::new();
        for folder in folders {
            if !unique.contains(&folder) {
                unique.push(folder);
            }
        }
        Self { folders: unique, files, packages, defines, platform }
    }

    pub(super) fn platform_name(&self) -> &'static str {
        self.platform.folder()
    }

    pub(super) fn library(&self, lazarus: &Path) -> Library {
        // As da IDE servem a qualquer projeto: completar e o Ctrl+clique já as acham
        let mut packages = self.packages.clone();
        packages.extend(libraries());
        let packages = PackageFinder::for_user(lazarus).for_platform(self.platform).resolve(&packages);
        let mut folders = self.folders.clone();
        folders.extend(packages.sources);
        let mut defines = self.defines.clone();
        if self.platform.is_linux() {
            defines.push("linux".into());
        }
        if self.platform.is_32() {
            defines.extend(ONLY_32.iter().map(|d| (*d).to_owned()));
        }
        if packages.uses_lcl {
            defines.push("LCL".into());
        }
        // A pasta do compilador em uso: fpc/versão, com bin e source dentro
        let fpc = find_fpc(lazarus).ok().and_then(|bin| Some(bin.parent()?.parent()?.to_owned()));
        let fpc = fpc.unwrap_or_default();
        let version = fpc.file_name().unwrap_or_default().to_string_lossy();
        defines.push(format!("VER{}", version.replace('.', "_")));
        Library::new(&folders, &fpc.join("source"), defines)
    }
}

fn work(lazarus: &Path, requests: &Receiver<Request>, answers: &Sender<Answer>, wake: &Wake) {
    let mut current: Option<(Setup, Library)> = None;
    while let Ok(request) = requests.recv() {
        let setup = Setup::new(&request.path, request.project.as_ref());
        if current.as_ref().is_none_or(|(old, _)| *old != setup) {
            let library = setup.library(lazarus);
            current = Some((setup, library));
        }
        let Some((_, library)) = &mut current else { continue };
        // Um código que o analisador não previu não pode derrubar a IDE
        let answer = catch_unwind(AssertUnwindSafe(|| answer(library, &request)));
        let answer = answer.unwrap_or_else(|_| {
            current = None;
            match request.question {
                Question::WarmUp | Question::Complete | Question::Inactive | Question::Info(_) => Answer::Nothing,
                _ => Answer::Target(Err("Não foi possível analisar este código.".into())),
            }
        });
        if answers.send(answer).is_err() {
            return;
        }
        wake();
    }
}

fn answer(library: &mut Library, request: &Request) -> Answer {
    library.start(request.overlays.clone());
    if request.question == Question::Inactive {
        let parts = library.inactive(&request.path, &request.text);
        return Answer::Inactive { document: request.document, parts };
    }
    let mut analysis = Analysis::new(library, &request.path, &request.text);
    match request.question {
        Question::WarmUp | Question::Inactive => {
            analysis.warm_up();
            Answer::Nothing
        }
        Question::Complete => Answer::Completion {
            document: request.document,
            completion: analysis.complete(request.cursor),
        },
        Question::Declaration => Answer::Target(analysis.declaration(request.cursor)),
        Question::Counterpart => Answer::Target(analysis.counterpart(request.cursor)),
        Question::Info(revision) => Answer::Info(FoundInfo {
            document: request.document,
            revision,
            at: request.cursor,
            info: analysis.info(request.cursor),
        }),
    }
}
