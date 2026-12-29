//! O editor dividido em dois e a página de boas-vindas.

mod common;

use common::{Window, temp_dir};
use eframe::egui::{Key, Modifiers, Pos2};
use pascraft::model::pascraft_project::ProjectKind;
use pascraft::controller::pascraft_workspace::{Command, Split};

fn name(window: &Window, id: Option<u64>) -> String {
    let documents = &window.view.workspace.documents;
    documents.iter().find(|d| Some(d.id) == id).map(|d| d.name()).unwrap_or_default()
}

/// O arquivo de cada lado, da esquerda para a direita.
fn sides(window: &Window) -> (String, String) {
    let split = window.view.workspace.split.expect("dividido");
    let (active, other) = (window.document().name(), name(window, split.other));
    if split.active_right { (other, active) } else { (active, other) }
}

fn pair(left: &str, right: &str) -> (String, String) {
    (left.into(), right.into())
}

fn open_code(window: &mut Window, file: std::path::PathBuf) {
    window.run(Command::Open(file));
    window.run(Command::ShowForm(false));
}

#[test]
fn works_with_two_files_at_once() {
    let dir = temp_dir("dividido");
    let mut window = Window::new_project(&dir);
    window.run(Command::ShowForm(false));
    let ctrl = Modifiers { ctrl: true, command: true, ..Default::default() };

    // Um arquivo só: o outro lado espera o próximo
    window.key_with(Key::Backslash, ctrl);
    window.settle();
    assert_eq!(window.view.workspace.split, Some(Split { other: None, active_right: false }));
    window.run(Command::Open(dir.join("demo.lpr")));
    assert_eq!(sides(&window), pair("unit1.pas", "demo.lpr"));
    assert_eq!(window.document().name(), "demo.lpr");

    // Clicar no lado esquerdo muda o foco e já põe o cursor ali: o que se digita vai para ele
    let right = window.view.editor.origin.unwrap().0;
    window.click(Pos2::new(right.x - 200.0, right.y + 5.0));
    window.settle();
    assert_eq!(window.document().name(), "unit1.pas");
    assert_eq!(sides(&window), pair("unit1.pas", "demo.lpr"), "ninguém troca de lugar");
    let program = window.view.workspace.documents[1].buffer.text();
    window.type_text("// x");
    assert!(window.code().lines().next().unwrap().contains("// x"), "{}", window.code());
    assert_eq!(window.view.workspace.documents[1].buffer.text(), program);

    // A aba do que já está do outro lado só leva o foco para lá; outra troca o lado em uso
    window.run(Command::Activate(1));
    assert_eq!(sides(&window), pair("unit1.pas", "demo.lpr"));
    let unit = window.view.workspace.suggest_unit(false);
    window.run(Command::NewUnit(unit));
    assert_eq!(sides(&window), pair("unit1.pas", "unit2.pas"));

    // Um formulário de um lado e o código do outro
    window.run(Command::FocusOther);
    window.run(Command::ShowForm(true));
    assert_eq!(window.designer().load_error, None);
    assert_eq!(sides(&window), pair("unit1.pas", "unit2.pas"));

    // Fechar um lado deixa o outro sozinho
    window.run(Command::Close(0));
    assert_eq!(window.view.workspace.split, None);
    assert_eq!(window.document().name(), "unit2.pas");
    window.run(Command::Split);
    window.run(Command::Split);
    assert_eq!(window.view.workspace.split, None);
}

#[test]
fn comes_back_divided() {
    let dir = temp_dir("dividido-sessão");
    let config = dir.join("config");
    drop(Window::new_project(&dir));
    let start = || {
        let mut window = Window::with_config(&config);
        window.view.workspace.start_session(None);
        window.settle();
        window
    };
    let mut window = start();
    open_code(&mut window, dir.join("demo.lpi"));
    window.run(Command::Split);
    window.run(Command::Open(dir.join("demo.lpr")));
    window.view.workspace.save_session();
    drop(window);

    let window = start();
    assert_eq!(sides(&window), pair("unit1.pas", "demo.lpr"));
    assert_eq!(window.document().name(), "demo.lpr");
    drop(window);

    // Tirar da lista não apaga nada
    let mut window = start();
    assert_eq!(window.view.workspace.session.recent(), [dir.join("demo.lpi")]);
    window.run(Command::ForgetProject(dir.join("demo.lpi")));
    assert!(window.view.workspace.session.recent().is_empty());
    assert!(dir.join("demo.lpi").is_file());
}

#[test]
fn the_welcome_tab_does_not_get_in_the_way() {
    let dir = temp_dir("boas-vindas");
    let mut window = Window::with_config(&dir.join("config"));
    window.settle();
    let ctrl = Modifiers { ctrl: true, command: true, ..Default::default() };
    window.key_with(Key::W, ctrl);
    window.settle();
    window.run(Command::NewProject(dir.join("demo.lpi"), ProjectKind::Window));
    assert!(window.view.workspace.documents.len() == 1 && window.designer().load_error.is_none());
    // Com ela na tela, fechar fecha a aba, e não o arquivo que está atrás
    window.view.show_welcome();
    window.settle();
    window.key_with(Key::W, ctrl);
    window.settle();
    assert_eq!(window.view.workspace.documents.len(), 1);
    window.add("TButton", 40.0, 48.0);
}
