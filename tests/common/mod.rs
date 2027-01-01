//! A janela inteira, com mouse e teclado simulados, e o FPC e o designer de verdade.
//! Precisa do Lazarus em C:\lazarus (ou em PASCRAFT_LAZARUS).
#![allow(dead_code)] // cada arquivo de testes usa uma parte

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use pascraft::controller::pascraft_designer::{Action, PasCraftDesigner};
use pascraft::model::pascraft_project::ProjectKind;
use pascraft::controller::pascraft_workspace::{Command, Document, PasCraftWorkspace};
use pascraft::view::pascraft_main_view::PasCraftMainView;

pub struct Window {
    pub ctx: egui::Context,
    pub view: PasCraftMainView,
    pub time: f64,
    /// As janelas soltas, pelo título, depois de `desk`.
    pub children: Children,
}

pub type Children = Rc<RefCell<BTreeMap<String, Child>>>;

/// Uma janela solta, como o Windows a teria. `corner` em pixels, e a barra de título tem 30.
pub struct Child {
    pub corner: Pos2,
    pub size: egui::Vec2,
    pub scale: f32,
    /// Para o próximo quadro.
    pub events: Vec<Event>,
    pub close: bool,
    pub shapes: Vec<egui::epaint::ClippedShape>,
    seen: bool,
    id: egui::ViewportId,
}

/// O canto da área da janela principal, em pixels, quando há janelas soltas.
pub const MAIN: Pos2 = pos2(100.0, 80.0);

fn find(shape: &egui::Shape, text: &str) -> Option<Pos2> {
    match shape {
        egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos + t.galley.rect.center().to_vec2()),
        egui::Shape::Vec(list) => list.iter().find_map(|s| find(s, text)),
        _ => None,
    }
}

impl Window {
    /// Faz o papel do Windows com as janelas soltas. `scale`: a do monitor onde elas abrem.
    pub fn desk(&mut self, scale: f32) {
        let children = self.children.clone();
        self.ctx.set_embed_viewports(false);
        egui::Context::set_immediate_viewport_renderer(move |ctx, mut viewport| {
            let builder = &viewport.builder;
            let title = builder.title.clone().unwrap();
            let (events, close, corner, size) = {
                let mut children = children.borrow_mut();
                let child = children.entry(title.clone()).or_insert_with(|| Child {
                    corner: pos2(5000.0, 5000.0),
                    size: builder.inner_size.unwrap(),
                    scale,
                    events: Vec::new(),
                    close: false,
                    shapes: Vec::new(),
                    seen: true,
                    id: viewport.ids.this,
                });
                child.seen = true;
                (std::mem::take(&mut child.events), child.close, child.corner, child.size)
            };
            let outer = Rect::from_min_size((corner.to_vec2() / scale).to_pos2(), size + vec2(0.0, 30.0));
            let mut info = egui::ViewportInfo {
                native_pixels_per_point: Some(scale),
                outer_rect: Some(outer),
                inner_rect: Some(outer.with_min_y(outer.top() + 30.0)),
                ..Default::default()
            };
            info.events.extend(close.then_some(egui::ViewportEvent::Close));
            let input = RawInput {
                viewport_id: viewport.ids.this,
                viewports: [(viewport.ids.this, info)].into_iter().collect(),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                max_texture_side: Some(16384),
                time: Some(ctx.input(|i| i.time)),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
            output.textures_delta.clear();
            let mut children = children.borrow_mut();
            let child = children.get_mut(&title).unwrap();
            child.id = viewport.ids.this;
            child.shapes = output.shapes;
        });
    }

    /// Manda eventos para uma janela solta e roda um quadro.
    pub fn child_frame(&mut self, title: &str, events: Vec<Event>) {
        self.children.borrow_mut().get_mut(title).unwrap_or_else(|| panic!("sem a janela {title}")).events = events;
        self.frame(vec![]);
    }

    pub fn child_text(&self, title: &str, text: &str) -> Option<Pos2> {
        self.children.borrow().get(title)?.shapes.iter().find_map(|s| find(&s.shape, text))
    }

    pub fn open(file: PathBuf) -> Self {
        let mut window = Self::empty();
        window.run(Command::Open(file));
        window
    }

    pub fn new_project(folder: &std::path::Path) -> Self {
        let mut window = Self::empty();
        window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
        assert_eq!(window.view.workspace.status, "");
        window
    }

    fn empty() -> Self {
        // Os testes não dependem dos pacotes que a pessoa instalou
        let mut window = Self::with_config(&std::env::temp_dir().join("pascraft-sem-pacotes"));
        // Nem das opções que outro teste gravou nessa pasta
        window.view.workspace.options.options = Default::default();
        window
    }

    /// Sem os pacotes que já vêm instalados: só o teste deles precisa esperar por eles.
    pub fn with_config(config: &std::path::Path) -> Self {
        Self::with_list(config, Some(r#"{"packages": [], "database": true}"#))
    }

    /// `packages`: a lista de instalados, se ainda não houver uma.
    pub fn with_list(config: &std::path::Path, packages: Option<&str>) -> Self {
        let list = config.join("packages.json");
        if let Some(text) = packages.filter(|_| !list.exists()) {
            std::fs::create_dir_all(config).unwrap();
            std::fs::write(list, text).unwrap();
        }
        let ctx = egui::Context::default();
        let view = PasCraftMainView::new(&ctx, PasCraftWorkspace::new(Arc::new(|| {}), config));
        Self { ctx, view, time: 0.0, children: Children::default() }
    }

    pub fn run(&mut self, command: Command) {
        self.view.workspace.run(command);
        self.settle();
    }

    pub fn designer(&self) -> &PasCraftDesigner {
        &self.view.workspace.designer
    }

    pub fn document(&self) -> &Document {
        self.view.workspace.document().expect("documento aberto")
    }

    pub fn code(&self) -> String {
        self.document().buffer.text()
    }

    pub fn lfm(&self) -> String {
        self.designer().form(self.document().id).unwrap().lfm.clone()
    }

    pub fn frame(&mut self, events: Vec<Event>) {
        self.frame_output(events);
    }

    pub fn frame_output(&mut self, mut events: Vec<Event>) -> egui::FullOutput {
        self.time += 0.05;
        let modifiers = events.iter().rev().find_map(|e| match e {
            Event::Key { modifiers, .. } => Some(*modifiers),
            _ => None,
        });
        events.insert(0, Event::ModifiersChanged(modifiers.unwrap_or_default()));
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1180.0, 720.0))),
            // O que uma placa de vídeo comum aceita; sem dizer, o egui supõe 2048
            max_texture_side: Some(16384),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        if !self.ctx.embed_viewports() {
            let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
            info.inner_rect = Some(Rect::from_min_size(MAIN, vec2(1180.0, 720.0)));
            self.children.borrow_mut().values_mut().for_each(|c| c.seen = false);
        }
        let mut output = self.ctx.run_ui(input, |ui| self.view.show(ui));
        self.children.borrow_mut().retain(|_, c| c.seen);
        // Os comandos das janelas soltas saem junto com os da principal
        for child in self.children.borrow_mut().values_mut() {
            for command in output.viewport_output.get(&child.id).into_iter().flat_map(|o| &o.commands) {
                if let egui::ViewportCommand::OuterPosition(at) = command {
                    child.corner = (at.to_vec2() * child.scale).to_pos2();
                }
            }
        }
        output.textures_delta.clear();
        output
    }

