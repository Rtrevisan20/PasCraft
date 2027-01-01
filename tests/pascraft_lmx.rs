//! Projetos só do LMX: a paleta, o designer, a compilação e o programa pronto.

mod common;

use std::path::Path;
use std::process::Command as Process;
use std::time::Duration;

use common::{Window, temp_dir};
use eframe::egui::Event;
use pascraft::controller::pascraft_lazarus::{can_build, lazarus_dir};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_build_modes::Platform;
use pascraft::model::pascraft_messages::Severity;
use pascraft::model::pascraft_project::{NewForm, NewUnit, ProjectKind};

/// As mesmas páginas da LCL, só com o que é do LMX.
const PAGES: [&str; 2] = ["Standard", "Data Controls"];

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
    assert_eq!(pages(&window), PAGES, "a paleta só tem o que o projeto pode usar");
    let has = |w: &Window, prop: &str| w.designer().design.props.iter().any(|p| p.name == prop);
    assert!(has(&window, "Caption") && has(&window, "OnCreate"));
    assert!(!has(&window, "Align") && !has(&window, "OnDropFiles"), "só existem no TForm");

    let pixel = |w: &Window, x: usize, y: usize| {
        let at = (y * w.designer().design.width + x) * 4;
        let bgra = &w.designer().image[at..at + 3];
        [bgra[2], bgra[1], bgra[0]]
    };
    let empty = pixel(&window, 100, 80);
    window.add("TLMXPanel", 40.0, 40.0);
    assert_eq!(window.position("LMXPanel1"), (40, 40));
    assert_eq!(pixel(&window, 100, 80), [255, 255, 255], "o painel é branco");
    assert!(pixel(&window, 140, 162)[0] < empty[0], "a sombra sai para fora do painel");
    window.add("TLMXButton", 64.0, 64.0);
    assert_eq!(window.designer().design.find("LMXButton1").unwrap().parent, "LMXPanel1");
    assert_eq!(window.position("LMXButton1"), (24, 24));
    let caption = window.designer().design.props.iter().find(|p| p.name == "Caption").unwrap();
    assert_eq!(caption.value, "LMXButton1", "nasce com o próprio nome, como na LCL");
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
    assert_eq!(window.position("LMXPanel1"), (120, 88));
    assert_eq!(pixel(&window, 150, 128), blue);
    assert_eq!(pixel(&window, 60, 60), empty, "o lugar antigo ficou limpo");

    window.set("Width", "240");
    window.run(Command::Save { overwrite: false });
    let lfm = window.lfm().replace("\r\n", "\n");
    let panel = "  object LMXPanel1: TLMXPanel\n    Left = 120\n    Top = 88\n    Width = 240";
    assert!(lfm.contains(panel), "{lfm}");
    assert!(lfm.contains("    object LMXButton1: TLMXButton\n      Left = 24\n"), "{lfm}");

    // Um componente da LCL não entra, e nada quebra
    window.view.choose_tool("TButton");
    let free = window.at(20.0, 20.0);
    window.click(free);
    assert!(window.designer().message.contains("LCL"), "{}", window.designer().message);
    assert!(window.designer().design.find("Button1").is_none());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Abre, e continua aberto: a janela leu o formulário e achou as fontes
fn stays_open(exe: &Path) {
    let mut program = Process::new(exe).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let ended = program.try_wait().unwrap();
    let _ = program.kill();
    let _ = program.wait();
    assert!(ended.is_none(), "o programa fechou sozinho: {ended:?}");
}

