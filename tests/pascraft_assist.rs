//! Autocompletar, ir para a declaração e erros durante a digitação, com o FPC e a LCL de verdade.

mod common;

use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::{Key, Modifiers};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_messages::Severity;
use pascraft::model::pascraft_text::Pos;

fn selected(window: &Window) -> Option<String> {
    window.view.editor.completion.as_ref()?.selected().map(|item| item.name.clone())
}

/// Espera a verificação em segundo plano e devolve as linhas com erro.
fn check(window: &mut Window) -> Vec<(usize, String)> {
    let start = Instant::now();
    window.frame(vec![]);
    while window.view.workspace.is_checking() {
        assert!(start.elapsed() < Duration::from_secs(20), "a verificação não terminou");
        std::thread::sleep(Duration::from_millis(10));
        window.frame(vec![]);
    }
    let problems = window.document().problems.iter();
    problems.filter(|p| p.severity == Severity::Error).map(|p| (p.line, p.text.clone())).collect()
}

fn find(window: &Window, text: &str) -> Pos {
    let code = window.code();
    let line = code.split('\n').position(|l| l.contains(text)).expect(text);
    Pos::new(line, code.split('\n').nth(line).unwrap().find(text).unwrap())
}

fn click_on(window: &mut Window, text: &str) {
    let pos = find(window, text);
    let at = window.code_at(pos.line, pos.byte + 1);
    window.click(at);
}

fn event_project(name: &str) -> (std::path::PathBuf, Window) {
    let dir = temp_dir(name);
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    let button = window.at(60.0, 60.0);
    window.double_click(button);
    (dir, window)
}

