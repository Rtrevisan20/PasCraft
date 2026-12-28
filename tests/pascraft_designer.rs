//! A janela inteira, com mouse e teclado simulados, e o processo de design de verdade.
//! Precisa do Lazarus em C:\lazarus (ou em PASCRAFT_LAZARUS).

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use pascraft::controller::pascraft_controller::{Action, HostStatus, PasCraftController};
use pascraft::view::pascraft_main_view::PasCraftMainView;

struct Window {
    ctx: egui::Context,
    view: PasCraftMainView,
    time: f64,
}

impl Window {
    fn open(file: Option<PathBuf>) -> Self {
        let ctx = egui::Context::default();
        let view = PasCraftMainView::new(&ctx, PasCraftController::new(|| {}, file));
        let mut window = Self { ctx, view, time: 0.0 };
        window.settle();
        window
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1180.0, 720.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| self.view.show(ui));
        output.textures_delta.clear();
    }

    /// Roda quadros até o designer responder tudo.
    fn settle(&mut self) {
        let start = Instant::now();
        self.frame(vec![]);
        while self.view.controller.busy() {
            assert!(start.elapsed() < Duration::from_secs(40), "o designer não respondeu");
            std::thread::sleep(Duration::from_millis(5));
            self.frame(vec![]);
        }
        self.frame(vec![]);
    }

    /// Ponto do formulário em coordenadas da janela.
    fn at(&self, x: f32, y: f32) -> Pos2 {
        let form = self.view.form_origin().expect("formulário na tela");
        pos2(form.x + x, form.y + y)
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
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

    fn click(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        self.button(pos, true);
        self.button(pos, false);
        self.settle();
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.settle();
    }

    fn add(&mut self, class: &'static str, x: f32, y: f32) {
        self.view.choose_tool(class);
        let pos = self.at(x, y);
        self.click(pos);
        assert_eq!(self.view.controller.message, "");
    }

    fn position(&self, name: &str) -> (i32, i32) {
        let component = self.view.controller.design.find(name).expect(name);
        (component.left, component.top)
    }

    fn set(&mut self, prop: &str, value: &str) {
        let name = self.view.controller.design.selected.clone();
        self.view.controller.run(Action::SetProperty {
            name,
            prop: prop.into(),
            value: value.into(),
        });
        self.settle();
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pascraft-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn draws_moves_edits_and_deletes() {
    let mut window = Window::open(None);
    window.add("TPanel", 200.0, 104.0);
    window.add("TCheckBox", 216.0, 120.0);
    assert_eq!(window.view.controller.design.find("CheckBox1").unwrap().parent, "Panel1");
    window.add("TButton", 40.0, 48.0);
    assert_eq!(window.position("Button1"), (40, 48));
    assert_eq!(window.view.controller.design.selected, "Button1");

    // Arrasta 80 x 40 em dois passos
    let (from, middle, to) = (window.at(60.0, 60.0), window.at(100.0, 70.0), window.at(140.0, 100.0));
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(middle)]);
    window.settle();
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    window.settle();
    assert_eq!(window.position("Button1"), (120, 88));

    // Setas ajustam de 1 em 1
    window.key(Key::ArrowRight);
    window.key(Key::ArrowDown);
    assert_eq!(window.position("Button1"), (121, 89));

    window.set("Caption", "Olá, ação");
    assert!(window.view.controller.lfm().contains("Caption = 'Olá, ação'"));
    window.set("Width", "abc");
    assert!(!window.view.controller.message.is_empty(), "valor inválido precisa avisar");

    // Clique vazio seleciona o formulário, e Delete não o apaga
    let empty = window.at(400.0, 300.0);
    window.click(empty);
    assert_eq!(window.view.controller.design.selected, "");
    window.key(Key::Delete);
    assert_eq!(window.view.controller.design.components.len(), 3);

    let panel = window.at(350.0, 145.0);
    window.click(panel);
    assert_eq!(window.view.controller.design.selected, "Panel1");
    window.key(Key::Delete);
    assert_eq!(window.view.controller.design.components.len(), 1, "o filho vai junto");
}

