//! O data module: guarda os componentes de banco, e os formulários os usam.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use pascraft::controller::pascraft_designer::Action;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_project::ProjectKind;

fn project(name: &str, kind: ProjectKind) -> (Window, PathBuf) {
    let dir = temp_dir(name);
    let project = dir.join("projeto");
    std::fs::create_dir_all(&project).unwrap();
    let mut window = Window::with_list(&dir.join("config"), Some(r#"{"packages": []}"#));
    window.run(Command::NewProject(project, kind));
    window.settle();
    assert_eq!(window.designer().load_error, None);
    (window, dir)
}

fn unit(window: &Window, name: &str) -> PathBuf {
    window.view.workspace.project.as_ref().unwrap().folder().join(name)
}

/// Vai para o formulário de uma unit.
fn show(window: &mut Window, name: &str) {
    let path = unit(window, name);
    window.run(Command::Open(path));
    window.run(Command::ShowForm(true));
    window.settle();
    assert_eq!(window.designer().load_error, None);
}

fn select(window: &mut Window, name: &str) {
    window.run(Command::Design(Action::Select(name.into())));
    window.settle();
}

fn set(window: &mut Window, prop: &str, value: &str) {
    window.set(prop, value);
    assert_eq!(window.designer().message, "", "{prop}");
}

/// Um data module com uma consulta aberta, em uma unit nova.
fn add_module(window: &mut Window) {
    let new = window.view.workspace.suggest_module();
    assert_eq!((new.unit.as_str(), new.form.as_ref().unwrap().name.as_str()), ("Unit2", "DataModule1"));
    window.run(Command::NewUnit(new));
    window.settle();
    assert_eq!(window.designer().load_error, None);
    let database = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/dados/cliente.db");
    window.add("TCDConnection", 40.0, 40.0);
    set(window, "DatabaseName", &database.display().to_string());
    window.add("TCDQuery", 120.0, 40.0);
    set(window, "Connection", "CDConnection1");
    set(window, "SQL", "select 'água ' || count(*) as nome from cliente");
    set(window, "Active", "True");
}

fn compile(window: &mut Window) {
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().any(|m| m.text.starts_with("Compilado em")), "{messages:#?}");
}

/// Troca o programa por um que grava uma expressão, e devolve o que ele gravou.
fn answer(window: &mut Window, value: &str) -> String {
    let project = window.view.workspace.project.as_ref().unwrap();
    let (lpr, exe) = (project.file.with_extension("lpr"), project.executable.clone());
    window.run(Command::SaveAll { overwrite: true });
    let source = std::fs::read_to_string(&lpr).unwrap();
    // O formulário é criado antes: a ligação espera o data module
    let source = source.replacen("uses", "uses\n  Classes, SysUtils,", 1);
    let begin = source.rfind("begin").unwrap();
    let source = source[..begin].to_owned()
        + &format!(
            "var\n  Answer: TStringList;\nbegin\n  Answer := TStringList.Create;\n  try\n    \
             Application.Initialize;\n    Application.CreateForm(TForm1, Form1);\n    \
             Application.CreateForm(TDataModule1, DataModule1);\n    Answer.Text := {value};\n  except\n    \
             on E: Exception do\n      Answer.Text := E.ClassName + ': ' + E.Message;\n  end;\n  \
             Answer.SaveToFile('resposta.txt');\nend.\n"
        );
    std::fs::write(&lpr, source).unwrap();
    compile(window);
    let folder = exe.parent().unwrap();
    let mut program = Process::new(&exe).current_dir(folder).spawn().unwrap();
    let start = Instant::now();
    while program.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = program.kill();
    let _ = program.wait();
    let text = std::fs::read_to_string(folder.join("resposta.txt")).expect("o programa não respondeu");
    text.trim().to_owned()
}

#[test]
fn a_form_uses_the_query_of_a_module() {
    let (mut window, dir) = project("modulo de dados", ProjectKind::Window);
    add_module(&mut window);
    assert!(window.code().contains("TDataModule1 = class(TDataModule)"), "{}", window.code());
    assert!(!window.code().contains("Forms"), "{}", window.code());
    let program = std::fs::read_to_string(unit(&window, "projeto.lpr")).unwrap();
    assert!(program.contains("Application.CreateForm(TDataModule1, DataModule1);"), "{program}");
    let list = std::fs::read_to_string(unit(&window, "projeto.lpi")).unwrap();
    assert!(list.contains("<ResourceBaseClass Value=\"DataModule\"/>"), "{list}");

    // O que aparece na tela não entra
    window.view.choose_tool("TButton");
    let free = window.at(220.0, 200.0);
    window.click(free);
    assert!(window.designer().message.contains("data module"), "{}", window.designer().message);
    assert!(window.designer().design.find("Button1").is_none());
    window.add("TTimer", 200.0, 40.0);

    // O .lfm só tem o que um data module tem
    let lfm = window.lfm();
    let root: Vec<_> = lfm.lines().take_while(|l| !l.starts_with("  object ")).map(str::trim).collect();
    assert_eq!(
        root,
        ["object DataModule1: TDataModule1", "Height = 320", "HorizontalOffset = 300", "VerticalOffset = 200", "Width = 480"]
    );
    // O tamanho muda, e o evento tem o nome usual
    window.run(Command::Design(Action::Move {
        name: String::new(),
        left: 0,
        top: 0,
        size: Some((600, 400)),
        gesture: 0,
    }));
    window.run(Command::Design(Action::LinkEvent {
        name: String::new(),
        prop: String::new(),
        method: String::new(),
    }));
    window.settle();
    let lfm = window.lfm();
    assert!(lfm.contains("  OnCreate = DataModuleCreate\n") || lfm.contains("  OnCreate = DataModuleCreate\r\n"), "{lfm}");
    assert!(lfm.contains("Height = 400") && lfm.contains("Width = 600"), "{lfm}");
    let code = window.code().replacen("begin\n\nend;", "begin\n  Tag := 7;\nend;", 1);
    assert!(code.contains("procedure TDataModule1.DataModuleCreate"), "{code}");

    // O formulário escolhe a consulta do data module, ainda sem salvar nada
    show(&mut window, "unit1.pas");
    window.add("TDataSource", 40.0, 40.0);
    let props = &window.designer().design.props;
    let dataset = props.iter().find(|p| p.name == "DataSet").unwrap();
    assert!(dataset.options.iter().any(|o| o == "DataModule1.CDQuery1"), "{:?}", dataset.options);
    set(&mut window, "DataSet", "DataModule1.CDQuery1");
    window.add("TDBGrid", 40.0, 100.0);
    set(&mut window, "DataSource", "DataSource1");
    assert!(window.lfm().contains("DataSet = DataModule1.CDQuery1"), "{}", window.lfm());

    // Ir e voltar não perde a ligação
    show(&mut window, "unit2.pas");
    show(&mut window, "unit1.pas");
    assert_eq!(window.designer().message, "");
    select(&mut window, "DataSource1");
    let props = &window.designer().design.props;
    assert_eq!(props.iter().find(|p| p.name == "DataSet").unwrap().value, "DataModule1.CDQuery1");
    window.add("TTimer", 300.0, 40.0);
    assert!(window.lfm().contains("DataSet = DataModule1.CDQuery1"), "{}", window.lfm());

    // O nome novo do data module vai para o formulário, que não tem a unit dele no "uses"
    window.run(Command::RenameForm { unit: unit(&window, "unit2.pas"), name: "Dados".into() });
    window.settle();
    assert!(window.lfm().contains("DataSet = Dados.CDQuery1"), "{}", window.lfm());
    window.run(Command::RenameForm { unit: unit(&window, "unit2.pas"), name: "DataModule1".into() });
    window.settle();
    assert!(window.lfm().contains("DataSet = DataModule1.CDQuery1"), "{}", window.lfm());

    let text = answer(&mut window, "Form1.DataSource1.DataSet.Fields[0].AsString");
    assert_eq!(text, "água 1");

    // Sem a consulta, o formulário avisa antes de perder a ligação
    show(&mut window, "unit2.pas");
    window.run(Command::Design(Action::Delete("CDQuery1".into())));
    window.settle();
    show(&mut window, "unit1.pas");
    let message = &window.designer().message;
    assert!(message.contains("DataModule1.CDQuery1"), "{message}");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_module_works_without_the_lcl() {
    let (mut window, dir) = project("modulo no lmx", ProjectKind::Lmx);
    add_module(&mut window);
    show(&mut window, "unit1.pas");
    window.add("TCDQuery", 40.0, 40.0);
    set(&mut window, "Connection", "DataModule1.CDConnection1");
    set(&mut window, "SQL", "select 'pão ' || count(*) from cliente");
    assert!(window.lfm().contains("Connection = DataModule1.CDConnection1"), "{}", window.lfm());
    let open = "Form1.CDQuery1.Connection.Name";
    assert_eq!(answer(&mut window, open), "CDConnection1");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// A unit do data module está no "uses", e só o formulário o usa: não sobra nada para tirar.
#[test]
fn a_link_in_the_form_uses_the_unit() {
    let (mut window, dir) = project("modulo no uses", ProjectKind::Window);
    add_module(&mut window);
    window.run(Command::SaveAll { overwrite: true });
    show(&mut window, "unit1.pas");
    window.add("TCDQuery", 40.0, 40.0);
    set(&mut window, "Connection", "DataModule1.CDConnection1");
    let index = window.view.workspace.active.unwrap();
    let code = window.code().replacen("Dialogs", "Dialogs, Math, Unit2", 1);
    window.view.workspace.documents[index].buffer.select_all();
    window.view.workspace.documents[index].buffer.insert(&code);
    let start = Instant::now();
    while !window.document().unused.iter().any(|u| u == "Math") {
        assert!(start.elapsed() < Duration::from_secs(50), "{:?}", window.document().problems);
        std::thread::sleep(Duration::from_millis(10));
        window.frame(vec![]);
    }
    let marked = |window: &Window| [window.document().unused.clone(), window.document().acting.clone()].concat();
    assert_eq!(marked(&window), ["Math"]);

    // Sem a ligação ela sobra, e com ela de novo o aviso sai na hora
    set(&mut window, "Connection", "");
    let start = Instant::now();
    while !marked(&window).iter().any(|u| u == "Unit2") {
        assert!(start.elapsed() < Duration::from_secs(30), "{:?}", marked(&window));
        std::thread::sleep(Duration::from_millis(10));
        window.frame(vec![]);
    }
    set(&mut window, "Connection", "DataModule1.CDConnection1");
    window.frame(vec![]);
    assert_eq!(marked(&window), ["Math"]);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
