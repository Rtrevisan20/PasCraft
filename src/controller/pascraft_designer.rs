//! Controller: liga as ações do designer aos formulários abertos e ao processo de design.
//!
//! O processo mostra um formulário por vez. Os outros ficam guardados aqui como texto.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::pascraft_host::{Host, HostEvent, Method, Reply};
use super::pascraft_lazarus::lazarus_dir;
use crate::model::pascraft_design::{Component, Design, NamedColor, PaletteItem, Placement};
use crate::model::pascraft_fields::NewField;
use crate::model::pascraft_lfm;
use crate::model::pascraft_packages::PackageRef;
use crate::model::pascraft_project::{DATABASE_PAGE, LMX_FORM};

pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Passos de desfazer guardados por formulário.
const MAX_HISTORY: usize = 200;

/// Depois disso a IDE oferece reiniciar o designer.
const SLOW_REPLY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Restart,
    /// Onde o nome é um só texto, vários vão separados por vírgulas.
    Select(String),
    Add { class: String, parent: String, left: i32, top: i32 },
    /// Move e, se houver tamanho, redimensiona. `gesture`: os passos de um mesmo arrasto
    /// viram um só no desfazer.
    Move { name: String, left: i32, top: i32, size: Option<(i32, i32)>, gesture: u64 },
    /// Muda o lugar de vários de uma vez.
    Place { items: Vec<Placement>, selected: String, gesture: u64 },
    /// Entre os irmãos: "first", "last", "up" ou "down".
    Reorder { name: String, step: &'static str },
    /// Põe um ou vários dentro de outro componente. Vazio: direto no formulário.
    Reparent { names: String, parent: String },
    /// Um item de uma coleção: "add", "delete", "up" ou "down".
    EditItem { name: String, prop: String, step: &'static str, index: usize },
    /// Campos novos em uma tabela.
    AddFields { table: String, items: Vec<NewField> },
    /// Componentes no texto do .lfm.
    Paste(String),
    /// O mesmo, dentro de um componente escolhido.
    PasteInto { parent: String, text: String },
    /// Liga um método a um evento e vai para o código. Vazio: o evento ou o nome usual.
    LinkEvent { name: String, prop: String, method: String },
    Undo,
    Redo,
    /// `gesture` como em Move; 0 é sempre um passo próprio.
    SetProperty { name: String, prop: String, value: String, gesture: u64 },
    /// Troca o nome de um componente e, no mesmo passo, o dos métodos que os eventos chamam.
    Rename { name: String, value: String, methods: Vec<(String, String)> },
    /// Um clique nas abas de um TPageControl, em um ponto da imagem.
    ShowPage { name: String, x: i32, y: i32 },
    Delete(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum HostStatus {
    /// Compilando ou abrindo.
    Starting,
    Ready,
    Stopped(String),
}

#[derive(Debug)]
pub struct Form {
    pub lfm: String,
    pub modified: bool,
    /// O .lfm dos formulários de origem, do primeiro ao pai deste, ou por que faltam.
    ancestors: Result<Vec<String>, String>,
    /// É um data module.
    pub module: bool,
    /// Os outros data modules do projeto: para cada um, os de onde ele herda e o .lfm dele.
    modules: Vec<Vec<String>>,
    components: Vec<Component>,
    /// Métodos que os eventos chamam. Vazio até o formulário ser aberto no designer.
    pub events: Vec<String>,
    /// O .lfm como está no disco, na forma em que o designer o grava.
    saved: Option<String>,
    undo: Vec<String>,
    redo: Vec<String>,
    /// Arrasto do último passo de desfazer.
    gesture: u64,
}

impl Form {
    fn new(lfm: String) -> Self {
        Self {
            lfm,
            modified: false,
            ancestors: Ok(Vec::new()),
            module: false,
            modules: Vec::new(),
            components: Vec::new(),
            events: Vec::new(),
            saved: None,
            undo: Vec::new(),
            redo: Vec::new(),
            gesture: 0,
        }
    }
}

/// Um método que precisa existir no código do formulário.
#[derive(Debug)]
pub struct MethodRequest {
    pub form: u64,
    pub class: String,
    pub method: Method,
}

/// Componentes que entraram, saíram ou mudaram de nome: o .pas precisa acompanhar.
#[derive(Debug)]
pub struct FormChange {
    pub form: u64,
    pub class: String,
    pub old: Vec<Component>,
    pub new: Vec<Component>,
    /// O texto do formulário, antes e depois.
    pub lfm: (String, String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Request {
    /// Abrir o formulário no processo.
    Load,
    Edit { gesture: u64 },
    /// Voltar ou avançar no histórico.
    Undo,
    Redo,
}

struct Pending {
    id: u64,
    sent: Instant,
    form: u64,
    request: Request,
}

pub struct PasCraftDesigner {
    pub design: Design,
    /// Só os que servem no projeto aberto.
    pub palette: Vec<PaletteItem>,
    /// As que o inspetor oferece pelo nome.
    pub colors: Vec<NamedColor>,
    /// O projeto é só do LMX.
    lmx: bool,
    /// Imagem do formulário em BGRA e um número que muda quando ela muda.
    pub image: Vec<u8>,
    pub image_version: u64,
    pub status: HostStatus,
    pub message: String,
    /// Por que o formulário atual não pôde ser aberto.
    pub load_error: Option<String>,
    pub changes: Vec<FormChange>,
    pub methods: Vec<MethodRequest>,
    /// A resposta de `ask_classes`.
    pub missing: Option<Vec<String>>,
    asked: u64,
    forms: HashMap<u64, Form>,
    /// O formulário na tela e o que o processo tem aberto.
    current: Option<u64>,
    loaded: Option<u64>,
    host: Host,
    packages: Vec<PackageRef>,
    pending: Vec<Pending>,
    next_id: u64,
    wake: Wake,
}

impl PasCraftDesigner {
    pub fn new(packages: Vec<PackageRef>, wake: Wake) -> Self {
        Self {
            design: Design::default(),
            palette: Vec::new(),
            colors: Vec::new(),
            lmx: false,
            image: Vec::new(),
            image_version: 0,
            status: HostStatus::Starting,
            message: String::new(),
            load_error: None,
            changes: Vec::new(),
            methods: Vec::new(),
            missing: None,
            asked: 0,
            forms: HashMap::new(),
            current: None,
            loaded: None,
            host: Self::start_host(&packages, &wake),
            packages,
            pending: Vec::new(),
            next_id: 0,
            wake,
        }
    }

    fn start_host(packages: &[PackageRef], wake: &Wake) -> Host {
        let wake = wake.clone();
        Host::start(lazarus_dir(), packages.to_vec(), move || wake())
    }

    /// Abre o processo de novo com outros pacotes.
    pub fn is_lmx(&self) -> bool {
        self.lmx
    }

    /// `lmx`: o projeto aberto é só do LMX.
    pub fn set_packages(&mut self, packages: Vec<PackageRef>, lmx: bool) {
        self.packages = packages;
        self.lmx = lmx;
        self.run(Action::Restart);
    }

    /// As units dos componentes de um formulário já aberto no designer.
    pub fn units(&self, id: u64) -> impl Iterator<Item = &str> {
        self.forms.get(&id).into_iter().flat_map(|f| f.components.iter().map(|c| c.unit.as_str()))
    }

    pub fn open(&mut self, id: u64, lfm: String) {
        self.forms.insert(id, Form::new(lfm));
    }

    pub fn close(&mut self, id: u64) {
        self.forms.remove(&id);
        if self.current == Some(id) {
            self.current = None;
            self.clear();
        }
    }

    /// O texto do formulário na tela.
    pub fn shown_lfm(&self) -> &str {
        self.current.and_then(|id| self.forms.get(&id)).map_or("", |form| &form.lfm)
    }

    pub fn form(&self, id: u64) -> Option<&Form> {
        self.forms.get(&id)
    }

    pub fn mark_saved(&mut self, id: u64) {
        if let Some(form) = self.forms.get_mut(&id) {
            form.modified = false;
            form.saved = Some(form.lfm.clone());
        }
    }

    /// Desliga os eventos que chamam estes métodos. Falso se nenhum chamava.
    /// Edita o texto, porque o formulário pode nem estar aberto no processo.
    pub fn unlink(&mut self, id: u64, methods: &[String]) -> bool {
        let Some(form) = self.forms.get_mut(&id) else { return false };
        let Some(lfm) = remove_links(&form.lfm, methods) else { return false };
        form.modified = form.saved.as_ref() != Some(&lfm);
        form.lfm = lfm;
        form.events.retain(|e| !methods.iter().any(|m| m.eq_ignore_ascii_case(e)));
        form.gesture = 0;
        if self.current == Some(id) && self.loaded == Some(id) {
            let command =
                json!({"cmd": "load", "lfm": form.lfm, "selected": self.design.selected_names()});
            self.send(command, Request::Load);
        }
        true
    }

    /// Troca o texto do formulário por outro, com outro nome. Os passos de desfazer trariam o
    /// nome antigo de volta só aqui, e não no código.
    pub fn replace(&mut self, id: u64, lfm: String) {
        if let Some(form) = self.forms.get_mut(&id) {
            form.modified = true;
            form.lfm = lfm;
            form.undo.clear();
            form.redo.clear();
            form.gesture = 0;
        }
        // O que está carregado pode ser este, ou um que herda dele: o próximo `show` lê de novo
        self.current = None;
        self.clear();
    }

    /// Lê de novo um formulário, já na tela ou não.
    pub fn reload(&mut self, id: u64) {
        self.current = Some(id);
        self.clear();
        self.load();
    }

    fn clear(&mut self) {
        self.design = Design::default();
        self.image = Vec::new();
        self.image_version += 1;
        self.load_error = None;
    }

    /// De onde este formulário herda. Antes de `show`.
    pub fn set_ancestors(&mut self, id: u64, ancestors: Result<Vec<String>, String>) {
        if let Some(form) = self.forms.get_mut(&id) {
            form.ancestors = ancestors;
        }
    }

    /// Se este é um data module, e os outros do projeto, que ele pode usar. Antes de `show`.
    pub fn set_modules(&mut self, id: u64, module: bool, modules: Vec<Vec<String>>) {
        if let Some(form) = self.forms.get_mut(&id) {
            (form.module, form.modules) = (module, modules);
        }
    }

    /// O que está na tela é um data module.
    pub fn is_module(&self) -> bool {
        self.current.and_then(|id| self.forms.get(&id)).is_some_and(|f| f.module)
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
        if let Err(error) = &form.ancestors {
            self.load_error = Some(error.clone());
            return;
        }
        let command = json!({"cmd": "load", "lfm": form.lfm});
        self.send(command, Request::Load);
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

    fn send(&mut self, mut command: Value, request: Request) {
        let Some(form) = self.current else { return };
        self.next_id += 1;
        command["id"] = self.next_id.into();
        if command["cmd"] == "load" && self.lmx {
            command["base"] = LMX_FORM.into();
        }
        if command["cmd"] == "load"
            && let Some(Ok(ancestors)) = self.forms.get(&form).map(|f| &f.ancestors)
            && !ancestors.is_empty()
        {
            command["ancestors"] = json!(ancestors);
        }
        if command["cmd"] == "load"
            && let Some(form) = self.forms.get(&form)
        {
            if form.module {
                command["base"] = "TDataModule".into();
            }
            command["modules"] = json!(form.modules);
        }
        self.pending.push(Pending { id: self.next_id, sent: Instant::now(), form, request });
        self.host.send(command.to_string());
    }

    /// Pergunta quais destas classes de componentes não estão instaladas.
    pub fn ask_classes(&mut self, names: &[String]) {
        self.missing = None;
        self.next_id += 1;
        self.asked = self.next_id;
        self.host.send(json!({"cmd": "classes", "id": self.next_id, "names": names}).to_string());
    }

    /// Um componente do formulário na tela, no texto do .lfm.
    pub fn component_text(&self, name: &str) -> Option<String> {
        let form = self.current.and_then(|id| self.forms.get(&id))?;
        Some(pascraft_lfm::copy(&form.lfm, &[name.to_owned()])).filter(|text| !text.is_empty())
    }

    /// O arquivo de um pacote instalado.
    pub fn package_file(&self, name: &str) -> Option<&Path> {
        self.packages.iter().find(|(n, _)| n.eq_ignore_ascii_case(name))?.1.as_deref()
    }

    /// Os componentes selecionados, no texto do .lfm.
    pub fn copy(&self) -> Option<String> {
        let form = self.current.and_then(|id| self.forms.get(&id))?;
        Some(pascraft_lfm::copy(&form.lfm, &self.design.selection)).filter(|text| !text.is_empty())
    }

    /// O texto destes componentes no .lfm.
    pub fn fields_text(&self, names: &[String]) -> String {
        let form = self.current.and_then(|id| self.forms.get(&id));
        form.map(|form| pascraft_lfm::copy(&form.lfm, names)).unwrap_or_default()
    }

    /// O formulário com os componentes colados, e os nomes deles.
    fn paste(&self, text: &str, into: Option<String>) -> Result<(String, Vec<String>), String> {
        let form = self.current.and_then(|id| self.forms.get(&id)).ok_or("Sem formulário.")?;
        let blocks = pascraft_lfm::blocks(text)
            .ok_or("A área de transferência não tem componentes.")?;
        let is_icon = |class: &str| self.palette.iter().any(|p| p.class == class && !p.visual);
        let names: Vec<&str> = blocks.iter().map(|(_, name)| *name).collect();
        let class = blocks.iter().map(|(class, _)| *class).find(|class| !is_icon(class));
        let parent = into.or_else(|| self.design.paste_parent(class.unwrap_or_default(), &names));
        let parent = parent.ok_or("Selecione antes onde colar, como um menu ou um item dele.")?;
        let inside = if parent.is_empty() { &self.design.form } else { &parent };
        let siblings = self.design.components.iter().filter(|c| c.icon || c.parent == *inside);
        let taken: Vec<_> = siblings.map(|c| (c.left, c.top)).collect();
        pascraft_lfm::paste(&form.lfm, &parent, text, is_icon, &taken)
            .ok_or_else(|| "Não foi possível colar aqui.".into())
    }

    pub fn run(&mut self, action: Action) {
        self.message.clear();
        if action == Action::Restart {
            self.pending.clear();
            self.loaded = None;
            self.status = HostStatus::Starting;
            self.host = Self::start_host(&self.packages, &self.wake);
            self.clear();
            self.load();
            return;
        }
        // Uma mudança não pode cair no formulário anterior enquanto o novo carrega
        if self.loaded.is_none() || self.loaded != self.current {
            return;
        }
        let selected = self.design.selected_names();
        let mut request = Request::Edit { gesture: 0 };
        let command = match action {
            Action::Restart => return,
            Action::Select(name) => json!({"cmd": "select", "name": name, "selected": name}),
            Action::Add { class, parent, left, top } => {
                json!({"cmd": "add", "class": class, "parent": parent, "left": left, "top": top})
            }
            Action::Move { name, left, top, size, gesture } => {
                request = Request::Edit { gesture };
                let (width, height) = size.unwrap_or((-1, -1));
                json!({"cmd": "move", "name": name, "left": left, "top": top, "width": width,
                       "height": height, "selected": name})
            }
            Action::Place { items, selected, gesture } => {
                request = Request::Edit { gesture };
                let item = |(name, [left, top, width, height]): &Placement| {
                    json!({"name": name, "left": left, "top": top, "width": width,
                           "height": height})
                };
                let items: Vec<Value> = items.iter().map(item).collect();
                json!({"cmd": "place", "items": items, "selected": selected})
            }
            Action::Reorder { name, step } => {
                json!({"cmd": "order", "name": name, "step": step, "selected": selected})
            }
            Action::Reparent { names, parent } => {
                json!({"cmd": "parent", "name": names, "parent": parent, "selected": names})
            }
            Action::EditItem { name, prop, step, index } => {
                json!({"cmd": "item", "name": name, "prop": prop, "step": step, "index": index,
                       "selected": selected})
            }
            Action::AddFields { table, items } => {
                json!({"cmd": "fields", "name": table, "items": items, "selected": selected})
            }
            Action::Paste(_) | Action::PasteInto { .. } => {
                let (text, into) = match action {
                    Action::PasteInto { parent, text } => (text, Some(parent)),
                    Action::Paste(text) => (text, None),
                    _ => return,
                };
                // O texto do formulário precisa estar em dia
                if self.busy() {
                    return;
                }
                match self.paste(&text, into) {
                    Ok((lfm, names)) => {
                        json!({"cmd": "load", "lfm": lfm, "selected": names.join(",")})
                    }
                    Err(error) => {
                        self.message = error;
                        return;
                    }
                }
            }
            Action::LinkEvent { name, prop, method } => {
                json!({"cmd": "event", "name": name, "prop": prop, "value": method,
                       "selected": name})
            }
            Action::Undo | Action::Redo => {
                // Um passo por vez: o próximo depende do resultado deste
                if self.busy() {
                    return;
                }
                let Some(form) = self.current.and_then(|id| self.forms.get(&id)) else { return };
                let undo = action == Action::Undo;
                let list = if undo { &form.undo } else { &form.redo };
                let Some(lfm) = list.last() else { return };
                request = if undo { Request::Undo } else { Request::Redo };
                json!({"cmd": "load", "lfm": lfm, "selected": selected})
            }
            Action::ShowPage { name, x, y } => {
                json!({"cmd": "page", "name": name, "x": x, "y": y, "selected": name})
            }
            Action::SetProperty { name, prop, value, gesture } => {
                request = Request::Edit { gesture };
                json!({"cmd": "set", "name": name, "prop": prop, "value": value,
                       "selected": selected})
            }
            Action::Rename { name, value, methods } => {
                let list = methods.iter().map(|(old, new)| json!({"old": old, "new": new}));
                json!({"cmd": "set", "name": name, "prop": "Name", "value": value,
                       "methods": list.collect::<Vec<_>>(), "selected": selected})
            }
            Action::Delete(name) => json!({"cmd": "delete", "name": name}),
        };
        self.send(command, request);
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
        if let Some(mut palette) = reply.palette {
            // Os de banco não usam nenhuma das duas bibliotecas de janelas
            palette.retain(|item| item.page == DATABASE_PAGE || item.foreign == self.lmx);
            if self.lmx {
                // Os controles primeiro, como nos projetos da LCL
                palette.sort_by_key(|item| !item.foreign);
            }
            self.palette = palette;
            self.colors = reply.colors;
        }
        if reply.missing.is_some() {
            // A de um projeto que já fechou não interessa
            self.missing = reply.missing.filter(|_| reply.id == self.asked);
            return;
        }
        let Some(index) = self.pending.iter().position(|p| p.id == reply.id) else { return };
        let pending = self.pending.remove(index);
        let on_screen = self.current == Some(pending.form);
        if let Some(error) = reply.error {
            if pending.request == Request::Load && on_screen {
                self.load_error = Some(explain(error));
            } else {
                self.message = error;
            }
            return;
        }
        if let Some(warning) = reply.warning {
            self.message = warning;
        }
        if pending.request == Request::Load {
            self.loaded = Some(pending.form);
        }
        if let (Some(form), Some(lfm)) = (self.forms.get_mut(&pending.form), reply.lfm) {
            let changed = lfm != form.lfm;
            match pending.request {
                Request::Load => {
                    if form.saved.is_none() {
                        form.saved = Some(lfm.clone());
                    }
                }
                Request::Edit { gesture } if changed => {
                    if gesture == 0 || gesture != form.gesture {
                        form.undo.push(form.lfm.clone());
                        if form.undo.len() > MAX_HISTORY {
                            form.undo.remove(0);
                        }
                    }
                    form.gesture = gesture;
                    form.redo.clear();
                }
                Request::Edit { .. } => {}
                Request::Undo => {
                    form.undo.pop();
                    form.redo.push(form.lfm.clone());
                    form.gesture = 0;
                }
                Request::Redo => {
                    form.redo.pop();
                    form.undo.push(form.lfm.clone());
                    form.gesture = 0;
                }
            }
            if pending.request != Request::Load {
                form.modified = form.saved.as_ref() != Some(&lfm);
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
                        lfm: (form.lfm.clone(), lfm.clone()),
                    });
                }
            }
            form.lfm = lfm;
            form.components = reply.components.clone();
            form.events = reply.events;
        }
        if let Some(method) = reply.method {
            let class = reply.form_class.clone();
            self.methods.push(MethodRequest { form: pending.form, class, method });
        }
        if let Some(form) = reply.form.filter(|_| on_screen) {
            let names = reply.selected.split(',').filter(|n| !n.is_empty());
            let selection: Vec<String> = names.map(str::to_owned).collect();
            self.design = Design {
                form,
                form_class: reply.form_class,
                caption: reply.caption,
                width: reply.width,
                height: reply.height,
                components: reply.components,
                menu: reply.menu,
                selected: selection.first().cloned().unwrap_or_default(),
                selection,
                props: reply.props,
            };
            self.image = reply.image;
            self.image_version += 1;
        }
    }
}

/// Um componente que falta é o erro mais comum, e tem solução.
fn explain(error: String) -> String {
    // FPC 3.2.2: Class "TDoce" not found. FPC 3.2.4: No field of class "TDoce" in "TForm1"
    let class = error.split_once("lass \"").and_then(|(_, rest)| rest.split_once('"'));
    match class {
        Some((class, rest)) if rest.starts_with(" not found") || rest.starts_with(" in \"") => format!(
            "O componente {class} não está instalado.\nInstale o pacote dele no botão Pacotes."
        ),
        _ => error,
    }
}

/// Tira do .lfm as linhas `OnClick = Metodo` destes métodos. None se não há nenhuma.
fn remove_links(lfm: &str, methods: &[String]) -> Option<String> {
    let linked = |line: &str| {
        line.split_once(" = ").is_some_and(|(prop, value)| {
            let prop = prop.trim();
            prop.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')
                && methods.iter().any(|m| m.eq_ignore_ascii_case(value.trim()))
        })
    };
    let result: String = lfm.split_inclusive('\n').filter(|line| !linked(line)).collect();
    (result.len() < lfm.len()).then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_the_links() {
        let lfm = "object Form1: TForm1\r\n  Caption = 'OnClick = AClick'\r\n  OnClick = AClick\r\n\
                   \x20 object B: TButton\r\n    OnClick = aclick\r\n    OnEnter = AClick2\r\n  end\r\nend\r\n";
        let result = remove_links(lfm, &["AClick".to_owned()]).unwrap();
        assert_eq!(
            result,
            "object Form1: TForm1\r\n  Caption = 'OnClick = AClick'\r\n\
             \x20 object B: TButton\r\n    OnEnter = AClick2\r\n  end\r\nend\r\n"
        );
        assert!(remove_links(&result, &["AClick".to_owned()]).is_none());
    }
}
