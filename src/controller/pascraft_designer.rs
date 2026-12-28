//! Controller: liga as ações do designer aos formulários abertos e ao processo de design.
//!
//! O processo mostra um formulário por vez. Os outros ficam guardados aqui como texto.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::pascraft_host::{Host, HostEvent, Reply};
use super::pascraft_host_build::lazarus_dir;
use crate::model::pascraft_design::{Component, Design};

pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Depois disso a IDE oferece reiniciar o designer.
const SLOW_REPLY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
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

#[derive(Debug, Default)]
pub struct Form {
    pub lfm: String,
    pub modified: bool,
    components: Vec<Component>,
}

/// Componentes que entraram, saíram ou mudaram de nome: o .pas precisa acompanhar.
#[derive(Debug)]
pub struct FormChange {
    pub form: u64,
    pub class: String,
    pub old: Vec<Component>,
    pub new: Vec<Component>,
}

struct Pending {
    id: u64,
    sent: Instant,
    form: u64,
    load: bool,
}

pub struct PasCraftDesigner {
    pub design: Design,
    /// Imagem do formulário em BGRA e um número que muda quando ela muda.
    pub image: Vec<u8>,
    pub image_version: u64,
    pub status: HostStatus,
    pub message: String,
    /// Por que o formulário atual não pôde ser aberto.
    pub load_error: Option<String>,
    pub changes: Vec<FormChange>,
    forms: HashMap<u64, Form>,
    /// O formulário na tela e o que o processo tem aberto.
    current: Option<u64>,
    loaded: Option<u64>,
    host: Host,
    pending: Vec<Pending>,
    next_id: u64,
    wake: Wake,
}

impl PasCraftDesigner {
    pub fn new(wake: Wake) -> Self {
        Self {
            design: Design::default(),
            image: Vec::new(),
            image_version: 0,
            status: HostStatus::Starting,
            message: String::new(),
            load_error: None,
            changes: Vec::new(),
            forms: HashMap::new(),
            current: None,
            loaded: None,
            host: Self::start_host(&wake),
            pending: Vec::new(),
            next_id: 0,
            wake,
        }
    }

    fn start_host(wake: &Wake) -> Host {
        let wake = wake.clone();
        Host::start(lazarus_dir(), move || wake())
    }

    pub fn open(&mut self, id: u64, lfm: String) {
        self.forms.insert(id, Form { lfm, ..Default::default() });
    }

    pub fn close(&mut self, id: u64) {
        self.forms.remove(&id);
        if self.current == Some(id) {
            self.current = None;
            self.clear();
        }
    }

    pub fn form(&self, id: u64) -> Option<&Form> {
        self.forms.get(&id)
    }

    pub fn mark_saved(&mut self, id: u64) {
        if let Some(form) = self.forms.get_mut(&id) {
            form.modified = false;
        }
    }

    fn clear(&mut self) {
        self.design = Design::default();
        self.image = Vec::new();
        self.image_version += 1;
        self.load_error = None;
    }

    /// Põe um formulário na tela.
    pub fn show(&mut self, id: u64) {
        if self.current != Some(id) {
            self.current = Some(id);
            self.clear();
            self.load();
        }
    }

    fn load(&mut self) {
        let Some(id) = self.current else { return };
        let Some(form) = self.forms.get(&id) else { return };
        let command = json!({"cmd": "load", "lfm": form.lfm});
        self.send(command, true);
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

    fn send(&mut self, mut command: Value, load: bool) {
        let Some(form) = self.current else { return };
        self.next_id += 1;
        command["id"] = self.next_id.into();
        self.pending.push(Pending { id: self.next_id, sent: Instant::now(), form, load });
        self.host.send(command.to_string());
    }

    pub fn run(&mut self, action: Action) {
        self.message.clear();
        if action == Action::Restart {
            self.pending.clear();
            self.loaded = None;
            self.status = HostStatus::Starting;
            self.host = Self::start_host(&self.wake);
            self.load();
            return;
        }
        // Uma mudança não pode cair no formulário anterior enquanto o novo carrega
        if self.loaded.is_none() || self.loaded != self.current {
            return;
        }
        let selected = self.design.selected.clone();
        let command = match action {
            Action::Restart => return,
            Action::Select(name) => json!({"cmd": "select", "name": name, "selected": name}),
            Action::Add { class, parent, left, top } => {
                json!({"cmd": "add", "class": class, "parent": parent, "left": left, "top": top})
            }
            Action::Move { name, left, top } => {
                json!({"cmd": "move", "name": name, "left": left, "top": top, "selected": name})
            }
            Action::SetProperty { name, prop, value } => {
                json!({"cmd": "set", "name": name, "prop": prop, "value": value,
                       "selected": selected})
            }
            Action::Delete(name) => json!({"cmd": "delete", "name": name}),
        };
        self.send(command, false);
    }

    /// Recolhe o que o processo respondeu. Chamado a cada quadro.
    pub fn poll(&mut self) {
        while let Ok(event) = self.host.events.try_recv() {
            match event {
                HostEvent::Reply(reply) => self.apply(*reply),
                HostEvent::Stopped(reason) => {
                    self.pending.clear();
                    self.loaded = None;
                    self.status = HostStatus::Stopped(reason);
                }
            }
        }
    }

    fn apply(&mut self, reply: Reply) {
        self.status = HostStatus::Ready;
        let Some(index) = self.pending.iter().position(|p| p.id == reply.id) else { return };
        let pending = self.pending.remove(index);
        let on_screen = self.current == Some(pending.form);
        if let Some(error) = reply.error {
            if pending.load && on_screen {
                self.load_error = Some(error);
            } else {
                self.message = error;
            }
            return;
        }
        if let Some(warning) = reply.warning {
            self.message = warning;
        }
        if pending.load {
            self.loaded = Some(pending.form);
        }
        if let (Some(form), Some(lfm)) = (self.forms.get_mut(&pending.form), reply.lfm) {
            if !pending.load {
                form.modified |= lfm != form.lfm;
                let same = form.components.len() == reply.components.len()
                    && form
                        .components
                        .iter()
                        .zip(&reply.components)
                        .all(|(a, b)| (&a.name, &a.class) == (&b.name, &b.class));
                if !same {
                    self.changes.push(FormChange {
                        form: pending.form,
                        class: reply.form_class.clone(),
                        old: form.components.clone(),
                        new: reply.components.clone(),
                    });
                }
            }
            form.lfm = lfm;
            form.components = reply.components.clone();
        }
        if let Some(form) = reply.form.filter(|_| on_screen) {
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
