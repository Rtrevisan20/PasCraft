//! A paleta pelo teclado e arrastando, a janela da fonte, os formulários do projeto e o Alt+F11.

mod common;

use std::fs;
use std::time::Duration;

use common::{Window, temp_dir};
use eframe::egui::{Event, Key, Modifiers, vec2};
use pascraft::controller::pascraft_designer::Action;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_layout::Panel;
use pascraft::model::pascraft_messages::Severity;
use pascraft::model::pascraft_project::{NewForm, NewUnit};
use pascraft::model::pascraft_uses::Section;

const CTRL_ALT: Modifiers = Modifiers { ctrl: true, command: true, alt: true, shift: false, mac_cmd: false };

fn new_form(window: &mut Window, unit: &str, name: &str, auto_create: bool) {
    let form = NewForm { name: name.into(), origin: None, auto_create, module: false };
    window.run(Command::NewUnit(NewUnit { unit: unit.into(), form: Some(form) }));
    window.settle();
}

#[test]
fn places_components_with_the_keyboard_and_by_dragging() {
    let mut window = Window::new_project(&temp_dir("paleta-teclado"));
    window.settle();
    window.run(Command::ShowForm(false));
    window.settle();
    // Do código, o atalho abre o formulário e a busca da paleta
    window.key_with(Key::P, CTRL_ALT);
    window.settle();
    assert!(window.document().show_form);
    window.type_text("memo");
    window.key(Key::Enter);
    window.key(Key::Enter);
    window.settle();
    assert_eq!(window.designer().design.selected, "Memo1", "{}", window.designer().message);
    // De novo, em outro lugar
    window.key(Key::Enter);
    window.settle();
    assert_ne!(window.position("Memo1"), window.position("Memo2"));

    window.run(Command::Design(Action::Select(String::new())));
    window.settle();
    window.key_with(Key::P, CTRL_ALT);
    for _ in 0..4 {
        window.key(Key::Backspace);
    }
    window.type_text("checkb");
    window.settle();
    let from = window.find_text("CheckBox").expect("a paleta mostra o CheckBox");
    let to = window.at(40.0, 160.0);
    window.frame(vec![Event::PointerMoved(from)]);
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(from + vec2(12.0, 0.0))]);
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    window.settle();
    assert_eq!(window.position("CheckBox1"), (40, 160));
    // Clicar em um e depois no formulário continua valendo
    window.click(from);
    let place = window.at(40.0, 200.0);
    window.click(place);
    assert_eq!(window.position("CheckBox2"), (40, 200));
    // Soltar fora do formulário não cria nada, nem depois
    window.frame(vec![Event::PointerMoved(from)]);
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(from + vec2(12.0, 0.0))]);
    window.button(eframe::egui::pos2(5.0, 5.0), false);
    window.settle();
    window.frame(vec![Event::PointerMoved(to)]);
    window.settle();
    assert!(window.designer().design.find("CheckBox3").is_none());
}

#[test]
fn chooses_a_font_in_one_undo_step() {
    let mut window = Window::new_project(&temp_dir("fonte"));
    window.settle();
    window.add("TButton", 40.0, 40.0);
    window.settle();
    let before = window.lfm();
    let filter = window.find_text("Filtrar").unwrap();
    window.click(filter);
    window.type_text("font");
    window.settle();
    assert!(window.find_text("Padrão, 9").is_some(), "a fonte no Inspetor");
    let at = window.find_text("...").expect("o botão da fonte no Inspetor");
    window.click(at);
    for text in ["Negrito", "Sublinhado", "16"] {
        let at = window.find_text(text).unwrap_or_else(|| panic!("{text} na janela da fonte"));
        window.click(at);
    }
    // A amostra usa a fonte de verdade, lida em outra thread
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(50));
        window.frame(vec![]);
    }
    window.key(Key::Enter);
    window.settle();
    let lfm = window.lfm();
    assert!(lfm.contains("Font.Style = [fsBold, fsUnderline]"), "{lfm}");
    assert!(window.find_text("Padrão, 16").is_some(), "{lfm}");
    window.run(Command::Design(Action::Undo));
    window.settle();
    assert_eq!(window.lfm(), before);
}

