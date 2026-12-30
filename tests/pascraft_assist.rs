//! Autocompletar, ir para a declaração e erros durante a digitação, com o FPC e a LCL de verdade.

mod common;

use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::{self, Event, Key, Modifiers, vec2};
use pascraft::controller::pascraft_assistant::Question;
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
    // A propriedade já vem com o :=, e quem o escreve de novo não o repete
    assert!(window.code().contains("\n  Button1.Caption := \n"), "{}", window.code());
    for text in [":", "=", " ", "'Oi.';"] {
        window.type_text(text);
    }
    window.settle();
    assert!(selected(&window).is_none(), "dentro de um texto não há o que completar");
    assert!(window.code().contains("\n  Button1.Caption := 'Oi.';\n"), "{}", window.code());

    // Um ponto quer o que há dentro dela
    window.type_text("\nButton1.capt");
    window.settle();
    window.key(Key::Enter);
    window.type_text(".");
    window.settle();
    assert!(window.code().contains("\n  Button1.Caption.\n"), "{}", window.code());
    window.key(Key::Escape);
    for _ in 0.."Button1.Caption.".len() {
        window.key(Key::Backspace);
    }
    // Em uma condição vai só o nome, e um objeto da propriedade também
    window.type_text("if Button1.capt");
    window.settle();
    window.key(Key::Enter);
    window.type_text(" = '' then Button1.Fon");
    window.settle();
    window.key(Key::Enter);
    assert!(window.code().contains("\n  if Button1.Caption = '' then Button1.Font\n"), "{}", window.code());
    window.type_text(";");
    window.type_text("\nShowMess");
    window.key_with(Key::Space, Modifiers::COMMAND);
    assert_eq!(selected(&window).as_deref(), Some("ShowMessage"));
    window.key(Key::Escape);
    assert!(selected(&window).is_none());
    // Para quem tem outro programa usando o Ctrl+Espaço
    window.key_with(Key::Space, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(selected(&window).as_deref(), Some("ShowMessage"));
    window.key(Key::Escape);
    window.key_with(Key::Space, Modifiers::COMMAND);
    window.key(Key::ArrowDown);
    let second = selected(&window).unwrap();
    assert_ne!(second, "ShowMessage");
    window.key(Key::ArrowUp);
    window.key(Key::Tab);
    // O nome vem com os parênteses e as aspas, e escrever o fim passa por cima do que já está lá
    assert!(window.code().contains("\n  ShowMessage('');\n"), "{}", window.code());
    window.type_text("a');\nSelf.cl");
    window.settle();
    assert!(selected(&window).is_some());
    window.type_text("ose");
    // Close não recebe nada: Enter põe o ; e quebra a linha
    window.key(Key::Enter);
    let code = window.code();
    assert!(code.contains("\n  ShowMessage('a');\n  Self.Close;\n  \n"), "{code}");
    window.key(Key::Backspace);
    // Apagar o ponto fecha a lista
    window.type_text("\nSelf.");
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

    // A verificação do Unit1 termina antes: a da LCL não pode começar
    check(&mut window);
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
    let line = find(&window, "Captio").line + 1;
    window.view.workspace.run(Command::GoTo { file: dir.join("unit1.pas"), line, column: 1 });
    window.settle();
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

/// O que Ctrl+Espaço traz depois de `text`, escrito no fim de `Form1Create`.
fn completes(window: &mut Window, file: &std::path::Path, text: &str) -> usize {
    window.run(Command::Open(file.to_owned()));
    let line = window.code().lines().position(|l| l.contains("begin")).unwrap() + 2;
    window.run(Command::GoTo { file: file.to_owned(), line, column: 1 });
    let index = window.view.workspace.active.unwrap();
    window.view.workspace.documents[index].buffer.insert(text);
    window.view.workspace.run(Command::Ask(Question::Complete));
    let start = Instant::now();
    let found = loop {
        window.view.workspace.poll();
        if let Some((_, completion)) = window.view.workspace.completion.take() {
            break completion.items.len();
        }
        assert!(start.elapsed() < Duration::from_secs(60), "sem resposta");
        std::thread::sleep(Duration::from_millis(5));
    };
    window.view.workspace.documents[index].buffer.undo();
    found
}

/// Units que mudam de nome, aparecem no disco ou são reabertas não deixam a lista vazia.
#[test]
fn completion_follows_the_units_of_the_project() {
    let dir = temp_dir("assist-units");
    let mut window = Window::new_project(&dir);
    let main = dir.join("unit1.pas");
    let unit = |name: &str, field: &str| {
        format!("unit {name};\n{{$mode objfpc}}{{$H+}}\ninterface\ntype\n  TLoja = class\n    {field}: TObject;\n  \
                 end;\nvar\n  Loja: TLoja;\nimplementation\nend.\n")
    };
    let edit = |window: &mut Window, old: &str, new: &str| {
        let index = window.view.workspace.active.unwrap();
        let text = window.code().replacen(old, new, 1);
        let buffer = &mut window.view.workspace.documents[index].buffer;
        buffer.select_all();
        buffer.insert(&text);
    };
    window.run(Command::Open(main.clone()));
    edit(&mut window, "{$R *.lfm}", "{$R *.lfm}\n\nprocedure Teste;\nbegin\n\nend;");
    edit(&mut window, "Dialogs;", "Dialogs, ULoja;");
    assert_eq!(completes(&mut window, &main, "Loja."), 0, "a unit ainda não existe");

    // Copiada para a pasta por fora da IDE
    std::fs::write(dir.join("uloja.pas"), unit("ULoja", "Dono")).unwrap();
    assert!(completes(&mut window, &main, "Loja.") > 1);

    // Reaberta e mudada: a contagem das mudanças recomeça
    for field in ["Primeiro", "Segundo"] {
        window.run(Command::Open(dir.join("uloja.pas")));
        edit(&mut window, "Dono", field);
        assert!(completes(&mut window, &main, &format!("Loja.{field}.")) > 1, "{field}");
        let documents = &window.view.workspace.documents;
        let index = documents.iter().position(|d| d.name() == "uloja.pas").unwrap();
        window.run(Command::Close(index));
    }

    // Trocou de nome, e está fechada
    std::fs::rename(dir.join("uloja.pas"), dir.join("umercado.pas")).unwrap();
    std::fs::write(dir.join("umercado.pas"), unit("UMercado", "Dono")).unwrap();
    window.run(Command::Open(main.clone()));
    edit(&mut window, "ULoja", "UMercado");
    assert!(completes(&mut window, &main, "Loja.") > 1);
    drop(window);
    std::fs::remove_dir_all(dir).unwrap();
}

/// O bloco apagado usa as definições do projeto, e acompanha o que é escrito.
#[test]
fn dims_what_will_not_be_compiled() {
    let dir = temp_dir("ifdef");
    let mut window = Window::new_project(&dir);
    let main = dir.join("unit1.pas");
    window.run(Command::Open(main.clone()));
    let index = window.view.workspace.active.unwrap();
    let text = window.code().replace(
        "{$R *.lfm}",
        "{$R *.lfm}\n{$IFDEF LCL}\n// um\n{$ELSE}\n// dois\n{$ENDIF}\n{$IFDEF MEU}\n// tres\n{$ENDIF}",
    );
    window.view.workspace.documents[index].buffer.select_all();
    window.view.workspace.documents[index].buffer.insert(&text);
    let dimmed = |window: &mut Window| {
        window.settle();
        let document = window.document();
        let lines = document.buffer.lines().iter().enumerate();
        let inside = |line: usize| document.inactive.iter().any(|(a, b)| a.line < line && line < b.line);
        lines.filter(|(i, l)| l.starts_with("//") && inside(*i)).map(|(_, l)| l.clone()).collect::<Vec<_>>()
    };
    assert_eq!(dimmed(&mut window), ["// dois", "// tres"]);

    window.run(Command::SaveAll { overwrite: true });
    let mut settings = window.view.workspace.settings().unwrap();
    settings.custom = "-dMEU".into();
    window.run(Command::SetProject(Box::new(settings), Default::default()));
    assert_eq!(dimmed(&mut window), ["// dois"], "a opção do projeto vale");
    drop(window);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn resizes_the_list_and_keeps_the_size() {
    let dir = temp_dir("lista-tamanho");
    let mut window = Window::new_project(&dir);
    window.run(Command::ShowForm(false));
    let list = |window: &Window| {
        let list = window.view.editor.completion.as_ref().expect("a lista está aberta");
        (list.area, list.rows)
    };
    let open = |window: &mut Window| {
        window.key_with(Key::J, Modifiers::CTRL);
        window.settle();
    };
    open(&mut window);
    let (area, rows) = list(&window);
    assert_eq!((area.width(), rows), (560.0, 10));
    let corner = area.right_bottom() - vec2(2.0, 2.0);
    let above = area.bottom() < window.view.editor.origin.unwrap().0.y;
    assert!(!above);
    window.frame(vec![Event::PointerMoved(corner)]);
    window.button(corner, true);
    for step in 1..=4 {
        window.frame(vec![Event::PointerMoved(corner + vec2(-30.0, -21.0) * step as f32)]);
    }
    window.button(corner + vec2(-120.0, -84.0), false);
    window.frame(vec![]);
    let (new, rows) = list(&window);
    assert_eq!(rows, 6, "{new:?}");
    assert!((new.width() - 438.0).abs() < 3.0, "{new:?}");
    // As teclas continuam na lista, e a próxima abre do mesmo tamanho
    window.key(Key::PageDown);
    assert!(window.view.editor.completion.is_some());
    window.key(Key::Escape);
    assert!(window.view.editor.completion.is_none());
    open(&mut window);
    assert_eq!(list(&window), (new, 6));
    let options = &window.view.workspace.options.options.editor;
    assert_eq!((options.list_width, options.list_rows), (new.width(), 6));
    drop(window);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_caret_blinks_until_something_moves() {
    let dir = temp_dir("piscar");
    let mut window = Window::new_project(&dir);
    window.run(Command::ShowForm(false));
    let at = window.code_at(4, 2);
    window.click(at);
    let shown = |window: &mut Window| {
        let output = window.frame_output(vec![]);
        output.shapes.iter().any(|s| match &s.shape {
            egui::Shape::Rect(r) => r.rect.width() == 2.0 && r.fill == pascraft::view::pascraft_theme::caret(),
            _ => false,
        })
    };
    // Cada quadro do teste vale 0,05 s
    let seen: Vec<bool> = (0..60).map(|_| shown(&mut window)).collect();
    let turns = seen.windows(2).filter(|w| w[0] != w[1]).count();
    assert!((3..=8).contains(&turns), "{seen:?}");
    while shown(&mut window) {}
    window.key(Key::ArrowRight);
    assert!(shown(&mut window), "aceso logo depois de andar");
    drop(window);
    std::fs::remove_dir_all(dir).unwrap();
}