#[test]
fn completes_while_typing() {
    let (dir, mut window) = event_project("complete");
    window.type_text("Button1.");
    window.settle();
    assert!(selected(&window).is_some(), "o ponto abre a lista");
    window.type_text("capt");
    window.settle();
    assert_eq!(selected(&window).as_deref(), Some("Caption"));
    window.key(Key::Enter);
    assert!(selected(&window).is_none());
    window.type_text(" := 'Oi.';");
    window.settle();
    assert!(selected(&window).is_none(), "dentro de um texto não há o que completar");
    assert!(window.code().contains("\n  Button1.Caption := 'Oi.';\n"), "{}", window.code());

    window.type_text("\nShowMess");
    window.key_with(Key::Space, Modifiers::COMMAND);
    assert_eq!(selected(&window).as_deref(), Some("ShowMessage"));
    window.key(Key::Escape);
    assert!(selected(&window).is_none());
    // Para quem tem outro programa usando o Ctrl+Espaço
    window.key_with(Key::J, Modifiers::COMMAND);
    assert_eq!(selected(&window).as_deref(), Some("ShowMessage"));
    window.key(Key::Escape);
    window.key_with(Key::Space, Modifiers::COMMAND);
    window.key(Key::ArrowDown);
    let second = selected(&window).unwrap();
    assert_ne!(second, "ShowMessage");
    window.key(Key::ArrowUp);
    window.key(Key::Tab);
    window.type_text("('a');\nSelf.cl");
    window.settle();
    assert!(selected(&window).is_some());
    window.type_text("ose");
    // A palavra já está inteira: Enter quebra a linha
    window.key(Key::Enter);
    let code = window.code();
    assert!(code.contains("\n  ShowMessage('a');\n  Self.Close\n  \n"), "{code}");
    window.key(Key::Backspace);
    // Apagar o ponto fecha a lista
    window.type_text(";\nSelf.");
    window.settle();
    assert!(selected(&window).is_some());
    window.key(Key::Backspace);
    assert!(selected(&window).is_none());
    // Uma escolha se desfaz em um passo só
    window.type_text(".");
    window.settle();
    window.key(Key::Enter);
    let after = window.code();
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_ne!(window.code(), after);
    assert!(window.code().contains("Self."), "{}", window.code());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn goes_to_declarations_and_back() {
    let (dir, mut window) = event_project("goto");
    window.type_text("ShowMessage('a');");
    let here = window.document().buffer.cursor();

    // Do corpo para a classe, e de volta
    window.key_with(Key::ArrowUp, Modifiers::COMMAND | Modifiers::SHIFT);
    let class = find(&window, "procedure Button1Click");
    assert_eq!(window.document().buffer.cursor().line, class.line);
    window.key_with(Key::ArrowDown, Modifiers::COMMAND | Modifiers::SHIFT);
    let body = find(&window, "procedure TForm1.Button1Click");
    assert_eq!(window.document().buffer.cursor().line, body.line);

    // Para dentro da LCL: abre, mas não deixa mudar
    window.view.workspace.run(Command::GoTo {
        file: dir.join("unit1.pas"),
        line: here.line + 1,
        column: 5,
    });
    window.key_with(Key::ArrowUp, Modifiers::ALT);
    assert_eq!(window.document().name().to_lowercase(), "dialogs.pp");
    let cursor = window.document().buffer.cursor();
    let line = window.document().buffer.lines()[cursor.line].clone();
    assert!(line.to_lowercase().contains("showmessage"), "{line}");
    let before = window.code();
    window.type_text("x\n");
    window.key(Key::Delete);
    window.key(Key::Backspace);
    window.key(Key::Tab);
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_eq!(window.code(), before);
    assert!(!window.view.workspace.is_modified(window.document()));
    assert!(!window.view.workspace.is_checking());

    window.key_with(Key::ArrowLeft, Modifiers::ALT);
    assert_eq!(window.document().name(), "unit1.pas");
    assert_eq!(window.document().buffer.cursor().line, here.line);

    // Uma unit em uses
    click_on(&mut window, "SysUtils");
    window.key_with(Key::ArrowUp, Modifiers::ALT);
    assert_eq!(window.document().name().to_lowercase(), "sysutils.pp");
    window.key_with(Key::ArrowLeft, Modifiers::ALT);
    click_on(&mut window, "begin");
    window.key_with(Key::ArrowUp, Modifiers::ALT);
    assert!(!window.view.workspace.status.is_empty(), "explica por que não foi");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shows_errors_while_typing() {
    let (dir, mut window) = event_project("check");
    window.run(Command::SaveAll { overwrite: false });
    window.key(Key::F12);
    let button = window.at(60.0, 60.0);
    window.double_click(button);
    let listing = |dir: &std::path::Path| {
        let mut list: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| (e.path(), e.metadata().unwrap().modified().unwrap()))
            .collect();
        list.sort();
        list
    };
    let before = listing(&dir);

    window.type_text("Button1.Captio := 'x';");
    let errors = check(&mut window);
    let line = find(&window, "Captio").line + 1;
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].0, line);
    assert!(errors[0].1.contains("Captio"), "{errors:?}");

    // O erro desce junto com a linha, antes de verificar de novo
    let uses = find(&window, "interface");
    window.view.workspace.run(Command::GoTo {
        file: dir.join("unit1.pas"),
        line: uses.line + 1,
        column: 10,
    });
    window.frame(vec![]);
    window.type_text("\n");
    window.frame(vec![]);
    assert_eq!(window.document().problems[0].line, line + 1);
    assert_eq!(check(&mut window)[0].0, line + 1);

    // Corrigido: some
    click_on(&mut window, "Captio");
    window.double_click({
        let pos = find(&window, "Captio");
        window.code_at(pos.line, pos.byte + 1)
    });
    window.type_text("Caption");
    assert_eq!(check(&mut window), []);

    // Um componente que ainda nem foi salvo já vale
    window.key(Key::F12);
    window.add("TEdit", 40.0, 120.0);
    window.key(Key::F12);
    click_on(&mut window, "Button1.Caption");
    window.key(Key::Home);
    window.type_text("Edit1.Clear; ");
    assert_eq!(check(&mut window), []);

    // O programa principal vê a unit como está na tela
    window.run(Command::GoTo { file: dir.join("demo.lpr"), line: 1, column: 1 });
    click_on(&mut window, "Application.Run");
    window.key(Key::Home);
    window.type_text("Form1.Edit1.Text := 'a';\n");
    assert_eq!(check(&mut window), []);

    assert_eq!(listing(&dir), before, "verificar não toca no projeto");
    drop(window);
    let left = std::fs::read_dir(std::env::temp_dir()).unwrap().flatten().any(|e| {
        let mark = format!("pascraft-check-{}-", std::process::id());
        // Os outros testes deste processo têm as suas; só a deste já terminou
        e.file_name().to_string_lossy().starts_with(&mark) && e.path().join("src/demo.lpr").exists()
    });
    assert!(!left, "a pasta temporária foi apagada");
    std::fs::remove_dir_all(dir).unwrap();
}