#[test]
fn chooses_which_forms_the_program_creates() {
    let dir = temp_dir("formularios-do-projeto");
    let mut window = Window::new_project(&dir);
    window.settle();
    new_form(&mut window, "View.Clientes", "ViewClientes", false);
    new_form(&mut window, "uLogin", "ViewLogin", true);
    let program = || fs::read_to_string(dir.join("demo.lpr")).unwrap();
    assert!(!program().contains("TViewClientes") && program().contains("TViewLogin"));

    window.key_with(Key::F11, Modifiers { ctrl: true, command: true, shift: true, ..Modifiers::NONE });
    let page = window.find_text("Formulários").expect("a página dos formulários");
    window.click(page);
    let forms = &mut window.view.project_options.draft.as_mut().unwrap().forms;
    forms.set_main("TViewLogin");
    let at = window.find_text("ViewClientes").unwrap();
    window.click(at);
    let at = window.find_text("<").unwrap();
    window.click(at);
    let at = window.find_text("Salvar opções").unwrap();
    window.click(at);
    window.settle();
    assert_eq!(window.view.workspace.status, "Opções do projeto salvas.");
    let created: Vec<String> = window.view.workspace.created_forms().into_iter().map(|f| f.1).collect();
    assert_eq!(created, ["ViewLogin", "Form1", "ViewClientes"], "{}", program());
    assert_eq!(program().matches("View.Clientes").count(), 1, "{}", program());

    window.run(Command::SetForms(vec![("TViewLogin".into(), "ViewLogin".into())]));
    assert_eq!(program().matches("CreateForm").count(), 1, "{}", program());
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().all(|m| m.severity != Severity::Error), "{messages:?}");
}

#[test]
fn uses_a_unit_of_the_project() {
    let mut window = Window::new_project(&temp_dir("usar-unit"));
    window.settle();
    for name in ["View.Clientes", "Model.Clientes", "Model.Pedidos"] {
        window.run(Command::NewUnit(NewUnit { unit: name.into(), form: None }));
    }
    window.settle();
    window.key_with(Key::F11, Modifiers::ALT);
    assert!(window.find_text("Model.Pedidos").is_none(), "a própria unit não entra");
    window.type_text("model cli");
    assert!(window.find_text("View.Clientes").is_none());
    window.view.use_unit.section = Section::Implementation;
    window.key(Key::Enter);
    window.settle();
    let code = window.code();
    let (interface, implementation) = code.split_once("implementation").unwrap();
    assert!(implementation.contains("Model.Clientes") && !interface.contains("Clientes"), "{code}");
    // O que já está no uses sai da lista
    window.key_with(Key::F11, Modifiers::ALT);
    assert!(window.view.use_unit.draft.is_some());
    window.type_text("clientes");
    window.key(Key::Enter);
    window.settle();
    assert!(window.code().contains("View.Clientes"), "{}", window.code());
}

#[test]
fn the_search_gets_the_keyboard_in_a_hidden_palette() {
    let mut window = Window::new_project(&temp_dir("paleta-recolhida"));
    window.settle();
    for group in &mut window.view.workspace.options.options.layout.groups {
        group.hidden |= group.panels.contains(&Panel::Palette);
    }
    window.settle();
    for from_code in [true, false] {
        window.run(Command::ShowForm(!from_code));
        window.settle();
        window.key_with(Key::P, CTRL_ALT);
        window.settle();
        assert_eq!(window.view.dock.over, Some(Panel::Palette));
        window.type_text("memo");
        window.key(Key::Enter);
        window.key(Key::Enter);
        window.settle();
        let wanted = if from_code { "Memo1" } else { "Memo2" };
        assert_eq!(window.designer().design.selected, wanted, "{}", window.designer().message);
        window.key(Key::ArrowUp);
        for _ in 0..4 {
            window.key(Key::Backspace);
        }
        window.key(Key::Escape);
        assert_eq!(window.view.dock.over, None);
    }
}