#[test]
fn compiles_and_runs_without_the_lcl() {
    let dir = temp_dir("lmx programa");
    let mut window = window(&dir, ProjectKind::Lmx);
    window.add("TLMXEdit", 40.0, 40.0);
    window.set("Text", "coração");
    window.run(Command::NewUnit(NewUnit {
        unit: "Unit2".into(),
        form: Some(NewForm { name: "Form2".into(), origin: None, auto_create: true, module: false }),
    }));
    window.settle();
    assert!(window.code().contains("TForm2 = class(TLMXForm)"), "{}", window.code());
    window.add("TLMXButton", 40.0, 40.0);
    compile(&mut window);
    let exe = window.view.workspace.project.as_ref().unwrap().executable.clone();
    let dlls = std::fs::read_dir(exe.parent().unwrap()).unwrap().flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("dll"))).count();
    assert_eq!(dlls, 0, "o programa não precisa de nenhuma DLL");
    let size = std::fs::metadata(&exe).unwrap().len();
    println!("tamanho do programa: {size}");

    stays_open(&exe);

    // O mesmo projeto em 32 bits
    if let Err(error) = can_build(&lazarus_dir(), Platform::Win32) {
        eprintln!("32 bits pulado: {error}");
    } else {
        window.run(Command::SetPlatform(Platform::Win32));
        compile(&mut window);
        let exe = window.view.workspace.project.as_ref().unwrap().executable.clone();
        let data = std::fs::read(&exe).unwrap();
        let header = u32::from_le_bytes(data[60..64].try_into().unwrap()) as usize;
        assert_eq!(data[header + 4..header + 6], [0x4c, 0x01], "não saiu em 32 bits");
        stays_open(&exe);
    }
    // E para Linux, sem nenhuma biblioteca: nem a do sistema
    for platform in [Platform::Linux64, Platform::Linux32] {
        if let Err(error) = can_build(&lazarus_dir(), platform) {
            eprintln!("Linux pulado: {error}");
            continue;
        }
        window.run(Command::SetPlatform(platform));
        compile(&mut window);
        let exe = window.view.workspace.project.as_ref().unwrap().executable.clone();
        let data = std::fs::read(&exe).unwrap();
        assert_eq!(data[..5], [0x7f, b'E', b'L', b'F', if platform.is_32() { 1 } else { 2 }]);
        assert!(!data.windows(8).any(|w| w == b"ld-linux"), "pede a libc");
        // Com o WSL, ele abre e fica
        let folder = exe.parent().unwrap();
        let name = format!("./{}", exe.file_name().unwrap().to_string_lossy());
        let run = std::process::Command::new("wsl.exe").current_dir(folder)
            .args(["--exec", "timeout", "3", &name]).output();
        let Ok(run) = run else { continue };
        println!("{platform:?}: {run:?}");
        if run.status.code() != Some(127) {
            assert_eq!(run.status.code(), Some(124), "{run:?}");
            // Pelo Executar da IDE, e o Parar encerra também do outro lado
            window.run(Command::Run);
            window.settle();
            std::thread::sleep(std::time::Duration::from_secs(2));
            window.frame(vec![]);
            assert!(window.view.workspace.is_running(), "{:?}", window.view.workspace.messages);
            window.run(Command::Stop);
            assert!(!window.view.workspace.is_running());
            std::thread::sleep(std::time::Duration::from_secs(1));
            let left = std::process::Command::new("wsl.exe").args(["--exec", "pgrep", "-x", &name[2..]]).output().unwrap();
            assert!(left.stdout.is_empty(), "ficou aberto: {left:?}");
            // Um erro que ninguém tratou aparece nas mensagens
            let main = window.view.workspace.project.as_ref().unwrap().main.clone();
            let code = std::fs::read_to_string(&main).unwrap();
            let at = code.rfind("begin").unwrap() + 5;
            std::fs::write(&main, format!("{}\n  TObject.Create.Free; Assert(False, 'parou aqui'); RunError(201);{}", &code[..at], &code[at..])).unwrap();
            window.frame(vec![]);
            window.run(Command::Run);
            window.settle();
            let start = std::time::Instant::now();
            while window.view.workspace.is_running() && start.elapsed().as_secs() < 10 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                window.frame(vec![]);
            }
            let messages = &window.view.workspace.messages;
            assert!(messages.iter().any(|m| m.severity == Severity::Error && m.text.contains("201")), "{messages:?}");
            std::fs::write(&main, code).unwrap();
            window.frame(vec![]);
        }
    }
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_lcl_project_has_no_lmx() {
    let dir = temp_dir("lcl sem lmx");
    let mut window = window(&dir, ProjectKind::Window);
    let palette = &window.designer().palette;
    assert!(pages(&window).contains(&"Standard") && !palette.iter().any(|i| i.class.starts_with("TLMX")));
    assert!(palette.iter().any(|i| i.class == "TDataSource"));
    window.add("TButton", 40.0, 40.0);
    compile(&mut window);

    // A mesma janela passa a um projeto do LMX, e a paleta acompanha
    let other = dir.join("outro");
    std::fs::create_dir_all(&other).unwrap();
    window.run(Command::NewProject(other.join("outro"), ProjectKind::Lmx));
    window.settle();
    assert_eq!(pages(&window), PAGES);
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
    assert_eq!(pages(&window), ["Standard", "Data Controls", "CraftDAC"]);
    let palette = &window.designer().palette;
    let count = |class: &str| palette.iter().filter(|i| i.class == class).count();
    assert_eq!((count("TButton"), count("TDataSource"), count("TCDDataSource")), (0, 0, 1));

    window.add("TLMXEdit", 40.0, 100.0);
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
    let source = source[..begin].replacen("LMX.Forms,", "Classes, SysUtils, LMX.Forms,", 1)
        + "var\n  Answer: TStringList;\nbegin\n  Answer := TStringList.Create;\n  try\n    \
           Application.Initialize;\n    Application.CreateForm(TForm1, Form1);\n    \
           Form1.CDMemTable1.CopyFrom(Form1.CDQuery1);\n    Form1.CDQuery1.Close;\n    \
           Form1.LMXEdit1.Text := Form1.CDMemTable1nome.AsString;\n    \
           Answer.Text := Form1.LMXEdit1.Text;\n  except\n    on E: Exception do\n      \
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

/// A grade no designer: as colunas escolhidas entre os campos da consulta, e o programa pronto.
#[test]
fn shows_a_query_in_the_grid() {
    use pascraft::controller::pascraft_designer::Action;
    let dir = temp_dir("lmx grade");
    let project = dir.join("projeto");
    std::fs::create_dir_all(&project).unwrap();
    let mut window = Window::with_list(&dir.join("config"), Some(r#"{"packages": []}"#));
    window.run(Command::NewProject(project, ProjectKind::Lmx));
    window.settle();
    window.add("TLMXDBGrid", 20.0, 100.0);
    window.add("TCDConnection", 40.0, 40.0);
    let database = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/dados/cliente.db");
    window.set("DatabaseName", database.to_str().unwrap());
    window.add("TCDQuery", 120.0, 40.0);
    window.set("Connection", "CDConnection1");
    window.set("SQL", "select 7 as codigo, 'João' as nome");
    window.set("Active", "True");
    window.add("TCDMemTable", 280.0, 40.0);
    window.add("TCDDataSource", 200.0, 40.0);
    window.set("DataSet", "CDMemTable1");

    let prop = |w: &Window, name: &str| {
        w.designer().design.props.iter().find(|p| p.name == name).cloned().unwrap_or_else(|| panic!("{name}"))
    };
    let select = |w: &mut Window, name: &str| {
        w.run(Command::Design(Action::Select(name.into())));
        w.settle();
    };
    let item = |w: &mut Window, step: &'static str, index: usize| {
        let (name, prop) = ("LMXDBGrid1".to_owned(), "Columns".to_owned());
        w.run(Command::Design(Action::EditItem { name, prop, step, index }));
        w.settle();
    };
    select(&mut window, "LMXDBGrid1");
    window.set("DataSource", "CDDataSource1");
    item(&mut window, "add", 0);
    assert_eq!(prop(&window, "Columns.0.FieldName").kind, "text", "fechada, o nome é digitado");
    item(&mut window, "delete", 0);

    let field = |name: &str, data_type: &str, size: i32| pascraft::model::pascraft_fields::NewField {
        field: name.into(),
        component: format!("CDMemTable1{name}"),
        data_type: data_type.into(),
        size,
        kind: "fkData".into(),
        ..Default::default()
    };
    let items = vec![field("codigo", "ftInteger", 0), field("nome", "ftString", 40)];
    window.run(Command::Design(Action::AddFields { table: "CDMemTable1".into(), items }));
    window.settle();
    assert_eq!(window.designer().message, "");
    select(&mut window, "LMXDBGrid1");
    item(&mut window, "add", 0);
    let field = prop(&window, "Columns.0.FieldName");
    assert_eq!((field.kind.as_str(), field.options.as_slice()),
        ("choice", ["", "codigo", "nome"].map(String::from).as_slice()));
    window.set("Columns.0.FieldName", "nome");
    window.set("Columns.0.Title", "Cliente");
    window.set("Columns.0.Width", "150");
    item(&mut window, "add", 1);
    window.set("Columns.1.FieldName", "codigo");
    assert_eq!(window.designer().message, "");

    // O título aparece já no designer
    let design = &window.designer().design;
    let ink = (105..130).any(|y| {
        (25..60).any(|x| window.designer().image[(y * design.width + x) * 4] < 0x90)
    });
    assert!(ink, "o título não foi desenhado");

    // A consulta não abre no designer, e tem os mesmos campos
    select(&mut window, "CDDataSource1");
    window.set("DataSet", "CDQuery1");
    window.run(Command::Save { overwrite: false });
    let lfm = window.lfm().replace("\r\n", "\n");
    assert!(lfm.contains("FieldName = 'nome'") && lfm.contains("Title = 'Cliente'"), "{lfm}");
    assert!(window.code().contains("LMX.DBGrids") && window.code().contains("DB"), "{}", window.code());
    compile(&mut window);
    let project = window.view.workspace.project.as_ref().unwrap();
    let (lpi, exe) = (project.file.clone(), project.executable.clone());
    let text = std::fs::read_to_string(&lpi).unwrap();
    assert!(!text.contains("\"LCL\"") && !text.contains("LCLBase"), "{text}");

    // O programa lê as colunas do formulário e acha os campos
    let lpr = lpi.with_extension("lpr");
    let source = std::fs::read_to_string(&lpr).unwrap();
    let begin = source.rfind("begin").unwrap();
    let source = source[..begin].replacen("LMX.Forms,", "Classes, SysUtils, LMX.Forms,", 1)
        + "var\n  Answer: TStringList;\nbegin\n  Answer := TStringList.Create;\n  try\n    \
           Application.Initialize;\n    Application.CreateForm(TForm1, Form1);\n    \
           Answer.Add(IntToStr(Form1.LMXDBGrid1.ShownColumns));\n    \
           Answer.Add(Form1.LMXDBGrid1.SelectedField.AsString);\n  except\n    on E: Exception do\n      \
           Answer.Text := E.ClassName + ': ' + E.Message;\n  end;\n  \
           Answer.SaveToFile('resposta.txt');\nend.\n";
    std::fs::write(&lpr, source).unwrap();
    compile(&mut window);
    let folder = exe.parent().unwrap();
    let mut program = Process::new(&exe).current_dir(folder).spawn().unwrap();
    let start = std::time::Instant::now();
    while program.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = program.kill();
    let _ = program.wait();
    let answer = std::fs::read_to_string(folder.join("resposta.txt")).expect("o programa não respondeu");
    assert_eq!(answer.replace("\r\n", "\n"), "2\nJoão\n");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Os formulários saem antes do `finalization` dos outros units: a conexão do PostgreSQL usa,
/// ao fechar, uma trava que o unit da libpq já teria desfeito.
#[test]
fn frees_the_forms_before_the_units() {
    let dir = temp_dir("lmx fim");
    let mut window = window(&dir, ProjectKind::Lmx);
    compile(&mut window);
    let project = window.view.workspace.project.as_ref().unwrap();
    let (lpr, exe) = (project.file.with_extension("lpr"), project.executable.clone());
    let late = "unit Late;\n{$mode objfpc}{$H+}\ninterface\nuses Classes, SysUtils;\ntype\n  \
        TGuard = class(TComponent)\n  public\n    destructor Destroy; override;\n  end;\n\
        implementation\nvar\n  Done: Boolean = False;\ndestructor TGuard.Destroy;\nbegin\n  \
        with TStringList.Create do\n  begin\n    Text := BoolToStr(Done, 'tarde', 'antes');\n    \
        SaveToFile('resposta.txt');\n    Free;\n  end;\n  inherited Destroy;\nend;\n\
        finalization\n  Done := True;\nend.\n";
    std::fs::write(lpr.with_file_name("late.pas"), late).unwrap();
    let source = std::fs::read_to_string(&lpr).unwrap();
    let begin = source.rfind("begin").unwrap();
    let source = source[..begin].replacen("LMX.Forms,", "LMX.Forms, Late,", 1)
        + "begin\n  Application.Initialize;\n  Application.CreateForm(TForm1, Form1);\n  \
           TGuard.Create(Form1);\nend.\n";
    std::fs::write(&lpr, source).unwrap();
    compile(&mut window);
    let folder = exe.parent().unwrap();
    let mut program = Process::new(&exe).current_dir(folder).spawn().unwrap();
    let start = std::time::Instant::now();
    while program.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = program.kill();
    let _ = program.wait();
    let answer = std::fs::read_to_string(folder.join("resposta.txt")).expect("o formulário não foi liberado");
    assert_eq!(answer.trim(), "antes");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Um projeto da 0.3.0, com as units e as classes de antes: a IDE troca os nomes e guarda a cópia.
#[test]
fn converts_a_project_with_the_old_names() {
    let dir = temp_dir("lmx antigo");
    let mut window = window(&dir, ProjectKind::Lmx);
    window.add("TLMXEdit", 40.0, 40.0);
    window.run(Command::SaveAll { overwrite: false });
    window.settle();
    let project = window.view.workspace.project.as_ref().unwrap();
    let (file, unit, main) = (project.file.clone(), project.main.with_file_name("unit1.pas"), project.main.clone());
    let form = unit.with_extension("lfm");
    let old = |path: &Path| {
        let text = std::fs::read_to_string(path).unwrap();
        let text = text.replace("LMX.Forms", "LmxForms").replace("LMX.Controls", "LmxControls");
        let text = text.replace(", LMX.StdCtrls", "").replace(", LMX.Graphics", "").replace("TLMX", "TLmx");
        std::fs::write(path, &text).unwrap();
        text
    };
    let before = old(&unit);
    assert!(before.contains("LmxForms") && !before.contains("LMX."), "{before}");
    assert!(old(&form).contains(": TLmxEdit") && old(&main).contains("LmxForms"));

    // Sem desenhar a janela, que mostraria a pergunta
    window.view.workspace.run(Command::Open(file.clone()));
    assert_eq!(window.view.workspace.old_lmx.take(), Some(file.clone()));
    window.view.workspace.rename_lmx(&file);
    window.settle();
    assert_eq!(window.view.workspace.old_lmx, None);
    assert!(window.code().contains("class(TLMXForm)"), "{}", window.code());
    let copy = file.with_file_name("antes-dos-nomes-novos-do-LMX").join(unit.file_name().unwrap());
    assert_eq!(std::fs::read_to_string(copy).unwrap(), before);
    compile(&mut window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O LMX é compilado com o projeto, mas as dicas sobre o código dele não interessam a quem o usa.
#[test]
fn shows_only_the_hints_of_the_project() {
    let dir = temp_dir("lmx dicas");
    let mut window = window(&dir, ProjectKind::Lmx);
    window.add("TLMXEdit", 40.0, 40.0);
    window.run(Command::SaveAll { overwrite: false });
    let unit = window.view.workspace.project.as_ref().unwrap().main.with_file_name("unit1.pas");
    let source = std::fs::read_to_string(&unit).unwrap();
    let source = source.replacen("implementation", "implementation\n\nprocedure Extra(Unused: Integer);\nbegin\nend;", 1);
    std::fs::write(&unit, source).unwrap();
    window.settle();
    compile(&mut window);
    let hints = window.view.workspace.messages.iter().filter(|m| m.severity == Severity::Hint);
    let files: Vec<_> = hints.map(|m| m.file.as_ref().and_then(|f| f.file_name()).unwrap_or_default().to_owned()).collect();
    assert!(!files.is_empty() && files.iter().all(|f| f == "unit1.pas"), "{files:?}");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O TDataSource saiu da paleta do LMX, mas quem já o usa continua abrindo e compilando.
#[test]
fn opens_a_form_with_the_old_data_source() {
    let dir = temp_dir("lmx fonte antiga");
    let project = dir.join("projeto");
    std::fs::create_dir_all(&project).unwrap();
    let mut window = Window::with_list(&dir.join("config"), Some(r#"{"packages": []}"#));
    window.run(Command::NewProject(project, ProjectKind::Lmx));
    window.settle();
    window.add("TCDMemTable", 40.0, 40.0);
    window.add("TCDDataSource", 120.0, 40.0);
    window.set("DataSet", "CDMemTable1");
    window.add("TLMXDBGrid", 20.0, 100.0);
    window.set("DataSource", "CDDataSource1");
    window.run(Command::SaveAll { overwrite: false });
    window.settle();
    let project = window.view.workspace.project.as_ref().unwrap().file.clone();
    drop(window);

    let folder = project.parent().unwrap();
    for (file, old, new) in [
        ("unit1.lfm", "TCDDataSource", "TDataSource"),
        ("unit1.pas", "TCDDataSource", "TDataSource"),
        ("unit1.pas", "CraftDAC.DataSource", "DB"),
    ] {
        let path = folder.join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(old), "{file}: {text}");
        std::fs::write(&path, text.replace(old, new)).unwrap();
    }
    let mut window = Window::with_list(&dir.join("config"), Some(r#"{"packages": []}"#));
    window.run(Command::Open(project));
    window.run(Command::ShowForm(true));
    window.settle();
    assert_eq!(window.designer().load_error, None);
    assert_eq!(window.designer().design.find("CDDataSource1").unwrap().class, "TDataSource");
    compile(&mut window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O Align e os Anchors no designer, onde os controles ficam soltos em um TForm.
#[test]
fn aligns_controls_in_the_designer() {
    use pascraft::controller::pascraft_designer::Action;
    let dir = temp_dir("lmx align");
    let mut window = window(&dir, ProjectKind::Lmx);
    let place = |w: &Window, name: &str| {
        let c = w.designer().design.find(name).expect(name);
        (c.left, c.top, c.width, c.height)
    };
    let select = |w: &mut Window, name: &str| {
        w.run(Command::Design(Action::Select(name.into())));
        w.settle();
    };
    let form = window.designer().design.form.clone();
    select(&mut window, &form);
    window.set("ClientWidth", "400");
    window.set("ClientHeight", "300");
    window.settle();

    window.add("TLMXPanel", 20.0, 20.0);
    window.set("Height", "50");
    window.set("Align", "alTop");
    window.settle();
    assert_eq!(place(&window, "LMXPanel1"), (0, 0, 400, 50));
    window.add("TLMXPanel", 20.0, 100.0);
    window.set("Align", "alClient");
    window.set("Margins.Around", "10");
    window.set("Padding.Left", "5");
    window.settle();
    assert_eq!(place(&window, "LMXPanel2"), (10, 60, 380, 230));
    // Um dentro do outro
    window.add("TLMXButton", 100.0, 120.0);
    assert_eq!(window.designer().design.find("LMXButton1").unwrap().parent, "LMXPanel2");
    window.set("Left", "274");
    window.set("Top", "10");
    window.set("Anchors", "[akTop,akRight]");
    window.settle();
    assert_eq!(place(&window, "LMXButton1"), (274, 10, 96, 32));

    select(&mut window, &form);
    window.set("ClientWidth", "500");
    window.set("ClientHeight", "350");
    window.settle();
    assert_eq!(place(&window, "LMXPanel1"), (0, 0, 500, 50));
    assert_eq!(place(&window, "LMXPanel2"), (10, 60, 480, 280));
    assert_eq!(place(&window, "LMXButton1"), (374, 10, 96, 32));
    let lfm = window.lfm();
    for text in ["Align = alTop", "Align = alClient", "Margins.Around = 10", "Width = 480", "Left = 374"] {
        assert!(lfm.contains(text), "{text}: {lfm}");
    }

    // O que está no arquivo volta igual
    compile(&mut window);
    let project = window.view.workspace.project.as_ref().unwrap().file.clone();
    drop(window);
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::Open(project));
    window.run(Command::ShowForm(true));
    window.settle();
    assert_eq!(window.designer().load_error, None);
    assert_eq!(window.lfm(), lfm);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn changes_the_look_of_lmx_controls() {
    use pascraft::controller::pascraft_designer::Action;
    let dir = temp_dir("lmx aparencia");
    let mut window = window(&dir, ProjectKind::Lmx);
    let prop = |w: &Window, name: &str| {
        w.designer().design.props.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("sem {name}")).clone()
    };
    let pixel = |w: &Window, x: usize, y: usize| {
        let at = (y * w.designer().design.width + x) * 4;
        let bgra = &w.designer().image[at..at + 3];
        [bgra[2], bgra[1], bgra[0]]
    };
    let set = |w: &mut Window, prop: &str, value: &str| {
        w.set(prop, value);
        w.settle();
        assert_eq!(w.designer().message, "", "{prop} = {value}");
    };
    // No formulário, que aqui é da LCL
    set(&mut window, "Font.Style", "fsBold");
    set(&mut window, "Font.Color", "clRed");
    set(&mut window, "Color", "clSkyBlue");
    set(&mut window, "ShowHint", "True");

    window.add("TLMXLabel", 40.0, 200.0);
    let red = |w: &Window| (40..200).any(|x| (200..220).any(|y| { let [r, g, b] = pixel(w, x, y); r > 200 && g < 60 && b < 60 }));
    assert!(red(&window), "o rótulo usa a cor do formulário");
    assert_eq!(pixel(&window, 190, 202), [0xA6, 0xCA, 0xF0], "e deixa ver o fundo");
    set(&mut window, "Font.Color", "clNavy");
    assert_eq!(prop(&window, "ParentFont").value, "False");
    assert!(!red(&window));
    set(&mut window, "Hint", "O nome");

    window.add("TLMXButton", 40.0, 40.0);
    assert_eq!(prop(&window, "Color").kind, "color");
    assert!(prop(&window, "Cursor").options.iter().any(|o| o == "crHandPoint"));
    assert_eq!(prop(&window, "Font").kind, "group");
    let clean = window.lfm();
    let button = clean.split("object LMXButton1").nth(1).unwrap();
    for unchanged in ["Color", "Font", "Opacity", "Visible", "Enabled", "Cursor", "ShowHint", "FocusLine"] {
        assert!(!button.contains(unchanged), "{button}");
    }
    set(&mut window, "Color", "$00302010");
    assert_eq!(pixel(&window, 48, 45), [0x10, 0x20, 0x30]);
    set(&mut window, "Color", "clLime");
    assert_eq!((prop(&window, "Color").value.as_str(), pixel(&window, 48, 45)), ("clLime", [0, 255, 0]));
    set(&mut window, "Opacity", "0,3");
    set(&mut window, "Opacity", "0.5");
    let [r, _, _] = pixel(&window, 48, 45);
    assert!((0x51..=0x55).contains(&r), "metade do fundo: {r}");
    set(&mut window, "Opacity", "1");
    set(&mut window, "Cursor", "crHandPoint");
    set(&mut window, "Visible", "False");
    assert_eq!(pixel(&window, 48, 45), [0, 255, 0], "no designer ele continua à vista");
    set(&mut window, "Enabled", "False");
    assert_ne!(pixel(&window, 48, 45), [0, 255, 0], "apagado");

    for (name, value) in [("Color", "clYellow"), ("Width", "2"), ("Spacing", "4"), ("Visible", "False")] {
        set(&mut window, &format!("FocusLine.{name}"), value);
    }
    assert!(window.lfm().contains("FocusLine.Spacing = 4"), "{}", window.lfm());

    window.add("TLMXDBGrid", 200.0, 180.0);
    assert_ne!(pixel(&window, 215, 185), [0, 0, 128]);
    for (name, value) in [("FixedColor", "clNavy"), ("TitleFont.Color", "clWhite"), ("AlternateColor", "clMoneyGreen"), ("SelectedColor", "clRed")] {
        set(&mut window, &format!("Appearance.{name}"), value);
    }
    assert_eq!(pixel(&window, 215, 185), [0, 0, 128], "os títulos mudam no designer");
    assert_eq!(prop(&window, "Appearance.AlternateRows").value, "True");
    set(&mut window, "Appearance.AlternateRows", "False");
    let size = prop(&window, "Font.Size").value;
    assert_eq!((size.as_str(), prop(&window, "Appearance.TitleFont.Size").value.as_str()), ("9", "9"));
    assert!(!window.designer().design.props.iter().any(|p| p.name == "TitleFont"), "só em Appearance");
    let lfm = window.lfm();
    assert!(!lfm.contains("  TitleFont.") && lfm.contains("Appearance.TitleFont.Color = clWhite"), "{lfm}");
    window.run(Command::Design(Action::Select(String::new())));
    window.settle();
    set(&mut window, "Font.Size", "14");
    window.run(Command::Design(Action::Select("LMXButton1".into())));
    window.settle();
    assert_eq!(prop(&window, "Font.Size").value, "14", "o do formulário");
    window.run(Command::Design(Action::Undo));
    window.settle();

    // Um painel por cima do botão, e depois por trás
    window.add("TLMXPanel", 300.0, 60.0);
    window.run(Command::Design(Action::Move { name: "LMXPanel1".into(), left: 30, top: 30, size: Some((120, 60)), gesture: 0 }));
    window.settle();
    assert_eq!(pixel(&window, 48, 45), [255, 255, 255]);
    let order = |w: &mut Window, name: &str, step| {
        w.run(Command::Design(Action::Reorder { name: name.into(), step }));
        w.settle();
        assert_eq!(w.designer().message, "");
    };
    order(&mut window, "LMXButton1", "last");
    assert_ne!(pixel(&window, 48, 45), [255, 255, 255]);
    let lfm = window.lfm();
    assert!(lfm.find("LMXPanel1") < lfm.find("LMXButton1"), "a ordem fica gravada: {lfm}");
    order(&mut window, "LMXButton1", "first");
    assert_eq!(pixel(&window, 48, 45), [255, 255, 255]);
    window.run(Command::Design(Action::Undo));
    window.settle();
    assert_eq!(window.lfm(), lfm);

    // O programa lê tudo isso, também o que só a fonte da LCL tem
    compile(&mut window);
    let project = window.view.workspace.project.as_ref().unwrap();
    let (lpr, exe) = (project.file.with_extension("lpr"), project.executable.clone());
    let source = std::fs::read_to_string(&lpr).unwrap();
    let begin = source.rfind("begin").unwrap();
    let source = source[..begin].replacen("LMX.Forms,", "Classes, SysUtils, LMX.Graphics, LMX.Controls, LMX.Forms,", 1)
        + "var\n  Answer: TStringList;\nbegin\n  Answer := TStringList.Create;\n  try\n    \
           Application.Initialize;\n    Application.CreateForm(TForm1, Form1);\n    with Form1 do\n      \
           Answer.Text := Format('%x %s %s %x %s %d %s %s', [Integer(Color), BoolToStr(LMXLabel1.TextFont.Bold, True), \
           LMXLabel1.ShownHint, LMXLabel1.FontColor(0), BoolToStr(LMXButton1.Visible or LMXButton1.Enabled, True), \
           LMXButton1.Cursor, BoolToStr(LMXButton1.Color = clLime, True), BoolToStr(LMXButton1.ParentFont, True)]);\n  \
           except\n    on E: Exception do\n      Answer.Text := E.ClassName + ': ' + E.Message;\n  end;\n  \
           Answer.SaveToFile('resposta.txt');\nend.\n";
    std::fs::write(&lpr, source).unwrap();
    compile(&mut window);
    let folder = exe.parent().unwrap();
    let mut program = Process::new(&exe).current_dir(folder).spawn().unwrap();
    let start = std::time::Instant::now();
    while program.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = program.kill();
    let _ = program.wait();
    let answer = std::fs::read_to_string(folder.join("resposta.txt")).expect("o programa não respondeu");
    assert_eq!(answer.trim(), "F0CAA6 True O nome FF000080 False -21 True True");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn links_every_event_of_lmx_controls() {
    use pascraft::controller::pascraft_designer::Action;
    let dir = temp_dir("lmx eventos");
    let mut window = window(&dir, ProjectKind::Lmx);
    let events = |w: &Window| -> Vec<String> {
        let props = w.designer().design.props.iter();
        props.map(|p| p.name.clone()).filter(|name| name.starts_with("On")).collect()
    };
    let link = |w: &mut Window, name: &str, prop: &str| {
        w.run(Command::Design(Action::LinkEvent { name: name.into(), prop: prop.into(), method: String::new() }));
        w.settle();
        assert_eq!(w.designer().message, "", "{name}.{prop}");
    };
    let order = |w: &Window| w.designer().design.props.iter().find(|p| p.name == "TabOrder").map(|p| p.value.clone());

    let form = events(&window);
    for name in ["OnClose", "OnCloseQuery", "OnActivate", "OnResize", "OnKeyDown", "OnMouseWheel"] {
        assert!(form.iter().any(|e| e == name), "{name}: {form:?}");
    }
    let mut all = vec![("Form1".to_string(), form)];
    let classes = ["TLMXLabel", "TLMXButton", "TLMXEdit", "TLMXPanel", "TLMXDBGrid"];
    for (i, class) in classes.iter().enumerate() {
        let (x, y) = [(16.0, 16.0), (16.0, 48.0), (16.0, 88.0), (240.0, 16.0), (16.0, 144.0)][i];
        window.add(class, x, y);
        window.settle();
        let found = events(&window);
        assert!(found.len() >= 9, "{class}: {found:?}");
        assert_eq!(found.iter().any(|e| e == "OnDblClick"), *class != "TLMXButton", "{class}: {found:?}");
        assert_eq!(found.iter().any(|e| e == "OnKeyPress"), !["TLMXLabel", "TLMXPanel"].contains(class), "{class}: {found:?}");
        // O rótulo não entra na ordem do Tab
        let expected = if i == 0 { None } else { Some((i - 1).to_string()) };
        assert_eq!(order(&window), expected, "{class}");
        all.push((format!("{}1", &class[1..]), found));
    }

    // A ordem do Tab não depende da ordem do desenho
    window.run(Command::Design(Action::Select("LMXEdit1".into())));
    window.settle();
    window.set("TabOrder", "0");
    window.settle();
    assert_eq!(order(&window).as_deref(), Some("0"));
    window.run(Command::Design(Action::Select("LMXButton1".into())));
    window.settle();
    assert_eq!(order(&window).as_deref(), Some("1"));

    // Dois cliques em um campo de texto, no designer, continuam abrindo o OnChange
    link(&mut window, "LMXEdit1", "");
    assert!(window.code().contains("procedure TForm1.LMXEdit1Change"), "{}", window.code());
    for (name, events) in all {
        for event in events {
            link(&mut window, &name, &event);
        }
    }
    // Salvar apaga os métodos vazios
    let body = "begin\n  if Self = nil then Exit;\nend;";
    let code = window.code().replace("begin\n\nend;", body).replace("begin\n  \nend;", body);
    let index = window.view.workspace.active.unwrap();
    let buffer = &mut window.view.workspace.documents[index].buffer;
    buffer.select_all();
    buffer.insert(&code);
    window.run(Command::Save { overwrite: false });
    let lfm = window.lfm();
    assert!(lfm.contains("OnCloseQuery = FormCloseQuery"), "{lfm}");
    assert!(lfm.contains("OnDblClick = LMXDBGrid1DblClick"), "{lfm}");

    compile(&mut window);
    let exe = window.view.workspace.project.as_ref().unwrap().executable.clone();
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
fn changes_the_lines_of_an_edit() {
    let dir = temp_dir("lmx campo");
    let mut window = window(&dir, ProjectKind::Lmx);
    window.add("TLMXEdit", 40.0, 40.0);
    let prop = |w: &Window, name: &str| {
        let props = &w.designer().design.props;
        props.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("sem {name}")).value.clone()
    };
    assert_eq!((prop(&window, "FocusLine.Width"), prop(&window, "Border.Width")), ("2".into(), "1".into()));
    for (name, value) in [
        ("FocusLine.Color", "clRed"),
        ("FocusLine.Width", "3"),
        ("FocusLine.Sides", "[lsBottom]"),
        ("Border.Visible", "False"),
        ("CornerRadius", "0"),
        ("Alignment", "taCenter"),
        ("PasswordChar", "*"),
        ("TextHint", "Sua senha"),
        ("CharCase", "ecUppercase"),
    ] {
        window.set(name, value);
        window.settle();
        assert_eq!(window.designer().message, "", "{name}");
        assert_eq!(prop(&window, name).trim_matches('\''), value, "{name}");
    }
    let lfm = window.lfm();
    for line in ["FocusLine.Color = clRed", "FocusLine.Sides = [lsBottom]", "Border.Visible = False"] {
        assert!(lfm.contains(line), "{line}: {lfm}");
    }
    compile(&mut window);
    let exe = window.view.workspace.project.as_ref().unwrap().executable.clone();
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
fn a_dialog_answers_with_its_buttons() {
    let dir = temp_dir("lmx modal");
    let mut window = window(&dir, ProjectKind::Lmx);
    let prop = |w: &Window, name: &str| {
        let props = &w.designer().design.props;
        props.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("sem {name}")).value.clone()
    };
    let change = |w: &mut Window, name: &str, value: &str| {
        w.set(name, value);
        w.settle();
        assert_eq!(w.designer().message, "", "{name}");
        assert_eq!(prop(w, name), value, "{name}");
    };
    window.add("TLMXLabel", 40.0, 40.0);
    change(&mut window, "AutoSize", "True");
    let narrow: i32 = prop(&window, "Width").parse().unwrap();
    change(&mut window, "Caption", "Um texto bem maior que o nome do rótulo");
    let wide: i32 = prop(&window, "Width").parse().unwrap();
    assert!(wide > narrow + 50, "no designer também: {narrow} e {wide}");
    window.add("TLMXPanel", 240.0, 120.0);
    assert_eq!(prop(&window, "Caption"), "");
    change(&mut window, "VerticalAlignment", "taAlignTop");
    change(&mut window, "Border.Sides", "[lsLeft]");
    window.add("TLMXButton", 40.0, 120.0);
    assert_eq!(prop(&window, "ModalResult"), "mrNone");
    change(&mut window, "ModalResult", "mrYes");
    change(&mut window, "Default", "True");
    change(&mut window, "Border.Color", "clRed");
    assert_eq!(prop(&window, "Border.Visible"), "True");
    assert!(window.lfm().contains("ModalResult = 6"), "{}", window.lfm());

    // O programa abre o próprio formulário, aperta o Enter e escreve a resposta
    window.run(Command::Save { overwrite: false });
    let project = window.view.workspace.project.as_ref().unwrap();
    let (exe, main) = (project.executable.clone(), project.file.with_extension("lpr"));
    let code = std::fs::read_to_string(&main).unwrap().replace("\r\n", "\n");
    let code = code.replacen("LMX.Forms,", "Windows, Messages, SysUtils, Classes, LMX.Forms, LMX.Controls,", 1);
    let code = code.replacen(
        "begin\n",
        "type\n  TAnswer = class\n    procedure Show(Sender: TObject);\n  end;\n\n\
         procedure TAnswer.Show(Sender: TObject);\nbegin\n  \
         PostMessageW(TLMXForm(Sender).Handle, WM_KEYDOWN, VK_RETURN, 0);\nend;\n\n\
         var\n  Asked: TForm1;\n  Text: TStringList;\n\nbegin\n  \
         Application.Initialize;\n  Asked := TForm1.Create(nil);\n  Asked.OnShow := @TAnswer(nil).Show;\n  Text := TStringList.Create;\n  \
         if Asked.ShowModal = mrYes then\n    Text.Text := Application.Title\n  else\n    Text.Text := 'outro';\n  \
         Text.SaveToFile('resposta.txt');\n  Halt(0);\n",
        1,
    );
    std::fs::write(&main, &code).unwrap();
    compile(&mut window);
    let folder = exe.parent().unwrap();
    // Com acento também no nome do programa
    let accented = folder.join("programação.exe");
    std::fs::copy(&exe, &accented).unwrap();
    let mut program = Process::new(&accented).current_dir(folder).spawn().unwrap();
    for _ in 0..100 {
        if program.try_wait().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = program.kill();
    let _ = program.wait();
    assert_eq!(std::fs::read_to_string(folder.join("resposta.txt")).unwrap().trim(), "programação", "{code}");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn changes_the_options_and_columns_of_a_grid() {
    use pascraft::controller::pascraft_designer::Action;
    let dir = temp_dir("lmx opcoes da grade");
    let mut window = window(&dir, ProjectKind::Lmx);
    window.add("TLMXDBGrid", 16.0, 16.0);
    let prop = |w: &Window, name: &str| w.designer().design.props.iter().find(|p| p.name == name).map(|p| p.value.clone());
    let set = |w: &mut Window, name: &str, value: &str| {
        w.set(name, value);
        w.settle();
        assert_eq!(w.designer().message, "", "{name}");
    };
    assert!(prop(&window, "Options").unwrap().contains("dgRowLines"));
    assert_eq!(prop(&window, "ConfirmDelete"), None, "só em Options");
    set(&mut window, "Options", "[dgTitles,dgIndicator,dgColumnMove,dgColLines]");
    set(&mut window, "DefaultRowHeight", "32");
    window.run(Command::Design(Action::EditItem {
        name: "LMXDBGrid1".into(),
        prop: "Columns".into(),
        step: "add",
        index: 0,
    }));
    window.settle();
    let column = [
        ("FieldName", "saldo"), ("Alignment", "taCenter"), ("Color", "clYellow"), ("Font.Color", "clRed"), ("Visible", "False"),
    ];
    for (name, value) in column {
        set(&mut window, &format!("Columns.0.{name}"), value);
        assert_eq!(prop(&window, &format!("Columns.0.{name}")).as_deref(), Some(value));
    }
    let lfm = window.lfm();
    for text in ["dgColumnMove", "DefaultRowHeight = 32", "Alignment = taCenter", "Font.Color = clRed", "Visible = False"] {
        assert!(lfm.contains(text), "{text}: {lfm}");
    }

    // O que a pessoa escreve no evento compila só com o uses que a IDE pôs
    window.run(Command::Design(Action::LinkEvent {
        name: "LMXDBGrid1".into(),
        prop: "OnDrawColumnCell".into(),
        method: String::new(),
    }));
    window.settle();
    assert_eq!(window.designer().message, "");
    window.frame(vec![]);
    window.type_text("if gdSelected in State then LMXDBGrid1.DefaultDrawColumnCell(Canvas, Rect, DataCol, Column, State);");
    window.frame(vec![]);
    let code = window.code();
    assert!(code.contains("const Canvas: ILMXCanvas") && code.contains("DefaultDrawColumnCell"), "{code}");
    compile(&mut window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
