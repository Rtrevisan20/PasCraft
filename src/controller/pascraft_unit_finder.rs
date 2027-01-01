//! Controller: mantém em segundo plano o índice de tudo o que as units oferecem.
//!
//! Ler o FPC e a LCL inteiros pode levar muitos segundos com o computador recém-ligado. Por isso o
//! que foi lido fica guardado, e só o que mudou é lido de novo.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use super::pascraft_assistant::Setup;
use super::pascraft_designer::Wake;
use crate::model::pascraft_folders::belongs;
use crate::model::pascraft_files::read_text;
use crate::model::pascraft_library::{Library, Overlay};
use crate::model::pascraft_project::Project;
use crate::model::pascraft_unit_index::{Origin, Stamp, UnitIndex, UnitNames, read_cache, write_cache};

struct Job {
    setup: Setup,
    /// As units e a pasta do projeto, lidas sempre: um arquivo incluído pode ter mudado.
    project: Vec<PathBuf>,
    overlays: Vec<Overlay>,
}

/// Quantas units já foram lidas, e o total.
#[derive(Default)]
struct Progress {
    done: AtomicUsize,
    total: AtomicUsize,
    /// A pessoa está esperando: usa mais o computador.
    hurry: AtomicBool,
}

/// O índice, e se ele já está completo.
type Answer = (UnitIndex, bool);
type Units = HashMap<PathBuf, Arc<UnitNames>>;

pub struct PasCraftUnitFinder {
    folder: PathBuf,
    lazarus: PathBuf,
    wake: Wake,
    worker: Option<(Sender<Job>, Receiver<Answer>)>,
    progress: Arc<Progress>,
    pending: usize,
    index: Arc<UnitIndex>,
}

impl PasCraftUnitFinder {
    /// `config`: onde o índice fica guardado.
    pub fn new(config: &Path, lazarus: PathBuf, wake: Wake) -> Self {
        Self {
            folder: config.join("index"),
            lazarus,
            wake,
            worker: None,
            progress: Arc::default(),
            pending: 0,
            index: Arc::default(),
        }
    }

    pub fn lazarus_changed(&mut self, lazarus: PathBuf) {
        self.lazarus = lazarus;
        (self.worker, self.pending, self.progress) = (None, 0, Arc::default());
        self.index = Arc::default();
    }

    /// Atualiza o índice. `hurry`: a janela está aberta; sem isso, vai devagar.
    pub fn refresh(&mut self, path: &Path, project: Option<&Project>, overlays: Vec<Overlay>, hurry: bool) {
        self.progress.hurry.store(hurry, Ordering::Relaxed);
        let mut own = vec![path.to_owned()];
        if let Some(project) = project {
            own.extend(project.units.iter().cloned());
            own.push(project.folder().to_owned());
        }
        let job = Job { setup: Setup::new(path, project), project: own, overlays };
        let (folder, lazarus, wake) = (&self.folder, &self.lazarus, &self.wake);
        let progress = &self.progress;
        let (sender, _) = self.worker.get_or_insert_with(|| {
            let (sender, jobs) = mpsc::channel();
            let (answers, receiver) = mpsc::channel();
            let (folder, lazarus) = (folder.clone(), lazarus.clone());
            let (wake, progress) = (wake.clone(), progress.clone());
            thread::spawn(move || work(&folder, &lazarus, &jobs, &answers, &wake, &progress));
            (sender, receiver)
        });
        if sender.send(job).is_ok() {
            self.pending += 1;
        }
    }

    /// Recebe o que ficou pronto. Verdadeiro se o índice mudou.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        loop {
            let Some((_, receiver)) = &self.worker else { return changed };
            match receiver.try_recv() {
                Ok((index, done)) => {
                    self.index = Arc::new(index);
                    self.pending -= usize::from(done);
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => return changed,
                Err(mpsc::TryRecvError::Disconnected) => (self.worker, self.pending) = (None, 0),
            }
        }
    }

    pub fn busy(&self) -> bool {
        self.pending > 0
    }

    pub fn progress(&self) -> (usize, usize) {
        (self.progress.done.load(Ordering::Relaxed), self.progress.total.load(Ordering::Relaxed))
    }

    pub fn index(&self) -> Arc<UnitIndex> {
        self.index.clone()
    }
}

fn stamp(path: &Path) -> Option<Stamp> {
    let data = std::fs::metadata(path).ok()?;
    let time = data.modified().ok()?.duration_since(UNIX_EPOCH).unwrap_or_default();
    Some((time.as_nanos() as u64, data.len()))
}

