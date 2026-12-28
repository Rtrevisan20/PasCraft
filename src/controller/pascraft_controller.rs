//! Controller: liga as ações da janela ao formulário e ao processo de design.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::pascraft_host::{Host, HostEvent, Reply};
use super::pascraft_host_build::lazarus_dir;
use crate::model::pascraft_design::Design;
use crate::model::pascraft_files;

/// Depois disso a IDE oferece reiniciar o designer.
const SLOW_REPLY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    New,
    Open(PathBuf),
    Save(PathBuf),
    Restart,
    Select(String),
    Add { class: String, parent: String, left: i32, top: i32 },
    Move { name: String, left: i32, top: i32 },
    SetProperty { name: String, prop: String, value: String },
    Delete(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum HostStatus {
    /// Compilando ou abrindo.
    Starting,
    Ready,
    Stopped(String),
}

struct Pending {
    id: u64,
    sent: Instant,
    /// Arquivo que passa a ser o atual se o comando der certo (abrir ou novo).
    opens: Option<Option<PathBuf>>,
}

pub struct PasCraftController {
    pub design: Design,
    /// Imagem do formulário em BGRA e um número que muda quando ela muda.
    pub image: Vec<u8>,
    pub image_version: u64,
    pub status: HostStatus,
    pub message: String,
    pub file: Option<PathBuf>,
    pub modified: bool,
    /// Última versão do formulário. Com ela o designer volta depois de uma queda.
    lfm: String,
    host: Host,
    pending: Vec<Pending>,
    next_id: u64,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl PasCraftController {
    pub fn new(wake: impl Fn() + Send + Sync + 'static, file: Option<PathBuf>) -> Self {
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let mut controller = Self {
            design: Design::default(),
            image: Vec::new(),
            image_version: 0,
            status: HostStatus::Starting,
            message: String::new(),
            file: None,
            modified: false,
            lfm: String::new(),
            host: Self::start_host(&wake),
            pending: Vec::new(),
            next_id: 0,
            wake,
        };
        match file {
            Some(path) => controller.run(Action::Open(path)),
            None => controller.run(Action::New),
        }
        controller
    }

    fn start_host(wake: &Arc<dyn Fn() + Send + Sync>) -> Host {
        let wake = wake.clone();
        Host::start(lazarus_dir(), move || wake())
    }

    pub fn lfm(&self) -> &str {
        &self.lfm
    }

    pub fn host_pid(&self) -> Option<u32> {
        self.host.pid()
    }

    pub fn busy(&self) -> bool {
        !self.pending.is_empty()
    }

    /// O processo está aberto, mas não responde.
    pub fn stuck(&self) -> bool {
        self.status == HostStatus::Ready
            && self.pending.first().is_some_and(|p| p.sent.elapsed() > SLOW_REPLY)
    }

    fn send(&mut self, mut command: Value, opens: Option<Option<PathBuf>>) {
        self.next_id += 1;
        command["id"] = self.next_id.into();
        self.pending.push(Pending { id: self.next_id, sent: Instant::now(), opens });
        self.host.send(command.to_string());
    }

    pub fn run(&mut self, action: Action) {
        self.message.clear();
        let selected = self.design.selected.clone();
        match action {
            Action::New => self.send(json!({"cmd": "new"}), Some(None)),
            Action::Open(path) => match pascraft_files::read_lfm(&path) {
                Ok(lfm) => self.send(json!({"cmd": "load", "lfm": lfm}), Some(Some(path))),
                Err(error) => {
                    self.message = format!("Não foi possível abrir {}: {error}", path.display());
                    if self.design.form.is_empty() {
                        self.send(json!({"cmd": "new"}), Some(None));
                    }
                }
            },
            Action::Save(path) => self.save(&path),
            Action::Restart => self.restart(),
            Action::Select(name) => {
                self.send(json!({"cmd": "select", "name": name, "selected": name}), None);
            }
            Action::Add { class, parent, left, top } => self.send(
                json!({"cmd": "add", "class": class, "parent": parent, "left": left, "top": top}),
                None,
            ),
            Action::Move { name, left, top } => self.send(
                json!({"cmd": "move", "name": name, "left": left, "top": top, "selected": name}),
                None,
            ),
            Action::SetProperty { name, prop, value } => self.send(
                json!({"cmd": "set", "name": name, "prop": prop, "value": value,
                       "selected": selected}),
                None,
            ),
            Action::Delete(name) => self.send(json!({"cmd": "delete", "name": name}), None),
        }
    }

    fn restart(&mut self) {
        self.pending.clear();
        self.status = HostStatus::Starting;
        self.host = Self::start_host(&self.wake);
        if self.lfm.is_empty() {
            self.send(json!({"cmd": "new"}), Some(None));
        } else {
            self.send(json!({"cmd": "load", "lfm": self.lfm}), None);
        }
    }

    fn save(&mut self, path: &Path) {
        if self.busy() {
            // A cópia que temos pode estar uma mudança atrás
            self.message = "Aguarde o designer terminar e salve de novo.".into();
            return;
        }
        let unit = path.file_stem().unwrap_or_default().to_string_lossy();
        if !pascraft_files::is_pascal_identifier(&unit) {
            self.message = format!("\"{unit}\" não serve como nome de unit em Pascal.");
            return;
        }
        let result = pascraft_files::write_lfm(path, &self.lfm)
            .and_then(|()| pascraft_files::create_unit_if_missing(path, &self.design));
        self.message = match result {
            Ok(created) => {
                self.file = Some(path.to_path_buf());
                self.modified = false;
                let extra = if created { " e a unit .pas" } else { "" };
                format!("Salvo: {}{extra}", path.display())
            }
            Err(error) => format!("Não foi possível salvar {}: {error}", path.display()),
        };
    }

    /// Recolhe o que o processo respondeu. Chamado a cada quadro.
    pub fn poll(&mut self) {
        while let Ok(event) = self.host.events.try_recv() {
            match event {
                HostEvent::Reply(reply) => self.apply(*reply),
                HostEvent::Stopped(reason) => {
                    self.pending.clear();
                    self.status = HostStatus::Stopped(reason);
                }
            }
        }
    }

    fn apply(&mut self, reply: Reply) {
        self.status = HostStatus::Ready;
        let Some(index) = self.pending.iter().position(|p| p.id == reply.id) else {
            return;
        };
        let pending = self.pending.remove(index);
        if let Some(error) = reply.error {
            self.message = error;
            if self.design.form.is_empty() && self.pending.is_empty() {
                self.send(json!({"cmd": "new"}), Some(None));
            }
            return;
        }
        if let Some(warning) = reply.warning {
            self.message = warning;
        }
        if let Some(lfm) = reply.lfm {
            if let Some(file) = pending.opens {
                self.file = file;
                self.modified = false;
            } else if lfm != self.lfm {
                self.modified = true;
            }
            self.lfm = lfm;
        }
        if let Some(form) = reply.form {
            self.design = Design {
                form,
                form_class: reply.form_class,
                caption: reply.caption,
                width: reply.width,
                height: reply.height,
                components: reply.components,
                selected: reply.selected,
                props: reply.props,
            };
            self.image = reply.image;
            self.image_version += 1;
        }
    }
}
