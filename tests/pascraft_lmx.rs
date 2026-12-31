//! Projetos só do LMX: a paleta, o designer, a compilação e o programa pronto.
//! Precisam da DLL do Skia em `lmx`: `sh lmx/baixar-skia.sh`.

mod common;

use std::path::Path;
use std::process::Command as Process;
use std::time::Duration;

use common::{Window, temp_dir};
use eframe::egui::Event;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_messages::Severity;
use pascraft::model::pascraft_project::{NewForm, NewUnit, ProjectKind};

fn window(dir: &Path, kind: ProjectKind) -> Window {
    let project = dir.join("projeto");
    std::fs::create_dir_all(&project).unwrap();
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::NewProject(project, kind));
    window.settle();
    assert_eq!(window.designer().message, "");
    assert_eq!(window.designer().load_error, None);
    window
}

fn pages(window: &Window) -> Vec<&str> {
    let mut pages: Vec<_> = window.designer().palette.iter().map(|i| i.page.as_str()).collect();
    pages.dedup();
    pages
}

fn compile(window: &mut Window) {
    window.run(Command::Compile);
    window.settle();
    let messages = window.view.workspace.messages.iter();
    let errors: Vec<_> = messages.filter(|m| m.severity == Severity::Error).map(|m| &m.text).collect();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn draws_and_moves_lmx_controls() {
    let dir = temp_dir("lmx designer");
    let mut window = window(&dir, ProjectKind::Lmx);
    assert_eq!(pages(&window), ["LMX"], "a paleta só tem o que o projeto pode usar");
    let has = |w: &Window, prop: &str| w.designer().design.props.iter().any(|p| p.name == prop);
    assert!(has(&window, "Caption") && has(&window, "OnCreate"));
    assert!(!has(&window, "Align") && !has(&window, "OnActivate"), "só existem no TForm");

    let pixel = |w: &Window, x: usize, y: usize| {
        let at = (y * w.designer().design.width + x) * 4;
        let bgra = &w.designer().image[at..at + 3];
        [bgra[2], bgra[1], bgra[0]]
    };
    let empty = pixel(&window, 100, 80);
    window.add("TLmxPanel", 40.0, 40.0);
    assert_eq!(window.position("LmxPanel1"), (40, 40));
    assert_eq!(pixel(&window, 100, 80), [255, 255, 255], "o painel é branco");
    assert!(pixel(&window, 140, 162)[0] < empty[0], "a sombra sai para fora do painel");
    window.add("TLmxButton", 64.0, 64.0);
    assert_eq!(window.designer().design.find("LmxButton1").unwrap().parent, "LmxPanel1");
    assert_eq!(window.position("LmxButton1"), (24, 24));
    let caption = window.designer().design.props.iter().find(|p| p.name == "Caption").unwrap();
    assert_eq!(caption.value, "LmxButton1", "nasce com o próprio nome, como na LCL");
    window.set("Caption", "Olá, ação");
    let blue = pixel(&window, 70, 80);
    assert!(blue[2] > blue[0], "{blue:?}");

    // Arrasta o painel com o mouse, e o botão vai junto
    let (from, middle, to) =
        (window.at(200.0, 140.0), window.at(220.0, 150.0), window.at(280.0, 188.0));
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(middle)]);
    window.settle();
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    window.settle();
    assert_eq!(window.position("LmxPanel1"), (120, 88));
    assert_eq!(pixel(&window, 150, 128), blue);
    assert_eq!(pixel(&window, 60, 60), empty, "o lugar antigo ficou limpo");

    window.set("Width", "240");
    window.run(Command::Save { overwrite: false });
    let lfm = window.lfm().replace("\r\n", "\n");
    let panel = "  object LmxPanel1: TLmxPanel\n    Left = 120\n    Top = 88\n    Width = 240";
    assert!(lfm.contains(panel), "{lfm}");
    assert!(lfm.contains("    object LmxButton1: TLmxButton\n      Left = 24\n"), "{lfm}");

    // Um componente da LCL não entra, e nada quebra
    window.view.choose_tool("TButton");
    let free = window.at(20.0, 20.0);
    window.click(free);
    assert!(window.designer().message.contains("LCL"), "{}", window.designer().message);
    assert!(window.designer().design.find("Button1").is_none());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn compiles_and_runs_without_the_lcl() {
    let dir = temp_dir("lmx programa");
    let mut window = window(&dir, ProjectKind::Lmx);
    window.add("TLmxEdit", 40.0, 40.0);
    window.set("Text", "coração");
    window.run(Command::NewUnit(NewUnit {
        unit: "Unit2".into(),
        form: Some(NewForm { name: "Form2".into(), origin: None, auto_create: true, module: false }),
    }));
    window.settle();
    assert!(window.code().contains("TForm2 = class(TLmxForm)"), "{}", window.code());
    window.add("TLmxButton", 40.0, 40.0);
    compile(&mut window);
    let exe = window.view.workspace.project.as_ref().unwrap().executable.clone();
    let near = |name: &str| exe.with_file_name(name).is_file();
    assert!(near("libSkiaSharp.dll") && near("libSkiaSharp.LICENSE.txt"));
    let size = std::fs::metadata(&exe).unwrap().len();
    println!("tamanho do programa: {size}");

    // Abre, e continua aberto: a janela leu o formulário e achou a DLL
    let mut program = Process::new(&exe).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let ended = program.try_wait().unwrap();
    let _ = program.kill();
    let _ = program.wait();
    assert!(ended.is_none(), "o programa fechou sozinho: {ended:?}");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_lcl_project_has_no_lmx() {
    let dir = temp_dir("lcl sem lmx");
    let mut window = window(&dir, ProjectKind::Window);
    assert!(pages(&window).contains(&"Standard") && !pages(&window).contains(&"LMX"));
    window.add("TButton", 40.0, 40.0);
    compile(&mut window);
    let exe = window.view.workspace.project.as_ref().unwrap().executable.clone();
    assert!(!exe.with_file_name("libSkiaSharp.dll").exists());

    // A mesma janela passa a um projeto do LMX, e a paleta acompanha
    let other = dir.join("outro");
    std::fs::create_dir_all(&other).unwrap();
    window.run(Command::NewProject(other.join("outro"), ProjectKind::Lmx));
    window.settle();
    assert_eq!(pages(&window), ["LMX"]);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O banco em um projeto do LMX: a consulta abre com o programa, que continua sem a LCL.
#[test]
fn queries_a_database_without_the_lcl() {
    let dir = temp_dir("lmx banco");
    let project = dir.join("projeto");
    std::fs::create_dir_all(&project).unwrap();
    let mut window = Window::with_list(&dir.join("config"), Some(r#"{"packages": []}"#));
    window.run(Command::NewProject(project, ProjectKind::Lmx));
    window.settle();
    assert_eq!(window.designer().load_error, None);
    let mut shown = pages(&window);
    shown.sort_unstable();
    assert_eq!(shown, ["CraftDAC", "LMX"]);

    window.add("TLmxEdit", 40.0, 100.0);
    window.add("TCDConnection", 40.0, 40.0);
    window.set("DatabaseName", "ação.db");
    window.add("TCDQuery", 120.0, 40.0);
    window.set("Connection", "CDConnection1");
    window.set("SQL", "select 'água ' || count(*) as nome from cliente");
    window.set("Active", "True");
    window.add("TCDMemTable", 200.0, 40.0);
    let field = pascraft::model::pascraft_fields::NewField {
        field: "nome".into(),
        component: "CDMemTable1nome".into(),
        data_type: "ftString".into(),
        size: 40,
        kind: "fkData".into(),
        ..Default::default()
    };
    use pascraft::controller::pascraft_designer::Action;
    window.run(Command::Design(Action::AddFields { table: "CDMemTable1".into(), items: vec![field] }));
    window.settle();
    assert_eq!(window.designer().message, "");
    compile(&mut window);

    // O programa mostra a consulta no campo, grava o que ele mostra e fecha
    let project = window.view.workspace.project.as_ref().unwrap();
    let (lpi, exe) = (project.file.clone(), project.executable.clone());
    let text = std::fs::read_to_string(&lpi).unwrap();
    assert!(text.contains("CraftDAC") && !text.contains("\"LCL\""), "{text}");
    let lpr = lpi.with_extension("lpr");
    let source = std::fs::read_to_string(&lpr).unwrap();
    let begin = source.rfind("begin").unwrap();
    let source = source[..begin].replacen("LmxForms,", "Classes, SysUtils, LmxForms,", 1)
        + "var\n  Answer: TStringList;\nbegin\n  Answer := TStringList.Create;\n  try\n    \
           Application.Initialize;\n    Application.CreateForm(TForm1, Form1);\n    \
           Form1.CDMemTable1.CopyFrom(Form1.CDQuery1);\n    Form1.CDQuery1.Close;\n    \
           Form1.LmxEdit1.Text := Form1.CDMemTable1nome.AsString;\n    \
           Answer.Text := Form1.LmxEdit1.Text;\n  except\n    on E: Exception do\n      \
           Answer.Text := E.ClassName + ': ' + E.Message;\n  end;\n  \
           Answer.SaveToFile('resposta.txt');\nend.\n";
    std::fs::write(&lpr, source).unwrap();
    compile(&mut window);
    // O arquivo do banco fica ao lado do programa, em uma pasta com acento
    let folder = exe.parent().unwrap();
    let database = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/dados/cliente.db");
    std::fs::copy(database, folder.join("ação.db")).unwrap();
    let mut program = Process::new(&exe).current_dir(folder).spawn().unwrap();
    let start = std::time::Instant::now();
    while program.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = program.kill();
    let _ = program.wait();
    let answer = std::fs::read_to_string(folder.join("resposta.txt")).expect("o programa não respondeu");
    assert_eq!(answer.trim(), "água 1");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
