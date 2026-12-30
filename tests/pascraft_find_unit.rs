//! A busca de units com o FPC e a LCL inteiros, e o `uses` que ela muda.

mod common;

use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::{Key, Modifiers};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_project::ProjectKind;
use pascraft::model::pascraft_text::Pos;

/// Quanto levou para o índice ficar pronto.
fn wait(window: &mut Window) -> Duration {
    let start = Instant::now();
    window.frame(vec![]);
    while window.view.workspace.units.busy() {
        assert!(start.elapsed() < Duration::from_secs(120), "o índice não terminou");
        std::thread::sleep(Duration::from_millis(5));
        window.frame(vec![]);
    }
    start.elapsed()
}

fn set_code(window: &mut Window, code: &str) {
    let index = window.view.workspace.active.unwrap();
    let buffer = &mut window.view.workspace.documents[index].buffer;
    buffer.select_all();
    buffer.insert(code);
}

/// Põe o cursor no começo desta palavra.
fn cursor_at(window: &mut Window, word: &str) {
    let index = window.view.workspace.active.unwrap();
    let buffer = &mut window.view.workspace.documents[index].buffer;
    let line = buffer.lines().iter().rposition(|l| l.contains(word)).unwrap();
    let byte = buffer.lines()[line].find(word).unwrap();
    buffer.move_to(Pos::new(line, byte + 1), false);
}

const FIND: Modifiers = Modifiers { ctrl: true, command: true, shift: true, alt: false, mac_cmd: false };

#[test]
fn finds_the_unit_and_adds_it() {
    let folder = temp_dir("busca de units");
    let config = folder.join("config");
    let mut window = Window::with_config(&config);
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    let id = window.document().id;
    window.run(Command::ShowForm(false));
    assert_eq!(window.document().id, id);
    window.settle();
    window.view.workspace.refresh_units(true);
    let first = wait(&mut window);
    let index = window.view.workspace.units.index();
    let best = |name: &str| index.search(name, 20).first().map(|f| format!("{}.{}", f.unit, f.name));
    for (query, unit) in [
        ("TStringList", "Classes.TStringList"),
        ("FormatFloat", "SysUtils.FormatFloat"),
        ("alClient", "Controls.alClient"),
        ("TButton", "StdCtrls.TButton"),
        ("ShowMessage", "Dialogs.ShowMessage"),
        ("TForm1", "Unit1.TForm1"),
        ("bitbtn", "Buttons.TBitBtn"),
        ("Math", "Math.Math"),
        ("TJSONObject", "fpjson.TJSONObject"),
    ] {
        assert_eq!(best(query).as_deref(), Some(unit), "{query}");
    }
    let start = Instant::now();
    for query in ["s", "st", "str", "stri", "strin", "string"] {
        assert!(!index.search(query, 300).is_empty());
    }
    let search = start.elapsed() / 6;

    let code = "unit Unit1;\n\ninterface\n\nuses\n  Classes, Forms;\n\ntype\n  TForm1 = class(TForm)\n  end;\n\n\
                var\n  Form1: TForm1;\n\nimplementation\n\n{$R *.lfm}\n\nprocedure X;\nbegin\n  MaxIntValue([1, 2]);\nend;\n\nend.\n";
    set_code(&mut window, code);
    cursor_at(&mut window, "MaxIntValue");
    window.key_with(Key::A, FIND);
    wait(&mut window);
    // A palavra do cursor já vem escrita, e a parte é a do cursor
    assert!(window.find_text("Math").is_some());
    window.key(Key::Enter);
    assert!(window.code().contains("implementation\n\nuses\n  Math;\n\n{$R *.lfm}"), "{}", window.code());
    assert_eq!(window.view.workspace.status, "Math está no uses da implementation.");
    assert!(window.view.find_unit.draft.is_none());
    let (line, _) = (window.document().buffer.cursor().line, ());
    assert!(window.document().buffer.lines()[line].contains("MaxIntValue"), "o cursor fica onde estava");

    // De novo, agora para a interface: sobe, sem repetir. Um desfazer volta tudo
    window.key_with(Key::A, FIND);
    window.key_with(Key::Enter, Modifiers::SHIFT);
    assert!(window.code().contains("Classes, Forms, Math;"), "{}", window.code());
    assert_eq!(window.code().matches("Math").count(), 1);
    window.key_with(Key::A, FIND);
    window.key(Key::Enter);
    assert_eq!(window.view.workspace.status, "Math já está no uses.");

    // Escrever outra coisa, andar com a seta e desistir com Esc
    window.key_with(Key::A, FIND);
    window.frame(vec![eframe::egui::Event::Text("TStringLis".into())]);
    window.frame(vec![]);
    assert!(window.find_text("TStringList").is_some());
    window.key(Key::ArrowDown);
    let before = window.code();
    window.key(Key::Escape);
    assert!(window.view.find_unit.draft.is_none());
    assert_eq!(window.code(), before);

    // Na próxima vez só o projeto é lido, e o que mudou nele aparece
    window.run(Command::SaveAll { overwrite: true });
    let unit = folder.join("unit1.pas");
    assert!(unit.is_file());
    let mut second = Window::with_config(&config);
    second.run(Command::Open(folder.join("demo.lpi")));
    second.run(Command::Open(unit));
    second.view.workspace.refresh_units(true);
    let again = wait(&mut second);
    let index = second.view.workspace.units.index();
    assert_eq!(index.search("TButton", 1)[0].unit, "StdCtrls");
    println!("primeira {first:?}, depois {again:?}, cada busca {search:?}, {} units", index.units());
    assert!(std::fs::read_dir(config.join("index")).unwrap().count() == 1, "sobrou arquivo temporário");
    drop((window, second));
    let _ = std::fs::remove_dir_all(folder);
}
