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

/// O FPC compila o que foi organizado, e o mesmo código organizado sem cuidado não compilaria.
#[test]
fn organizes_without_changing_the_program() {
    use pascraft::model::pascraft_messages::Severity;
    use pascraft::model::pascraft_uses_order::{UsesOptions, UsesOrder};
    let folder = temp_dir("organizar uses");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.run(Command::ShowForm(false));
    window.settle();
    let code = "unit Unit1;\n\n{$mode objfpc}{$H+}\n\ninterface\n\nuses Windows, Graphics, Forms,Classes,\n     SysUtils;\n\n\
                type\n  TForm1 = class(TForm)\n  end;\n\nvar\n  Form1: TForm1;\n\nimplementation\n\n{$R *.lfm}\n\n\
                procedure X;\nvar\n  B: TBitmap;\nbegin\n  B := TBitmap.Create;\n  B.Free;\nend;\n\n\
                initialization\n  if GetTickCount64 = 0 then X;\nend.\n";
    let errors = |window: &mut Window| {
        window.run(Command::Compile);
        window.settle();
        let list = &window.view.workspace.messages;
        list.iter().filter(|m| m.severity == Severity::Error).map(|m| m.text.clone()).collect::<Vec<_>>()
    };
    window.view.workspace.options.options.uses =
        UsesOptions { order: UsesOrder::Alphabetical, ..Default::default() };
    set_code(&mut window, code);
    cursor_at(&mut window, "TBitmap.Create");
    // O GetTickCount64 também existe em duas: SysUtils não passa para antes de Windows
    let modifiers = FIND;
    window.key_with(Key::U, modifiers);
    assert!(window.code().contains("uses\n  Classes, Forms, Windows, Graphics, SysUtils;"), "{}", window.code());
    let status = window.view.workspace.status.clone();
    assert!(status.contains("Graphics continua depois de Windows: TBitmap"), "{status}");
    assert_eq!(errors(&mut window), Vec::<String>::new());

    // A prova de que o cuidado era preciso
    let organized = window.code();
    set_code(&mut window, &organized.replace("Windows, Graphics", "Graphics, Windows"));
    assert!(!errors(&mut window).is_empty(), "a ordem não importava aqui");

    // Um desfazer volta tudo; e adicionar já organiza, se a pessoa pediu
    set_code(&mut window, code);
    window.key_with(Key::U, modifiers);
    let editor = window.code_at(0, 3);
    window.click(editor);
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_eq!(window.code(), code);
    window.view.workspace.options.options.uses = UsesOptions { after_adding: true, ..Default::default() };
    let section = pascraft::model::pascraft_uses::Section::Interface;
    window.run(Command::AddUnit { unit: "Math".into(), section });
    assert!(window.code().contains("uses\n  Classes, Math, Windows, SysUtils, Forms, Graphics;"), "{}", window.code());
    assert_eq!(errors(&mut window), Vec::<String>::new());
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn undo_works_right_after() {
    let folder = temp_dir("foco do uses");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.run(Command::ShowForm(false));
    window.settle();
    let code = "unit Unit1;\n\ninterface\n\nuses Forms, Classes;\n\ntype\n  TForm1 = class(TForm)\n  end;\n\n\
                implementation\n\nprocedure X;\nbegin\n  MaxIntValue([1, 2]);\nend;\n\nend.\n";
    set_code(&mut window, code);
    let line = window.code_at(0, 3);
    window.click(line);
    window.key_with(Key::U, FIND);
    assert!(window.code().contains("uses\n  Classes, Forms;"), "{}", window.code());
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_eq!(window.code(), code, "um desfazer volta tudo");
    // Depois da janela de busca o teclado volta para o código
    cursor_at(&mut window, "MaxIntValue");
    window.key_with(Key::A, FIND);
    window.key(Key::Enter);
    assert_ne!(window.code(), code);
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_eq!(window.code(), code, "o foco não voltou ao editor");
    window.key_with(Key::A, FIND);
    window.key(Key::Escape);
    window.type_text("x");
    assert_ne!(window.code(), code, "o foco não voltou ao editor com Esc");
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

fn wait_check(window: &mut Window) {
    let start = Instant::now();
    window.frame(vec![]);
    while window.view.workspace.is_checking() || window.view.workspace.units.busy() {
        assert!(start.elapsed() < Duration::from_secs(60), "a verificação não terminou");
        std::thread::sleep(Duration::from_millis(5));
        window.frame(vec![]);
    }
    window.frame(vec![]);
}

#[test]
fn unused_units_can_go() {
    use pascraft::model::pascraft_messages::Severity;
    let folder = temp_dir("units que sobram");
    let config = folder.join("config");
    let mut window = Window::with_config(&config);
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.run(Command::ShowForm(false));
    window.settle();
    window.view.workspace.refresh_units(true);
    let code = "unit Unit1;\n\n{$mode objfpc}{$H+}\n\ninterface\n\nuses\n  Classes, SysUtils, Forms, Math, StrUtils, Types;\n\n\
                type\n  TForm1 = class(TForm)\n  end;\n\nvar\n  Form1: TForm1;\n\nimplementation\n\nuses\n  Contnrs;\n\n{$R *.lfm}\n\n\
                {$IFDEF UNIX}\nfunction F: TPoint;\nbegin\nend;\n{$ENDIF}\n\nend.\n";
    set_code(&mut window, code);
    wait_check(&mut window);
    let unused = |window: &Window| window.document().unused.clone();
    // Types só é usada no Unix; Classes e SysUtils agem ao iniciar
    assert_eq!(unused(&window), ["Math", "StrUtils", "Contnrs"]);
    // A conferência é feita na tela: não pode travar quem digita
    for hide in [true, false] {
        window.view.workspace.options.options.uses.hide_unused = hide;
        let start = Instant::now();
        window.frame(vec![]);
        println!("conferir com aviso desligado = {hide}: {:?}", start.elapsed());
        window.frame(vec![]);
    }
    assert_eq!(unused(&window).len(), 3);
    let hints = |window: &Window| window.document().problems.iter().filter(|p| p.severity == Severity::Hint).count();
    assert_eq!(hints(&window), 3);

    // O menu do botão direito, sobre a unit
    let at = window.code().lines().nth(7).unwrap().find("Math").unwrap();
    let place = window.code_at(7, at + 2);
    window.right_click(place);
    let item = window.find_text("Tirar Math do uses").expect("o menu não tem a unit");
    assert!(window.find_text("Tirar as 3 units não usadas").is_some());
    window.click(item);
    assert!(window.code().contains("Forms, StrUtils, Types;"), "{}", window.code());
    assert_eq!(unused(&window), ["StrUtils", "Contnrs"], "sem esperar a verificação");

    // Quem passa a usar a unit logo antes de tirar não a perde
    let used = window.code().replace("{$R *.lfm}", "{$R *.lfm}\n\nprocedure Y;\nbegin\n  WriteLn(ReverseString('a'));\nend;");
    set_code(&mut window, &used);
    window.run(Command::RemoveUnused(None));
    assert_eq!(window.view.workspace.status, "Contnrs saiu do uses.");
    assert!(window.code().contains("StrUtils, Types;") && !window.code().contains("Contnrs"));
    wait_check(&mut window);
    assert_eq!(unused(&window), Vec::<String>::new());

    // Todas de uma vez, menos a ignorada, e o programa ainda compila
    set_code(&mut window, code);
    wait_check(&mut window);
    window.run(Command::IgnoreUnused("StrUtils".into()));
    window.frame(vec![]);
    window.frame(vec![]);
    assert_eq!(unused(&window), ["Math", "Contnrs"]);
    window.run(Command::RemoveUnused(None));
    assert!(window.code().contains("Forms, StrUtils, Types;") && !window.code().contains("Contnrs"));
    window.run(Command::Compile);
    window.settle();
    let errors = window.view.workspace.messages.iter().filter(|m| m.severity == Severity::Error).count();
    assert_eq!(errors, 0, "{:?}", window.view.workspace.messages);
    wait_check(&mut window);
    assert_eq!(unused(&window), Vec::<String>::new());

    // Compilar não apaga o aviso, e ele aparece ao abrir o projeto
    window.view.workspace.options.options.uses.ignored.clear();
    set_code(&mut window, code);
    window.run(Command::Compile);
    window.settle();
    wait_check(&mut window);
    assert_eq!(unused(&window), ["Math", "StrUtils", "Contnrs"]);
    let mut second = Window::with_config(&folder.join("outra"));
    second.run(Command::Open(folder.join("demo.lpi")));
    second.run(Command::Open(folder.join("unit1.pas")));
    second.view.workspace.refresh_units(true);
    wait_check(&mut second);
    assert_eq!(unused(&second), ["Math", "StrUtils", "Contnrs"]);
    drop((window, second));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn units_that_only_run_get_a_softer_warning() {
    use pascraft::model::pascraft_messages::Severity;
    let folder = temp_dir("units que rodam ao iniciar");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.run(Command::ShowForm(false));
    window.settle();
    let unit = "unit Motor;\n{$mode objfpc}\ninterface\nprocedure Ligar;\nimplementation\nprocedure Ligar;\nbegin\nend;\n\
                initialization\n  Ligar;\nend.\n";
    std::fs::write(folder.join("motor.pas"), unit).unwrap();
    window.view.workspace.refresh_units(true);
    let code = "unit Unit1;\n\n{$mode objfpc}{$H+}\n\ninterface\n\nuses\n  Classes, SysUtils, Forms, Dialogs, Motor, Math, Contnrs;\n\n\
                type\n  TForm1 = class(TForm)\n  end;\n\nvar\n  Form1: TForm1;\n\nimplementation\n\n{$R *.lfm}\n\nend.\n";
    set_code(&mut window, code);
    wait_check(&mut window);
    let lists = |window: &Window| (window.document().unused.clone(), window.document().acting.clone());
    let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(lists(&window), (names(&["Math", "Contnrs"]), names(&["Motor"])));
    let info = window.document().problems.iter().find(|p| p.severity == Severity::Info).expect("sem aviso");
    assert!(info.text.contains("Motor") && info.text.contains("executa código ao iniciar"), "{}", info.text);

    // Todas de uma vez: ela fica
    window.run(Command::RemoveUnused(None));
    assert!(window.code().contains("Dialogs, Motor;"), "{}", window.code());

    // Só ela, pelo menu, que não oferece tirar as outras
    set_code(&mut window, code);
    wait_check(&mut window);
    let at = window.code().lines().nth(7).unwrap().find("Motor").unwrap();
    let place = window.code_at(7, at + 2);
    window.right_click(place);
    let item = window.find_text("Tirar Motor do uses").expect("o menu não tem a unit");
    assert!(window.find_text("Tirar as 2 units não usadas").is_none());
    assert!(window.find_text("Não avisar mais sobre Motor").is_some());
    window.click(item);
    assert!(window.code().contains("Dialogs, Math, Contnrs;"), "{}", window.code());
    assert_eq!(lists(&window).1, names(&[]));

    // Quem passa a usar a unit não vê o aviso
    set_code(&mut window, &code.replace("{$R *.lfm}", "{$R *.lfm}\n\nprocedure Y;\nbegin\n  Ligar;\nend;"));
    wait_check(&mut window);
    assert_eq!(lists(&window).1, names(&[]));
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

/// O `boss install` com a IDE aberta: baixa para "modules" e escreve a pasta no .lpi.
#[test]
fn finds_what_boss_installs() {
    let folder = temp_dir("busca com boss");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.run(Command::ShowForm(false));
    window.settle();
    window.view.workspace.refresh_units(true);
    wait(&mut window);
    assert!(window.view.workspace.units.index().search("THorseTeste", 5).is_empty());

    let source = folder.join("modules").join("horse").join("src");
    std::fs::create_dir_all(&source).unwrap();
    let unit = "unit Horse;\n{$mode delphi}\ninterface\ntype\n  THorseTeste = class\n  end;\nimplementation\nend.\n";
    std::fs::write(source.join("Horse.pas"), unit).unwrap();
    let lpi = std::fs::read_to_string(folder.join("demo.lpi")).unwrap();
    let path = "<SearchPaths>\n      <OtherUnitFiles Value=\"modules\\horse\\src\"/>";
    let changed = lpi.replace("<SearchPaths>", path);
    assert_ne!(lpi, changed);
    std::fs::write(folder.join("demo.lpi"), changed).unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    window.settle();
    wait(&mut window);
    // Sem a pessoa pedir nada
    let found = window.view.workspace.units.index().search("THorseTeste", 5);
    assert_eq!(found.iter().map(|f| f.unit.as_str()).collect::<Vec<_>>(), ["Horse"]);
    assert_eq!(found[0].origin.title(), "pacote");

    window.key_with(Key::A, FIND);
    window.frame(vec![eframe::egui::Event::Text("THorseTeste".into())]);
    wait(&mut window);
    window.key(Key::Enter);
    assert!(window.code().contains("Horse"), "{}", window.code());
    window.run(Command::Compile);
    window.settle();
    use pascraft::model::pascraft_messages::Severity;
    let messages = &window.view.workspace.messages;
    assert!(!messages.iter().any(|m| m.severity == Severity::Error), "{messages:?}");
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}
