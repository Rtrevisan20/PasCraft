//! A janela inteira, com mouse e teclado simulados, e o FPC e o designer de verdade.
//! Precisa do Lazarus em C:\lazarus (ou em PASCRAFT_LAZARUS).
#![allow(dead_code)] // cada arquivo de testes usa uma parte

use std::path::PathBuf;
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
}

impl Window {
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
        Self::with_config(&std::env::temp_dir().join("pascraft-sem-pacotes"))
    }

    /// Sem os pacotes que já vêm instalados: só o teste deles precisa esperar por eles.
    pub fn with_config(config: &std::path::Path) -> Self {
        Self::with_list(config, Some(r#"{"packages": []}"#))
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
        Self { ctx, view, time: 0.0 }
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
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1180.0, 720.0))),
            // O que uma placa de vídeo comum aceita; sem dizer, o egui supõe 2048
            max_texture_side: Some(16384),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| self.view.show(ui));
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
        fn find(shape: &egui::Shape, text: &str) -> Option<Pos2> {
            match shape {
                egui::Shape::Text(t) if t.galley.text() == text => {
                    Some(t.pos + t.galley.rect.center().to_vec2())
                }
                egui::Shape::Vec(list) => list.iter().find_map(|s| find(s, text)),
                _ => None,
            }
        }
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