#[test]
fn survives_a_dead_host() {
    let mut window = Window::open(None);
    window.add("TButton", 40.0, 48.0);
    window.set("Caption", "Fica");
    let before = window.view.controller.lfm().to_owned();

    let pid = window.view.controller.host_pid().unwrap().to_string();
    assert!(Command::new("taskkill").args(["/F", "/PID", &pid]).output().unwrap().status.success());
    let start = Instant::now();
    while !matches!(window.view.controller.status, HostStatus::Stopped(_)) {
        assert!(start.elapsed() < Duration::from_secs(5), "a queda não foi notada");
        std::thread::sleep(Duration::from_millis(5));
        window.frame(vec![]);
    }

    window.view.controller.run(Action::Restart);
    window.settle();
    assert_eq!(window.view.controller.status, HostStatus::Ready);
    assert_eq!(window.view.controller.lfm(), before);
    assert!(window.view.controller.modified, "ainda falta salvar");
}

#[test]
fn bad_file_keeps_the_open_form() {
    let dir = temp_dir("bad");
    let mut window = Window::open(None);
    window.add("TButton", 40.0, 48.0);
    let before = window.view.controller.lfm().to_owned();
    let bad = dir.join("ruim.lfm");
    std::fs::write(&bad, "object Form1: TForm1\n  object X: TNaoExiste\n  end\nend\n").unwrap();
    window.view.controller.run(Action::Open(bad));
    window.settle();
    assert!(window.view.controller.message.contains("TNaoExiste"));
    assert_eq!(window.view.controller.lfm(), before);
    assert_eq!(window.view.controller.file, None, "salvar não pode ir para o arquivo ruim");
    std::fs::remove_dir_all(dir).unwrap();
}

/// O resultado precisa servir em um programa de verdade.
#[test]
fn saved_form_runs_in_a_real_program() {
    let dir = temp_dir("run");
    let lfm = dir.join("unit1.lfm");
    let mut window = Window::open(None);
    window.add("TPanel", 200.0, 104.0);
    window.add("TButton", 40.0, 48.0);
    window.set("Caption", "Olá, ação");
    window.view.controller.run(Action::Save(lfm.clone()));
    assert!(!window.view.controller.modified, "{}", window.view.controller.message);

    // Reabre pelo arquivo: nada muda
    let again = Window::open(Some(lfm.clone()));
    assert_eq!(again.view.controller.lfm(), window.view.controller.lfm());
    assert!(!again.view.controller.modified);

    std::fs::write(
        dir.join("check.lpr"),
        "program check;\n{$mode objfpc}{$H+}{$codepage utf8}\nuses Interfaces, Forms, Unit1;\nbegin\n  \
         Application.Initialize;\n  Application.CreateForm(TForm1, Form1);\n  \
         if (Form1.Button1.Caption = 'Olá, ação') and (Form1.Button1.Left = 40) and\n    \
         (Form1.Panel1.Parent = Form1) then Halt(42);\n  Halt(1);\nend.\n",
    )
    .unwrap();
    let lazarus = pascraft::controller::pascraft_host_build::lazarus_dir();
    let target = "x86_64-win64";
    let mut fpc = Command::new(lazarus.join("fpc/3.2.2/bin").join(target).join("fpc.exe"));
    fpc.current_dir(&dir).arg("-MObjFPC").arg("-FcUTF8");
    for units in ["lcl/units/x86_64-win64/win32", "lcl/units/x86_64-win64",
        "components/lazutils/lib/x86_64-win64", "components/freetype/lib/x86_64-win64"] {
        fpc.arg(format!("-Fu{}", lazarus.join(units).display()));
    }
    let output = fpc.arg("check.lpr").output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    let status = Command::new(dir.join("check.exe")).status().unwrap();
    assert_eq!(status.code(), Some(42));
    std::fs::remove_dir_all(dir).unwrap();
}
