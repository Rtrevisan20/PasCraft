//! Procurar, substituir e continuar de onde parou.

mod common;

use std::path::Path;

use common::{Window, temp_dir};
use eframe::egui::{Key, Modifiers};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_search::Query;
use pascraft::model::pascraft_text::Pos;

fn query(text: &str) -> Query {
    Query { text: text.into(), whole_word: true, ..Default::default() }
}

fn status(window: &Window) -> &str {
    &window.view.workspace.status
}

fn selected(window: &Window) -> (usize, String) {
    let buffer = &window.document().buffer;
    (buffer.cursor().line, buffer.selected_text())
}

#[test]
fn finds_and_replaces_in_the_file() {
    let dir = temp_dir("achar");
    let file = dir.join("teste.pas");
    std::fs::write(&file, "program a;\nvar Nome: String;\nbegin\n  nome := Nome;\nend.\n").unwrap();
    let mut window = Window::open(file);
    window.settle();
    let start = window.code_at(0, 0);
    window.click(start);
    window.key_with(Key::R, Modifiers::COMMAND);
    assert!(window.view.find.open && window.view.find.replacing);
    window.type_text("nome");
    window.key(Key::Enter);
    assert_eq!(selected(&window), (1, "Nome".into()));
    window.key(Key::F3);
    assert_eq!(selected(&window), (3, "nome".into()));
    window.key_with(Key::F3, Modifiers::SHIFT);
    assert_eq!(selected(&window), (1, "Nome".into()));
    assert_eq!(window.code().matches("nome").count(), 1, "a busca não digita no código");

    // Esc fecha, e F3 continua a mesma busca
    window.key(Key::Escape);
    window.frame(vec![]);
    assert!(!window.view.find.open);
    window.key(Key::F3);
    assert_eq!(selected(&window), (3, "nome".into()));
    window.view.find.query.match_case = true;
    window.key(Key::F3);
    assert_eq!(selected(&window), (3, "nome".into()), "só uma com minúscula");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn searches_the_whole_project() {
    let dir = temp_dir("no projeto");
    let mut window = Window::new_project(&dir);
    window.settle();
    let extra = dir.join("extra.pas");
    let code = "unit extra;\ninterface\nvar Conta: Integer; // conta\nimplementation\nend.\n";
    std::fs::write(&extra, code).unwrap();
    std::fs::write(dir.join("ruim.inc"), b"\xFF\xFE conta").unwrap();
    // O que está na tela vale mais do que o arquivo
    window.run(Command::ShowForm(false));
    window.frame(vec![]);
    let start = window.code_at(0, 0);
    window.click(start);
    window.type_text("// conta\n");
    let unit = window.document().path.clone();

    window.run(Command::SearchProject(query("CONTA")));
    window.settle();
    let results = window.view.workspace.search.results.clone().unwrap();
    assert_eq!((results.total, results.files.len(), results.skipped.len()), (3, 2, 1));
    let file = results.files.iter().find(|f| f.path == extra).unwrap();
    assert_eq!((file.found[1].before.as_str(), file.found[1].line), ("var Conta: Integer; // ", 2));
    window.run(Command::Select { file: extra.clone(), from: Pos::new(2, 4), to: Pos::new(2, 9) });
    window.frame(vec![]);
    assert_eq!(selected(&window), (2, "Conta".into()));
    window.run(Command::Back);
    assert_eq!(window.document().path, unit);
    let index = window.view.workspace.documents.iter().position(|d| d.path == extra).unwrap();
    window.run(Command::Close(index));

    window.run(Command::ReplaceInProject { query: query("conta"), with: "Saldo".into() });
    assert!(status(&window).starts_with("3 trocas em 2 arquivos, ainda sem salvar."), "{}", status(&window));
    assert_eq!(window.document().path, unit, "continua no mesmo arquivo");
    assert_eq!(std::fs::read_to_string(&extra).unwrap(), code, "nada foi gravado");
    let opened = window.view.workspace.documents.iter_mut().find(|d| d.path == extra).unwrap();
    assert!(opened.buffer.text().contains("var Saldo: Integer; // Saldo"));
    opened.buffer.undo();
    assert_eq!(opened.buffer.text(), code);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

fn start(config: &Path) -> Window {
    let mut window = Window::with_config(config);
    window.view.workspace.start_session(None);
    window.settle();
    window
}

#[test]
fn continues_where_it_stopped() {
    let dir = temp_dir("sessão");
    let config = dir.join("config");
    drop(Window::new_project(&dir));
    let project = dir.join("demo.lpi");
    let mut window = start(&config);
    assert!(window.view.workspace.documents.is_empty(), "a primeira vez começa vazia");
    window.run(Command::Open(project.clone()));
    window.settle();
    assert!(window.document().show_form);
    let main = dir.join("demo.lpr");
    window.run(Command::Open(main.clone()));
    window.settle();
    window.run(Command::GoTo { file: main.clone(), line: 3, column: 1 });
    window.run(Command::ToggleBreakpoint(None));
    window.run(Command::AddWatch("Self".into()));
    window.view.workspace.save_session();

    // Um arquivo solto em outra janela da IDE não apaga o projeto da lista
    let loose = dir.join("solto.pas");
    std::fs::write(&loose, "program solto;\nbegin\nend.\n").unwrap();
    drop(window);

    let mut window = start(&config);
    let workspace = &window.view.workspace;
    assert_eq!(workspace.project.as_ref().unwrap().file, project);
    assert_eq!(workspace.documents.len(), 2);
    assert!(workspace.documents[0].show_form, "o formulário continua à mostra");
    assert_eq!(window.document().path, main);
    assert_eq!(window.document().buffer.cursor(), Pos::new(2, 0));
    assert_eq!((workspace.breakpoints[0].line, workspace.watches.len()), (3, 1));
    assert_eq!(workspace.session.recent(), std::slice::from_ref(&project));
    // Voltar para o formulário liga o designer
    window.run(Command::Activate(0));
    window.settle();
    assert!(window.view.workspace.designer.palette.len() > 50);

    // Um arquivo apagado fica de fora, e os outros abrem
    window.view.workspace.save_session();
    drop(window);
    std::fs::rename(&main, dir.join("outro.txt")).unwrap();
    let window = start(&config);
    assert!(window.view.workspace.documents.iter().all(|d| d.path != main));
    drop(window);

    // Sem querer reabrir
    let mut window = Window::with_config(&config);
    window.view.workspace.options.options.reopen = false;
    window.view.workspace.start_session(None);
    assert!(window.view.workspace.documents.is_empty());
    drop(window);
    let mut window = Window::with_config(&config);
    window.view.workspace.start_session(Some(loose.clone()));
    window.settle();
    assert_eq!(window.document().path, loose);
    window.view.workspace.save_session();
    assert_eq!(window.view.workspace.session.recent(), [project]);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O menu do botão direito, com o que foi copiado para o Windows.
#[test]
fn the_right_button_edits_the_text() {
    let dir = temp_dir("menu do editor");
    let file = dir.join("a.pas");
    std::fs::write(&file, "unit a;\nzebra\n\u{e1}gua\nbola\nend.\n").unwrap();
    let mut window = Window::open(file);
    window.settle();
    let choose = |window: &mut Window, line: usize, text: &str| {
        let at = window.code_at(line, 1);
        window.right_click(at);
        window.settle();
        let item = window.find_text(text).unwrap_or_else(|| panic!("{text}"));
        window.button(item, true);
        window.button(item, false);
    };
    let select = |window: &mut Window, from: Pos, to: Pos| {
        let index = window.view.workspace.active.unwrap();
        window.view.workspace.documents[index].buffer.select(from, to);
    };
    select(&mut window, Pos::new(1, 0), Pos::new(4, 0));
    choose(&mut window, 2, "Ordenar linhas");
    assert_eq!(window.code(), "unit a;\n\u{e1}gua\nbola\nzebra\nend.\n");

    // Colar pede o texto ao Windows, que chega no quadro seguinte
    choose(&mut window, 0, "Colar");
    window.frame(vec![eframe::egui::Event::Paste("X".into())]);
    assert!(window.code().starts_with("uXnit a;"), "{}", window.code());
    window.key_with(Key::Z, Modifiers::COMMAND);

    // Fora da seleção, o cursor vai para onde está o mouse
    choose(&mut window, 0, "Procurar...");
    window.settle();
    assert_eq!(window.document().buffer.cursor(), Pos::new(0, 1));
    assert!(window.view.find.open);
    window.key(Key::Escape);

    let at = window.code_at(1, 1);
    window.click(at);
    select(&mut window, Pos::new(1, 0), Pos::new(2, 0));
    let output = window.frame_output(vec![eframe::egui::Event::Copy]);
    let texts = output.platform_output.commands.iter().filter_map(|c| match c {
        eframe::egui::OutputCommand::CopyText(text) => Some(text.as_str()),
        _ => None,
    });
    assert_eq!(texts.collect::<Vec<_>>(), ["\u{e1}gua\r\n"]);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Sem este recurso do egui, copiar e colar só funciona dentro da IDE.
#[test]
fn talks_to_the_clipboard_of_windows() {
    let lock = include_str!("../Cargo.lock");
    assert!(lock.contains("name = \"arboard\"") && lock.contains("name = \"webbrowser\""));
}
