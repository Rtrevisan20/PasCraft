//! O designer, na janela inteira.

mod common;

use std::process::Command as Process;
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::{Event, Key, Modifiers};
use pascraft::controller::pascraft_designer::{Action, HostStatus};
use pascraft::controller::pascraft_workspace::Command;

#[test]
fn draws_moves_edits_and_deletes() {
    let dir = temp_dir("designer");
    let mut window = Window::new_project(&dir);
    window.add("TPanel", 200.0, 104.0);
    window.add("TCheckBox", 216.0, 120.0);
    assert_eq!(window.designer().design.find("CheckBox1").unwrap().parent, "Panel1");
    window.add("TButton", 40.0, 48.0);
    assert_eq!(window.position("Button1"), (40, 48));
    assert_eq!(window.designer().design.selected, "Button1");
    let code = window.code();
    assert!(code.contains("  TForm1 = class(TForm)\n    Panel1: TPanel;\n    CheckBox1: TCheckBox;\n    Button1: TButton;\n  private"), "{code}");
    assert!(code.contains("Dialogs, ExtCtrls, StdCtrls;"), "{code}");

    // Arrasta 80 x 40 em dois passos
    let (from, middle, to) =
        (window.at(60.0, 60.0), window.at(100.0, 70.0), window.at(140.0, 100.0));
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
    assert!(window.lfm().contains("Caption = 'Olá, ação'"));
    window.set("Width", "abc");
    assert!(!window.designer().message.is_empty(), "valor inválido precisa avisar");
    window.set("Name", "BtnOk");
    assert!(window.code().contains("    BtnOk: TButton;\n  private"));

    // Clique vazio seleciona o formulário, e Delete não o apaga
    let empty = window.at(400.0, 280.0);
    window.click(empty);
    assert_eq!(window.designer().design.selected, "");
    window.key(Key::Delete);
    assert_eq!(window.designer().design.components.len(), 3);

    let panel = window.at(350.0, 145.0);
    window.click(panel);
    assert_eq!(window.designer().design.selected, "Panel1");
    window.key(Key::Delete);
    assert_eq!(window.designer().design.components.len(), 1, "o filho vai junto");
    assert!(!window.code().contains("Panel1") && !window.code().contains("CheckBox1"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn resizes_and_undoes() {
    let dir = temp_dir("resize");
    let mut window = Window::new_project(&dir);
    let empty = window.lfm();
    window.add("TButton", 40.0, 48.0);
    let added = window.lfm();
    let size = |w: &Window| {
        let c = w.designer().design.find("Button1").unwrap();
        (c.left, c.top, c.width, c.height)
    };
    assert_eq!(size(&window), (40, 48, 75, 25));

    // A alça de baixo à direita
    let (from, middle, to) =
        (window.at(115.0, 73.0), window.at(130.0, 80.0), window.at(168.0, 104.0));
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(middle)]);
    window.settle();
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    window.settle();
    assert_eq!(size(&window), (40, 48, 128, 56));

    // O arrasto inteiro é um passo de desfazer
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_eq!(window.lfm(), added);
    window.key_with(Key::Y, Modifiers::COMMAND);
    assert_eq!(size(&window), (40, 48, 128, 56));
    window.key_with(Key::Z, Modifiers::COMMAND);
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_eq!(window.lfm(), empty);
    assert!(!window.code().contains("Button1"), "a declaração também sai");
    window.key_with(Key::Y, Modifiers::COMMAND);
    assert!(window.code().contains("Button1: TButton;"));

    // O formulário, pela borda direita
    let blank = window.at(400.0, 280.0);
    window.click(blank);
    let (from, to) = (window.at(480.0, 160.0), window.at(560.0, 160.0));
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    window.settle();
    assert_eq!((window.designer().design.width, window.designer().design.height), (560, 320));
    assert!(window.lfm().contains("  Width = 560") && window.lfm().contains("  Left = 300"));

    window.run(Command::Save { overwrite: false });
    assert!(!window.view.workspace.any_modified());
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert!(window.view.workspace.any_modified());
    window.key_with(Key::Y, Modifiers::COMMAND);
    assert!(!window.view.workspace.any_modified(), "voltou ao que está no disco");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn survives_a_dead_host() {
    let dir = temp_dir("dead");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    window.set("Caption", "Fica");
    let before = window.lfm();

    let pid = window.designer().host_pid().unwrap().to_string();
    let killed = Process::new("taskkill").args(["/F", "/PID", &pid]).output().unwrap();
    assert!(killed.status.success());
    let start = Instant::now();
    while !matches!(window.designer().status, HostStatus::Stopped(_)) {
        assert!(start.elapsed() < Duration::from_secs(5), "a queda não foi notada");
        std::thread::sleep(Duration::from_millis(5));
        window.frame(vec![]);
    }

    window.run(Command::Design(Action::Restart));
    assert_eq!(window.designer().status, HostStatus::Ready);
    assert_eq!(window.lfm(), before);
    assert!(window.view.workspace.any_modified(), "ainda falta salvar");
    window.add("TEdit", 40.0, 200.0);
    assert_eq!(window.designer().design.components.len(), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn two_forms_keep_their_own_changes() {
    let dir = temp_dir("two");
    let mut window = Window::new_project(&dir);
    let copy = |name: &str| {
        let text = std::fs::read_to_string(dir.join(format!("unit1.{name}"))).unwrap();
        let text = text.replace("Form1", "Form2").replace("Unit1", "unit2");
        std::fs::write(dir.join(format!("unit2.{name}")), text).unwrap();
    };
    copy("pas");
    copy("lfm");
    window.add("TButton", 40.0, 48.0);
    window.run(Command::Open(dir.join("unit2.lfm")));
    assert_eq!(window.designer().design.form, "Form2");
    window.add("TMemo", 80.0, 80.0);
    assert!(window.code().contains("Memo1: TMemo;") && !window.code().contains("Button1"));
    window.run(Command::Activate(0));
    assert_eq!(window.designer().design.form, "Form1");
    assert_eq!(window.designer().design.components.len(), 1);
    assert!(window.code().contains("Button1: TButton;") && !window.code().contains("Memo1"));
    window.run(Command::SaveAll { overwrite: false });
    assert!(!window.view.workspace.any_modified());
    let saved = std::fs::read_to_string(dir.join("unit2.lfm")).unwrap();
    assert!(saved.contains("object Memo1: TMemo") && saved.contains("Form2: TForm2"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bad_form_is_never_overwritten() {
    let dir = temp_dir("bad");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    let good = window.lfm();
    let bad = "object Form2: TForm2\n  object X: TNaoExiste\n  end\nend\n";
    std::fs::write(dir.join("ruim.lfm"), bad).unwrap();
    std::fs::write(dir.join("ruim.pas"), "unit ruim;\ninterface\nimplementation\nend.").unwrap();
    window.run(Command::Open(dir.join("ruim.lfm")));
    assert!(window.designer().load_error.as_ref().unwrap().contains("TNaoExiste"));
    // Um comando agora não pode cair no formulário anterior, que o processo ainda tem
    window.run(Command::Design(Action::Delete("Button1".into())));
    window.run(Command::SaveAll { overwrite: false });
    assert_eq!(std::fs::read_to_string(dir.join("ruim.lfm")).unwrap(), bad);
    window.run(Command::Activate(0));
    assert_eq!(window.lfm(), good);
    std::fs::remove_dir_all(dir).unwrap();
}
