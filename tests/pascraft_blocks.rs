//! Recolher rotinas e os trechos prontos, no editor de verdade.

mod common;

use std::fs;

use common::{Window, temp_dir};
use eframe::egui::{Event, Key, Modifiers, vec2};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_templates::Template;

const CODE: &str = "unit Rotinas;\ninterface\nimplementation\n\nprocedure Um;\nbegin\n  Writeln(1);\n  \
                    Writeln(2);\nend;\n\nprocedure Dois;\nbegin\n  \nend;\n\nend.\n";

fn open(name: &str) -> Window {
    let dir = temp_dir(name);
    fs::write(dir.join("rotinas.pas"), CODE).unwrap();
    Window::open(dir.join("rotinas.pas"))
}

#[test]
fn folds_a_routine() {
    let mut window = open("recolher");
    window.settle();
    let total = window.view.editor.rows.total();
    // A caixa fica entre os números e o texto
    let on_box = window.code_at(4, 0) - vec2(10.0, 0.0);
    window.click(on_box);
    assert_eq!(window.document().buffer.folded, [4]);
    assert_eq!(window.view.editor.rows.total(), total - 4);
    assert!(window.view.workspace.breakpoints.is_empty());
    // As setas passam por cima do que está escondido
    window.click(window.code_at(4, 3));
    window.key(Key::ArrowDown);
    assert_eq!(window.document().buffer.cursor().line, 9);
    // Uma linha nova antes leva a rotina recolhida junto
    window.click(window.code_at(3, 0));
    window.key(Key::Enter);
    assert_eq!(window.document().buffer.folded, [5]);
    assert_eq!(window.view.editor.rows.total(), total - 3);
    window.key_with(Key::Z, Modifiers::COMMAND);
    // Ir para dentro dela abre
    window.run(Command::GoTo { file: window.document().path.clone(), line: 7, column: 3 });
    window.settle();
    assert!(window.document().buffer.folded.is_empty());
    // Pelo teclado, com o cursor dentro: ele vai para a primeira linha
    window.key_with(Key::K, Modifiers { shift: true, ..Modifiers::COMMAND });
    assert_eq!(window.document().buffer.folded, [4]);
    assert_eq!(window.document().buffer.cursor().line, 4);
    window.run(Command::ToggleFolds);
    assert!(window.document().buffer.folded.is_empty());
    window.run(Command::ToggleFolds);
    window.settle();
    assert_eq!(window.document().buffer.folded, [4, 10]);
    // Os três pontos também abrem
    let more = window.code_at(4, 15);
    window.click(more);
    assert_eq!(window.document().buffer.folded, [10]);
}

#[test]
fn completes_blocks_and_walks_the_fields() {
    let mut window = open("trechos");
    window.settle();
    window.click(window.code_at(12, 2));
    window.type_text("try\nA;");
    assert!(window.code().contains("begin\n  try\n    A;\n  finally\n    \n  end;\nend;"), "{}", window.code());
    window.key_with(Key::Z, Modifiers::COMMAND);
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert!(window.code().contains("begin\n  try\nend;"), "um passo só\n{}", window.code());
    window.type_text("e");
    window.key(Key::Tab);
    assert_eq!(window.document().buffer.selected_text(), "E");
    window.type_text("Erro");
    window.key(Key::Tab);
    assert_eq!(window.document().buffer.selected_text(), "Exception");
    window.type_text("EAbort");
    window.key(Key::Tab);
    window.type_text("B;");
    let wanted = "  try\n    B;\n  except\n    on Erro: EAbort do\n      \n  end;\nend;";
    assert!(window.code().contains(wanted), "{}", window.code());
    // Depois do último campo, Tab volta a ser um recuo
    window.key(Key::Tab);
    assert!(window.code().contains("    B;  \n"), "{}", window.code());
    // Nada muda em um bloco que já tem o fim
    let before = window.code();
    window.click(window.code_at(11, 5));
    window.key(Key::Enter);
    assert_eq!(window.code().len(), before.len() + 1);
    window.frame(vec![Event::Text(" ".into())]);
}

#[test]
fn formats_the_code() {
    let mut window = open("formatar");
    window.settle();
    window.click(window.code_at(6, 2));
    window.key(Key::Home);
    window.type_text("IF A=1 then begin\nB(1,2);\nend;\n");
    window.run(Command::ToggleBreakpoint(Some(9)));
    let before = window.code();
    // Pergunta antes, e "não" deixa tudo como está
    window.key_with(Key::D, Modifiers::COMMAND);
    assert!(window.find_text("Não perguntar de novo").is_some());
    let no = window.find_text("Não").unwrap();
    window.click(no);
    assert!(window.view.format.draft.is_none() && window.code() == before);
    window.key_with(Key::D, Modifiers::COMMAND);
    let never = window.find_text("Não perguntar de novo").unwrap();
    window.click(never);
    window.key(Key::Enter);
    let wanted = "begin\n  if A = 1 then\n  begin\n    B(1, 2);\n  end;\n  Writeln(1);\n";
    assert!(window.code().contains(wanted), "{}", window.code());
    let line = window.view.workspace.breakpoints[0].line;
    assert_eq!(window.code().lines().nth(line - 1), Some("  Writeln(1);"), "o ponto de parada acompanha");
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_eq!(window.code(), before, "um passo só");
    // Sem perguntar, e só o que está selecionado
    let at = window.code().lines().position(|l| l.contains("B(1,2)")).unwrap();
    let place = window.code_at(at, 0);
    window.click(place);
    window.key_with(Key::ArrowDown, Modifiers::SHIFT);
    window.key_with(Key::D, Modifiers::COMMAND);
    assert!(window.view.format.draft.is_none());
    assert!(window.code().contains("B(1, 2);") && window.code().contains("A=1"), "{}", window.code());
    // Um bloco aberto: nada muda
    window.key_with(Key::Z, Modifiers::COMMAND);
    window.click(window.code_at(3, 0));
    window.type_text("begin");
    let broken = window.code();
    window.key_with(Key::D, Modifiers::COMMAND);
    assert_eq!(window.code(), broken);
    assert!(window.view.workspace.status.contains("não foi formatado"), "{}", window.view.workspace.status);
}

#[test]
fn inserts_templates_from_the_list() {
    let mut window = open("templates");
    window.settle();
    let own = Template {
        name: "libera".into(),
        description: "Cria e libera".into(),
        code: "|L| := |TStringList|.Create;\ntry\n  |\nfinally\n  |L|.Free;\nend;".into(),
    };
    window.view.workspace.options.options.templates.push(own);
    window.click(window.code_at(12, 2));
    window.key_with(Key::J, Modifiers::COMMAND);
    let list = window.view.editor.completion.as_ref().expect("a lista dos templates");
    assert_eq!(list.selected().unwrap().name, "arrayc", "todos, na ordem do nome");
    window.type_text("lib");
    window.key(Key::Enter);
    assert_eq!(window.document().buffer.selected_text(), "L");
    window.type_text("Nomes");
    window.key(Key::Tab);
    assert_eq!(window.document().buffer.selected_text(), "TStringList");
    window.key(Key::Tab);
    window.type_text("A;");
    let wanted = "  Nomes := TStringList.Create;\n  try\n    A;\n  finally\n    Nomes.Free;\n  end;\nend;";
    assert!(window.code().contains(wanted), "{}", window.code());
    // Um nome já escrito não passa pela lista
    window.type_text("\ntrye");
    window.key_with(Key::J, Modifiers::COMMAND);
    assert!(window.view.editor.completion.is_none());
    assert_eq!(window.document().buffer.selected_text(), "E");
}