fn work(
    folder: &Path,
    lazarus: &Path,
    jobs: &Receiver<Job>,
    answers: &Sender<Answer>,
    wake: &Wake,
    progress: &Progress,
) {
    let mut known: Option<(String, Units)> = None;
    while let Ok(job) = jobs.recv() {
        let library = job.setup.library(lazarus);
        // O que muda o resultado da leitura
        let key = format!("{} {}", job.setup.platform_name(), library.defines().join(","));
        let file = folder.join(format!("units-{}.txt", job.setup.platform_name()));
        if known.as_ref().is_none_or(|(old, _)| *old != key) {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            known = Some((key.clone(), read_cache(&key, &text)));
        }
        let Some((_, units)) = &mut known else { continue };
        let own = |path: &Path| job.project.iter().any(|p| p == path || path.parent() == Some(p));
        let (mine, others): (Vec<&PathBuf>, Vec<&PathBuf>) = library.sources().partition(|path| own(path));
        progress.done.store(0, Ordering::Relaxed);
        progress.total.store(mine.len() + others.len(), Ordering::Relaxed);
        let read_mine = read_all(&library, &mine, &Units::new(), &job.overlays, progress, wake);
        let source = library.fpc_source().to_owned();
        let index = |others: &Units| {
            let origin = |path: &Path| match path {
                path if path.starts_with(&source) => Origin::Fpc,
                path if belongs(path, lazarus) => Origin::Lazarus,
                _ => Origin::Library,
            };
            let project = read_mine.values().map(|unit| (unit, Origin::Project));
            UnitIndex::new(project.chain(others.values().map(|unit| (unit, origin(&unit.path)))))
        };
        // Com muito por ler, o que já se sabe serve enquanto isso
        let old: Units = others.iter().filter_map(|p| units.get(*p).map(|u| ((*p).clone(), u.clone()))).collect();
        if others.len() > old.len() + 50 {
            if answers.send((index(&old), false)).is_err() {
                return;
            }
            wake();
        }
        let read = read_all(&library, &others, units, &[], progress, wake);
        let changed = read != old;
        let answer = index(&read);
        // As de outro projeto continuam guardadas, enquanto o arquivo existir
        units.extend(read);
        if answers.send((answer, true)).is_err() {
            return;
        }
        wake();
        if changed {
            units.retain(|path, _| path.is_file());
            // Se não der para guardar, só fica mais lento na próxima vez
            let _ = save(&file, &write_cache(&key, units.values()));
        }
    }
}

/// Outra janela da IDE pode gravar ao mesmo tempo: cada uma troca o arquivo inteiro.
fn save(file: &Path, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new("")))?;
    let new = file.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&new, text)?;
    std::fs::rename(&new, file).inspect_err(|_| {
        let _ = std::fs::remove_file(&new);
    })
}

/// Lê em várias threads. O que não mudou vem de `known`.
fn read_all(
    library: &Library,
    paths: &[&PathBuf],
    known: &Units,
    overlays: &[Overlay],
    progress: &Progress,
    wake: &Wake,
) -> Units {
    let next = AtomicUsize::new(0);
    let result = Mutex::new(Units::with_capacity(paths.len()));
    let read = |path: &Path| -> Option<Arc<UnitNames>> {
        let overlay = overlays.iter().find(|o| o.path == path);
        let stamp = stamp(path).or(overlay.map(|_| (0, 0)))?;
        if let Some(old) = known.get(path).filter(|old| old.stamp == stamp) {
            return Some(old.clone());
        }
        let text = match overlay {
            Some(overlay) => overlay.text.clone(),
            None => read_text(path).ok()?.into(),
        };
        // Um código que o analisador não previu só fica fora do índice
        let unit = catch_unwind(AssertUnwindSafe(|| library.parse(path, &text, true).0)).unwrap_or_default();
        Some(Arc::new(UnitNames::new(path, stamp, &unit)))
    };
    let threads = thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 8));
    thread::scope(|scope| {
        for number in 0..threads {
            let (next, result, read) = (&next, &result, &read);
            scope.spawn(move || {
                let mut own = Vec::new();
                loop {
                    // Sem ninguém esperando, só duas threads trabalham
                    while number > 1 && !progress.hurry.load(Ordering::Relaxed) {
                        if next.load(Ordering::Relaxed) >= paths.len() {
                            break;
                        }
                        thread::sleep(Duration::from_millis(20));
                    }
                    let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                    own.extend(read(path).map(|unit| ((*path).clone(), unit)));
                    if progress.done.fetch_add(1, Ordering::Relaxed) % 200 == 199 {
                        wake();
                    }
                }
                result.lock().unwrap_or_else(|e| e.into_inner()).extend(own);
            });
        }
    });
    result.into_inner().unwrap_or_else(|e| e.into_inner())
}
