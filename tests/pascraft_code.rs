//! Editor, compilação e execução, na janela inteira.

mod common;

use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::{Key, Modifiers};
use pascraft::controller::pascraft_designer::Action;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_messages::Severity;
use pascraft::model::pascraft_text::Pos;

fn errors(window: &Window) -> Vec<String> {
    let messages = window.view.workspace.messages.iter();
    messages.filter(|m| m.severity == Severity::Error).map(|m| m.text.clone()).collect()
}

fn run(window: &mut Window) -> String {
    window.run(Command::Run);
    assert!(errors(window).is_empty(), "{:?}", errors(window));
    let start = Instant::now();
    while window.view.workspace.is_running() {
        if start.elapsed() > Duration::from_secs(20) {
            window.run(Command::Stop); // não deixa o programa aberto
            panic!("o programa não terminou");
        }
        std::thread::sleep(Duration::from_millis(10));
        window.frame(vec![]);
    }
    window.view.workspace.messages.last().unwrap().text.clone()
}

/// Do projeto novo ao programa em execução, passando por um erro.
#[test]
fn builds_fixes_and_runs_a_project() {
    let dir = temp_dir("build");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    window.set("Caption", "Olá");
    window.key(Key::F12);
    assert!(!window.document().show_form);

    // O programa confere o formulário e sai com 42
    let code = window.code();
    let line = code.split('\n').position(|l| l == "implementation").unwrap();
    let end = window.code_at(line, 14);
    window.click(end);
    window.type_text("\ninitialization\n  Halt(Erro);");
    window.run(Command::Compile);
    let work = &window.view.workspace;
    let found = errors(&window).iter().any(|e| e.contains("Identifier not found \"Erro\""));
    assert!(found, "{:?}\n{}\n{}", work.messages, work.status, window.code());
    // O cursor vai para a linha do erro
    assert_eq!(window.document().name(), "unit1.pas");
    let cursor = window.document().buffer.cursor();
    assert_eq!(cursor.line, line + 2);

    window.key(Key::Home);
    window.key_with(Key::End, Modifiers::SHIFT);
    window.type_text("Halt(0);");
    window.run(Command::Compile);
    assert!(errors(&window).is_empty(), "{:?}", errors(&window));
    assert!(dir.join(r"win64\Debug\demo.exe").is_file());

    // Agora o programa de verdade, com o formulário
    let main = dir.join("demo.lpr");
    window.run(Command::Open(dir.join("unit1.pas")));
    // Desfaz só o que foi digitado, até o componente ser o último passo
    while window.code().contains("initialization") {
        window.key_with(Key::Z, Modifiers::COMMAND);
    }
    assert!(window.code().contains("Button1: TButton;"));
    window.run(Command::SaveAll { overwrite: false });
    let source = std::fs::read_to_string(&main).unwrap();
    let check = "  if (Form1.Button1.Caption = 'Olá') and (Form1.Button1.Left = 40) then Halt(42);\r\n  Application.Run;";
    std::fs::write(&main, source.replace("  Application.Run;", check)).unwrap();
    assert_eq!(run(&mut window), "O programa terminou com o código 42.");

    // Mudar só o formulário, logo depois de compilar, também vale
    window.key(Key::F12);
    let button = window.at(60.0, 60.0);
    window.click(button);
    window.set("Caption", "Tchau");
    let source = std::fs::read_to_string(&main).unwrap().replace("Halt(42)", "Halt(42) else Halt(7)");
    std::fs::write(&main, source).unwrap();
    assert_eq!(run(&mut window), "O programa terminou com o código 7.");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Dois cliques no botão, código no evento, e o programa responde ao clique.
#[test]
fn double_click_creates_a_working_event() {
    let dir = temp_dir("event");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    let button = window.at(60.0, 60.0);
    window.double_click(button);
    assert!(!window.document().show_form, "vai para o código");
    assert!(window.lfm().contains("OnClick = Button1Click"));
    window.type_text("Halt(9);");
    assert!(
        window.code().contains(
            "procedure TForm1.Button1Click(Sender: TObject);\nbegin\n  Halt(9);\nend;"
        ),
        "{}",
        window.code()
    );

    // Outra vez: vai para o mesmo método, sem criar outro
    window.key(Key::F12);
    window.double_click(button);
    assert_eq!(window.code().matches("Button1Click").count(), 2);
    let cursor = window.document().buffer.cursor();
    assert_eq!(window.document().buffer.lines()[cursor.line], "  Halt(9);");

    // Eventos com outros parâmetros, no formulário e com nome escolhido
    let link = |name: &str, prop: &str, method: &str| {
        Command::Design(Action::LinkEvent {
            name: name.into(),
            prop: prop.into(),
            method: method.into(),
        })
    };
    window.run(link("", "", ""));
    window.type_text("Button1.Click;");
    window.key(Key::F12);
    window.run(link("Button1", "OnKeyDown", "Tecla"));
    let code = window.code();
    assert!(code.contains("procedure TForm1.Tecla(Sender: TObject; var Key: Word; Shift: TShiftState);"), "{code}");
    window.key(Key::F12);
    window.run(link("Button1", "OnClick", "1x"));
    assert!(window.designer().message.contains("inválido"));
    assert!(!window.code().contains("1x"));

    assert_eq!(run(&mut window), "O programa terminou com o código 9.");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn stops_a_running_program() {
    let dir = temp_dir("stop");
    let mut window = Window::new_project(&dir);
    window.run(Command::Run);
    assert!(errors(&window).is_empty(), "{:?}", errors(&window));
    assert!(window.view.workspace.is_running());
    window.run(Command::Compile);
    assert!(window.view.workspace.status.contains("Pare-o"));
    window.run(Command::Stop);
    assert!(!window.view.workspace.is_running());
    std::fs::remove_file(dir.join(r"win64\Debug\demo.exe")).expect("o programa foi mesmo encerrado");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn edits_with_mouse_and_keyboard() {
    let dir = temp_dir("edit");
    let file = dir.join("a.pas");
    std::fs::write(&file, "begin\r\n  ação := 1;\r\nend.\r\n").unwrap();
    let mut window = Window::open(file.clone());
    let at = window.code_at(1, 6);
    window.click(at);
    assert_eq!(window.document().buffer.cursor(), Pos::new(1, 8), "depois de \"ação\"");
    window.type_text("2");
    window.key(Key::ArrowDown);
    window.key(Key::ArrowUp);
    assert_eq!(window.document().buffer.cursor(), Pos::new(1, 9), "a coluna é lembrada");
    window.key(Key::End);
    window.type_text("\nx;");
    assert_eq!(window.code(), "begin\n  ação2 := 1;\n  x;\nend.\n");
    window.key_with(Key::Home, Modifiers::SHIFT);
    window.key(Key::Backspace);
    window.key_with(Key::Backspace, Modifiers::COMMAND);
    window.run(Command::Save { overwrite: false });
    let saved = std::fs::read(&file).unwrap();
    assert_eq!(String::from_utf8(saved).unwrap().replace("\r\n", "\n"), window.code());

    // Outro programa mudou o arquivo: não grava por cima sem perguntar
    std::fs::write(&file, "do lazarus").unwrap();
    window.type_text("z");
    window.view.workspace.run(Command::Save { overwrite: false });
    assert!(window.view.workspace.conflict.take().is_some());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "do lazarus");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn opens_a_big_file_quickly() {
    let dir = temp_dir("big");
    let file = dir.join("big.pas");
    let text: String = (0..50_000).map(|i| format!("  X{i} := 'texto'; {{ nota }}\n")).collect();
    std::fs::write(&file, text).unwrap();
    let mut window = Window::open(file.clone());
    window.run(Command::GoTo { file, line: 49_000, column: 3 });
    let start = Instant::now();
    for _ in 0..50 {
        window.type_text("a");
    }
    let frame = start.elapsed() / 50;
    println!("quadro com tecla: {frame:?}");
    assert!(frame < Duration::from_millis(100), "{frame:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Evento criado e nunca escrito: some ao salvar, como no Lazarus e no Delphi.
#[test]
fn empty_events_are_removed() {
    let dir = temp_dir("empty");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    let button = window.at(60.0, 60.0);
    window.double_click(button);
    assert!(window.code().contains("Button1Click"));
    window.run(Command::Save { overwrite: false });
    assert!(!window.code().contains("Button1Click"), "{}", window.code());
    assert!(!window.lfm().contains("Button1Click"));
    assert!(!window.view.workspace.any_modified());

    // Com um comentário dentro, fica
    window.key(Key::F12);
    window.double_click(button);
    window.type_text("// depois");
    window.run(Command::Save { overwrite: false });
    assert!(window.code().contains("Button1Click"));
    assert!(window.lfm().contains("OnClick = Button1Click"));
    std::fs::remove_dir_all(dir).unwrap();
}

/// Método apagado do código à mão: o programa ainda precisa abrir.
#[test]
fn links_to_missing_methods_are_removed() {
    let dir = temp_dir("missing");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    let before = window.code();
    window.run(Command::Design(Action::LinkEvent {
        name: String::new(),
        prop: String::new(),
        method: String::new(),
    }));
    window.type_text("Halt(5);");
    window.key(Key::F12);
    let button = window.at(60.0, 60.0);
    window.double_click(button);
    window.type_text("Halt(9);");
    assert!(before.len() < window.code().len());
    // Apaga só o Button1Click; o FormCreate continua
    while window.code().contains("Button1Click") {
        window.key_with(Key::Z, Modifiers::COMMAND);
    }
    assert!(window.lfm().contains("OnClick = Button1Click"));
    assert!(window.code().contains("Halt(5);"));

    assert_eq!(run(&mut window), "O programa terminou com o código 5.");
    assert!(!window.lfm().contains("Button1Click"));
    assert!(window.lfm().contains("OnCreate = FormCreate"));
    let warned = window.view.workspace.messages.iter().any(|m| m.text.contains("Button1Click"));
    assert!(warned, "{:?}", window.view.workspace.messages);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Todos os componentes da paleta em um formulário: o projeto compila e o programa abre.
#[test]
fn every_component_compiles_and_loads() {
    let dir = temp_dir("all");
    let mut window = Window::new_project(&dir);
    let palette = window.designer().palette.clone();
    assert!(palette.len() > 100, "{}", palette.len());
    let mut failed = Vec::new();
    for (index, item) in palette.iter().enumerate() {
        let index = index as i32;
        window.run(Command::Design(Action::Add {
            class: item.class.clone(),
            parent: String::new(),
            left: index % 12 * 40,
            top: index / 12 * 32,
        }));
        if !window.designer().message.is_empty() {
            failed.push(format!("{}: {}", item.class, window.designer().message));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
    window.run(Command::Design(Action::LinkEvent {
        name: String::new(),
        prop: String::new(),
        method: String::new(),
    }));
    window.type_text("Halt(3);");
    assert_eq!(run(&mut window), "O programa terminou com o código 3.");
    std::fs::remove_dir_all(dir).unwrap();
}