    /// Gira a roda do mouse. O egui suaviza o giro em vários quadros.
    pub fn wheel(&mut self, pos: Pos2, event: Event) {
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![event]);
        for _ in 0..20 {
            self.frame(vec![]);
        }
    }

    /// Roda quadros até o designer responder tudo.
    pub fn settle(&mut self) {
        let start = Instant::now();
        self.frame(vec![]);
        while self.view.workspace.is_waiting() {
            assert!(start.elapsed() < Duration::from_secs(40), "a IDE não terminou");
            std::thread::sleep(Duration::from_millis(5));
            self.frame(vec![]);
        }
        self.frame(vec![]);
    }

    /// Ponto do formulário em coordenadas da janela.
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        let form = self.view.form_origin().expect("formulário na tela");
        pos2(form.x + x, form.y + y)
    }

    pub fn button(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }

    pub fn click(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        self.button(pos, true);
        self.button(pos, false);
        self.settle();
    }

    pub fn right_click(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let (button, modifiers) = (PointerButton::Secondary, Modifiers::NONE);
            self.frame(vec![Event::PointerButton { pos, button, pressed, modifiers }]);
        }
        self.settle();
    }

    /// Onde um texto aparece na tela. O primeiro, se houver mais de um.
    pub fn find_text(&mut self, text: &str) -> Option<Pos2> {
        let output = self.frame_output(vec![]);
        output.shapes.iter().find_map(|s| find(&s.shape, text))
    }

    pub fn double_click(&mut self, pos: Pos2) {
        self.time += 5.0; // longe de qualquer clique anterior
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false, true, false] {
            self.button(pos, pressed);
        }
        self.settle();
    }

    pub fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::NONE);
    }

    pub fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
        self.settle();
    }

    pub fn add(&mut self, class: &'static str, x: f32, y: f32) {
        self.view.choose_tool(class);
        let pos = self.at(x, y);
        self.click(pos);
        assert_eq!(self.designer().message, "");
    }

    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            if c == '\n' {
                self.key(Key::Enter);
            } else {
                self.frame(vec![Event::Text(c.into())]);
            }
        }
    }

    /// Ponto de uma linha e coluna do editor, a partir de zero.
    pub fn code_at(&self, line: usize, column: usize) -> Pos2 {
        let (origin, cell) = self.view.editor.origin.expect("editor na tela");
        origin + vec2(column as f32 * cell.x + 1.0, (line as f32 + 0.5) * cell.y)
    }

    pub fn position(&self, name: &str) -> (i32, i32) {
        let component = self.designer().design.find(name).expect(name);
        (component.left, component.top)
    }

    pub fn set(&mut self, prop: &str, value: &str) {
        let name = self.designer().design.selected.clone();
        self.run(Command::Design(Action::SetProperty {
            name,
            prop: prop.into(),
            value: value.into(),
            gesture: 0,
        }));
    }
}

/// Apaga a pasta do teste. O WSL pode segurar o programa por um instante depois que ele termina.
#[allow(dead_code)]
pub fn remove_dir(dir: &Path) {
    let start = std::time::Instant::now();
    while let Err(error) = std::fs::remove_dir_all(dir) {
        assert!(start.elapsed().as_secs() < 10, "{}: {error}", dir.display());
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pascraft ação {name}-{}", std::process::id()));
    // O Windows repete os números de processo: um teste antigo pode ter deixado uma igual
    static CLEAN: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    let mut clean = CLEAN.lock().unwrap_or_else(|e| e.into_inner());
    if !clean.contains(&dir) {
        let _ = std::fs::remove_dir_all(&dir);
        clean.push(dir.clone());
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

