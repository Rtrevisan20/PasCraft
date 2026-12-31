//! Testes da janela que acompanha a compilação, com a IDE inteira e o FPC de verdade.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::Key;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_compile_progress::Stage;
use pascraft::model::pascraft_project::ProjectKind;

/// Um programa com uma unit de `count` rotinas, em uma pasta com acento.
fn program(dir: &Path, count: usize) -> PathBuf {
    let folder = dir.join("ação");
    std::fs::create_dir_all(&folder).unwrap();
    let mut unit = "unit Grande;\n{$mode objfpc}\ninterface\nimplementation\n".to_owned();
    for i in 0..count {
        unit += &format!("procedure P{i}; var x: Integer; begin x := {i}; if x > 3 then WriteLn(x); end;\n");
    }
    std::fs::write(folder.join("grande.pas"), unit + "end.\n").unwrap();
    let main = folder.join("demo.lpr");
    std::fs::write(&main, "program demo;\nuses Grande;\nvar s: Integer;\nbegin\nend.\n").unwrap();
    main
}

/// Avança a janela até `done`.
fn until(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let start = Instant::now();
    while !done(window) {
        assert!(start.elapsed() < Duration::from_secs(40), "{what}");
        std::thread::sleep(Duration::from_millis(5));
        window.frame(vec![]);
    }
}

fn press(window: &mut Window, text: &str) {
    window.frame(vec![]);
    let at = window.find_text(text).unwrap_or_else(|| panic!("{text}"));
    window.click(at);
    window.frame(vec![]);
}

#[test]
fn follows_the_compilation() {
    let dir = temp_dir("janela da compilacao");
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::Open(program(&dir, 20_000)));
    window.settle();
    window.view.workspace.options.options.close_compile = false;

    // O arquivo e a linha andam enquanto o FPC trabalha
    window.view.workspace.run(Command::Build);
    until(&mut window, "a linha não andou", |w| w.view.workspace.progress.as_ref().unwrap().line >= 100);
    let progress = window.view.workspace.progress.as_ref().unwrap();
    assert!(progress.file.as_ref().is_some_and(|f| f.ends_with("grande.pas") && f.is_file()), "{:?}", progress.file);
    assert_eq!((progress.stage, progress.finished), (Stage::Compile, None));
    window.frame(vec![]);
    for text in ["Compilando tudo", "grande.pas", "Cancelar"] {
        assert!(window.find_text(text).is_some(), "{text}");
    }

    window.settle();
    let progress = window.view.workspace.progress.as_ref().expect("fica até a pessoa fechar");
    assert_eq!((progress.stage, progress.finished.unwrap().1), (Stage::Done, true));
    assert!(progress.total >= 20_000 && progress.errors == 0 && progress.hints > 0, "{}", progress.total);
    assert!(window.find_text("Compilação concluída").is_some());
    press(&mut window, "Fechar");
    assert!(window.view.workspace.progress.is_none());

    // Cancelar para o FPC e fecha a janela; o Esc faz o mesmo
    for esc in [false, true] {
        window.view.workspace.run(Command::Build);
        until(&mut window, "não começou", |w| w.view.workspace.progress.as_ref().unwrap().line >= 100);
        match esc {
            true => window.key(Key::Escape),
            false => press(&mut window, "Cancelar"),
        }
        window.frame(vec![]);
        assert!(!window.view.workspace.is_building() && window.view.workspace.progress.is_none());
        assert_eq!(window.view.workspace.status, "Compilação cancelada.");
    }
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Depois de compilar, a janela que vai fechar não segura o clique no formulário.
#[test]
fn lets_the_clicks_through_when_it_is_closing() {
    let dir = temp_dir("janela e formulario");
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::NewProject(dir.join("demo"), ProjectKind::Window));
    window.settle();
    window.run(Command::Compile);
    assert!(window.view.workspace.progress.is_some());
    // Em vários pontos do formulário: algum fica atrás dela
    for y in [40.0, 90.0, 140.0, 190.0] {
        window.add("TEdit", 60.0, y);
    }
    assert!(window.designer().design.find("Edit4").is_some(), "{}", window.lfm());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn closes_by_itself_and_counts_the_errors() {
    let dir = temp_dir("janela que fecha");
    let mut window = Window::with_config(&dir.join("config"));
    let main = program(&dir, 3);
    window.run(Command::Open(main.clone()));
    window.settle();
    window.run(Command::Compile);
    window.settle();
    assert!(window.view.workspace.progress.as_ref().is_some_and(|p| !p.all));
    until(&mut window, "não fechou sozinha", |w| w.view.workspace.progress.is_none());

    let main = main.with_file_name("errado.lpr");
    std::fs::write(&main, "program errado;\nbegin\n  Nada;\n  Outro;\nend.\n").unwrap();
    window.view.workspace.options.options.close_compile = false;
    window.run(Command::Open(main));
    window.settle();
    window.run(Command::Compile);
    window.settle();
    let progress = window.view.workspace.progress.as_ref().unwrap();
    assert_eq!((progress.errors, progress.stage, progress.finished.unwrap().1), (2, Stage::Compile, false));
    assert!(window.find_text("A compilação falhou").is_some() && window.find_text("Erros: 2").is_some());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
