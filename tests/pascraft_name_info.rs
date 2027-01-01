//! Testes da janelinha com a declaração do nome em que o mouse para, com a IDE inteira.

mod common;

use common::{Window, temp_dir};
use eframe::egui::{Event, Key, Pos2};
use pascraft::controller::pascraft_workspace::Command;

const TOOLS: &str = "unit Tools;\n{$mode objfpc}{$H+}\ninterface\n\n/// <summary>Soma dois números</summary>\n\
/// <param name=\"A\">O primeiro</param>\nfunction Soma(A, B: Integer): Integer;\nfunction Dobro(A: Integer): Integer;\n\n\
implementation\n\nfunction Soma(A, B: Integer): Integer;\nbegin\n  Result := A + B;\nend;\n\n\
// Duas vezes o valor\nfunction Dobro(A: Integer): Integer;\nbegin\n  Result := A * 2;\nend;\n\nend.\n";
const MAIN: &str = "program demo;\n{$mode objfpc}{$H+}\nuses SysUtils, Tools;\nvar\n  // O resultado\n  Total: Integer;\n\
begin\n  Total := Soma(1, 2);\n  WriteLn(IntToStr(Dobro(Total)));\nend.\n";

/// O CraftDAC se explica, mesmo em um programa solto que só o acha pela biblioteca das Opções.
#[test]
fn shows_the_help_of_the_components() {
    let dir = temp_dir("ajuda do CraftDAC");
    let code = "program demo;\n{$mode objfpc}{$H+}\nuses CraftDAC.DB;\nvar\n  Q: TCDQuery;\nbegin\n  \
                Q.Open('select 1 where 1 = :a', [1]);\n  Q.Open([1]);\nend.\n";
    std::fs::write(dir.join("demo.lpr"), code).unwrap();
    let mut window = Window::with_config(&dir.join("config"));
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("componentes/CraftDAC");
    window.view.workspace.options.options.library = vec![folder];
    window.run(Command::Open(dir.join("demo.lpr")));
    window.settle();
    for (line, start) in [(6, "Abre a consulta com este SQL e os valores"), (7, "Abre a consulta com o SQL que já está")] {
        let at = window.code_at(line, 5);
        rest(&mut window, at);
        let info = window.view.workspace.name_info.as_ref().and_then(|i| i.info.clone()).expect("informação");
        assert!(info.comment.starts_with(start) && info.comment.contains("AValues: "), "{info:?}");
        assert!(window.find_text(&info.comment).is_some());
    }
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O mouse vai até o ponto e fica parado.
fn rest(window: &mut Window, at: Pos2) {
    window.frame(vec![Event::PointerMoved(at)]);
    for _ in 0..12 {
        window.frame(vec![]);
    }
    window.settle();
    window.frame(vec![]);
    window.frame(vec![]);
}

#[test]
fn shows_what_a_name_is() {
    let dir = temp_dir("informacao do nome");
    std::fs::write(dir.join("tools.pas"), TOOLS).unwrap();
    std::fs::write(dir.join("demo.lpr"), MAIN).unwrap();
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::Open(dir.join("demo.lpr")));
    window.settle();
    let point = |window: &Window, line: usize, name: &str| {
        let column = MAIN.lines().nth(line).unwrap().find(name).unwrap();
        window.code_at(line, column + 1)
    };

    // De outra unit: a declaração, o comentário e o lugar
    let at = point(&window, 7, "Soma");
    window.frame(vec![Event::PointerMoved(at)]);
    window.frame(vec![]);
    assert!(window.find_text("tools.pas (7)").is_none(), "só depois de o mouse parar");
    rest(&mut window, at);
    for text in ["function Soma(A, B: Integer): Integer", "Soma dois números\nA: O primeiro", "tools.pas (7)"] {
        assert!(window.find_text(text).is_some(), "{text}: {:?}", window.view.workspace.name_info);
    }

    // O comentário que está só junto do corpo, em outra unit
    let at = point(&window, 8, "Dobro");
    rest(&mut window, at);
    assert!(window.find_text("Duas vezes o valor").is_some() && window.find_text("tools.pas (8)").is_some());
    assert!(window.find_text("tools.pas (7)").is_none(), "uma por vez");

    for (line, name, texts) in [
        (7, "Total", ["var Total: Integer", "O resultado", "demo.lpr (6)"]),
        (2, "Tools", ["unit tools", "tools.pas", ""]),
        (8, "WriteLn", ["procedure WriteLn(X, ...)", "Faz parte do compilador", ""]),
    ] {
        let at = point(&window, line, name);
        rest(&mut window, at);
        for text in texts.into_iter().filter(|t| !t.is_empty()) {
            assert!(window.find_text(text).is_some(), "{name}, {text}: {:?}", window.view.workspace.name_info);
        }
    }

    // Da biblioteca do FPC
    let at = point(&window, 8, "IntToStr");
    rest(&mut window, at);
    let info = window.view.workspace.name_info.as_ref().and_then(|i| i.info.clone()).unwrap();
    assert!(info.declaration.starts_with("function IntToStr(") && info.line > 0, "{info:?}");
    assert!(window.find_text(&info.declaration).is_some());

    // Usar o teclado esconde, e com o mouse parado ela não volta
    let at = point(&window, 7, "Total");
    rest(&mut window, at);
    assert!(window.find_text("demo.lpr (6)").is_some());
    window.key(Key::ArrowDown);
    for _ in 0..20 {
        window.frame(vec![]);
    }
    assert!(window.find_text("demo.lpr (6)").is_none());

    // Fora de um nome não há nada, e a opção desliga
    let blank = window.code_at(7, 40);
    rest(&mut window, blank);
    assert!(window.find_text("demo.lpr (6)").is_none());
    window.view.workspace.options.options.editor.name_info = false;
    rest(&mut window, at);
    assert!(window.find_text("demo.lpr (6)").is_none());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
