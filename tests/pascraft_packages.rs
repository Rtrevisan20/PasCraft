//! Instala pacotes de componentes de verdade e usa o que eles trazem em um projeto.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use pascraft::controller::pascraft_designer::Action;
use pascraft::controller::pascraft_lazarus::lazarus_dir;
use pascraft::model::pascraft_folders::components;
use pascraft::model::pascraft_project::ProjectKind;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_messages::Severity;
use pascraft::model::pascraft_packages::PackageFinder;

/// Um pacote que ninguém compilou ainda, com uma unit que registra um componente.
fn package(folder: &Path, name: &str, register: &str) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    let unit = format!(
        "unit {name}Unit;\n{{$mode objfpc}}{{$H+}}\ninterface\nuses Classes, Controls, ExtCtrls;\n\
         type T{name} = class(TPanel)\nprivate\n  FSabor: String;\npublished\n  \
         property Sabor: String read FSabor write FSabor;\nend;\nprocedure Register;\n\
         implementation\nprocedure Register;\nbegin\n  {register}\nend;\nend.\n"
    );
    std::fs::write(folder.join(format!("{}unit.pas", name.to_lowercase())), unit).unwrap();
    let lpk = folder.join(format!("{name}.lpk"));
    let xml = format!(
        r#"<?xml version="1.0"?><CONFIG><Package Version="5"><Name Value="{name}"/>
        <CompilerOptions><SearchPaths><UnitOutputDirectory Value="lib"/></SearchPaths></CompilerOptions>
        <Files><Item><Filename Value="{}unit.pas"/><HasRegisterProc Value="True"/>
        <UnitName Value="{name}Unit"/></Item></Files>
        <RequiredPkgs><Item><PackageName Value="LCL"/></Item></RequiredPkgs></Package></CONFIG>"#,
        name.to_lowercase()
    );
    std::fs::write(&lpk, xml).unwrap();
    lpk
}

fn install(window: &mut Window, lpk: PathBuf) -> Result<String, String> {
    window.run(Command::InstallPackage(lpk));
    let start = Instant::now();
    while window.view.workspace.packages.working().is_some() {
        assert!(start.elapsed() < Duration::from_secs(50), "a instalação não terminou");
        std::thread::sleep(Duration::from_millis(20));
        window.frame(vec![]);
    }
    window.settle();
    window.view.workspace.packages.result.clone().unwrap()
}

fn in_palette(window: &Window, class: &str) -> bool {
    window.designer().palette.iter().any(|i| i.class == class)
}

fn compile(window: &mut Window) {
    window.run(Command::Compile);
    window.settle();
    let errors: Vec<_> = window
        .view
        .workspace
        .messages
        .iter()
        .filter(|m| m.severity == Severity::Error)
        .map(|m| m.text.clone())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

/// Projeto e configuração próprios, sem os pacotes de quem roda os testes.
fn window(dir: &Path) -> Window {
    let project = dir.join("projeto");
    std::fs::create_dir_all(&project).unwrap();
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::NewProject(project, ProjectKind::Window));
    window.settle();
    window
}

fn lpi(window: &Window) -> String {
    let project = window.view.workspace.project.as_ref().unwrap();
    std::fs::read_to_string(&project.file).unwrap()
}

#[test]
fn installs_uses_and_removes_a_package() {
    let dir = temp_dir("pacote");
    let mut window = window(&dir);
    let source = dir.join("doce");
    let lpk = package(&source, "Doce", "RegisterComponents('Doces', [TDoce]);");

    let text = install(&mut window, lpk.clone()).unwrap();
    assert!(text.contains("TDoce"), "{text}");
    assert!(in_palette(&window, "TDoce") && in_palette(&window, "TButton"));
    let generated = std::fs::read_dir(&source).unwrap().count();
    assert_eq!(generated, 2, "instalar não escreve na pasta do pacote");

    window.add("TDoce", 40.0, 48.0);
    window.settle();
    window.set("Sabor", "limão");
    assert!(window.code().contains("DoceUnit"), "{}", window.code());
    assert!(window.lfm().contains("object Doce1: TDoce"), "{}", window.lfm());
    compile(&mut window);
    let text = lpi(&window);
    assert!(text.contains(r#"<PackageName Value="Doce"/>"#) && text.contains("Doce.lpk"), "{text}");

    // A lista fica guardada
    let mut other = Window::with_config(&dir.join("config"));
    other.frame(vec![]);
    assert!(other.view.workspace.packages.is_installed("doce"));
    drop(other);

    window.run(Command::UninstallPackage("Doce".into()));
    window.settle();
    assert!(!in_palette(&window, "TDoce"));
    let error = window.designer().load_error.clone().unwrap_or_default();
    assert!(error.contains("TDoce") && error.contains("não está instalado"), "{error}");

    // Nada se perdeu: instalar de novo traz o formulário de volta
    install(&mut window, lpk).unwrap();
    assert!(window.designer().load_error.is_none());
    assert!(window.designer().design.find("Doce1").is_some());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Um projeto que usa um componente que esta IDE não tem: a janela pergunta ao abrir.
#[test]
fn removes_a_missing_component_from_the_project() {
    remove_missing("componente que falta", true);
}

#[test]
fn removes_a_component_whose_package_is_gone() {
    remove_missing("pacote que sumiu", false);
}

/// `here`: o pacote está no disco, só não está instalado.
fn remove_missing(name: &str, here: bool) {
    let dir = temp_dir(name);
    let mut window = window(&dir);
    install(&mut window, package(&dir.join("doce"), "Doce", "RegisterComponents('Doces', [TDoce]);")).unwrap();
    window.add("TDoce", 40.0, 40.0);
    window.set("Height", "100");
    // Um botão dentro dele, e um rótulo que aponta para ele
    window.add("TButton", 60.0, 60.0);
    window.add("TLabel", 40.0, 200.0);
    window.set("FocusControl", "Doce1");
    let new = window.view.workspace.suggest_unit(true);
    window.run(Command::NewUnit(new));
    window.settle();
    window.add("TDoce", 40.0, 40.0);
    window.add("TEdit", 40.0, 200.0);
    window.run(Command::SaveAll { overwrite: true });
    let project = window.view.workspace.project.as_ref().unwrap().clone();
    let read = |name: &str| std::fs::read_to_string(project.folder().join(name)).unwrap();
    assert!(read("unit1.lfm").contains("FocusControl = Doce1") && read("unit2.pas").contains("DoceUnit"));
    assert!(lpi(&window).contains("\"Doce\""));
    drop(window);

    if !here {
        std::fs::remove_dir_all(dir.join("doce")).unwrap();
    }
    let mut window = Window::with_config(&dir.join("outra"));
    let wait = |window: &mut Window| {
        let start = Instant::now();
        while !window.view.missing.open {
            assert!(start.elapsed() < Duration::from_secs(40), "a janela não abriu");
            std::thread::sleep(Duration::from_millis(10));
            window.frame(vec![]);
        }
        window.settle();
    };
    window.run(Command::Open(project.file.clone()));
    wait(&mut window);
    let missing = &window.view.workspace.missing;
    assert_eq!((missing.len(), missing[0].class.as_str(), missing[0].places.len()), (1, "TDoce", 2));
    let before = [read("unit1.lfm"), read("unit1.pas"), read("unit2.lfm"), read("unit2.pas"), lpi(&window)];

    // Cancelar não muda nada, e o designer oferece a janela de novo
    let press = |window: &mut Window, text: &str| {
        window.frame(vec![]);
        let at = window.find_text(text).unwrap_or_else(|| panic!("{text}"));
        window.click(at);
        window.settle();
    };
    press(&mut window, "Cancelar");
    assert!(!window.view.missing.open);
    assert_eq!([read("unit1.lfm"), read("unit1.pas"), read("unit2.lfm"), read("unit2.pas"), lpi(&window)], before);
    window.run(Command::ShowForm(true));
    window.settle();
    press(&mut window, "Instalar ou remover...");
    wait(&mut window);
    press(&mut window, "Instalar...");
    assert!(window.view.packages.open && !window.view.missing.open);
    window.view.packages.open = false;
    press(&mut window, "Instalar ou remover...");
    press(&mut window, "Remover do projeto...");
    press(&mut window, "Remover");
    let start = Instant::now();
    while window.view.workspace.status.starts_with("Procurando") {
        assert!(start.elapsed() < Duration::from_secs(50), "a remoção não terminou");
        std::thread::sleep(Duration::from_millis(10));
        window.frame(vec![]);
    }
    window.settle();

    // Saiu dos dois formulários, dos dois códigos e do projeto; o resto ficou
    let status = &window.view.workspace.status;
    assert!(status.starts_with("3 componentes saíram do projeto."), "{status}");
    assert!(window.view.workspace.missing.is_empty());
    for name in ["unit1.lfm", "unit1.pas", "unit2.lfm", "unit2.pas"] {
        assert!(!read(name).contains("Doce"), "{name}: {}", read(name));
    }
    assert!(read("unit1.lfm").contains("Label1: TLabel") && read("unit2.pas").contains("Edit1: TEdit;"));
    assert!(read("unit1.pas").contains("Forms") && read("unit2.pas").contains("StdCtrls"));
    assert!(!read("unit1.lfm").contains("FocusControl") && !read("unit1.pas").contains("Button1"));
    assert!(!lpi(&window).contains("Doce") && lpi(&window).contains("LCL"), "{}", lpi(&window));
    assert_eq!(window.designer().load_error, None);
    assert!(window.designer().design.find("Label1").is_some() || window.designer().design.find("Edit1").is_some());
    compile(&mut window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_bad_package_changes_nothing() {
    let dir = temp_dir("defeito");
    let mut window = window(&dir);
    window.add("TButton", 40.0, 48.0);
    window.settle();
    for (name, register, expected) in [
        ("Quebrado", "NaoExiste;", "NaoExiste"),
        ("Fecha", "Halt(1);", "fechou"),
        ("Falha", "raise TObject.Create;", ""),
        ("Vazio", "", "não traz componentes"),
    ] {
        let lpk = package(&dir.join(name), name, register);
        let error = install(&mut window, lpk).unwrap_err();
        assert!(error.contains(expected), "{name}: {error}");
        assert!(!window.view.workspace.packages.is_installed(name));
    }
    assert!(window.designer().design.find("Button1").is_some());
    window.add("TEdit", 40.0, 120.0);
    window.settle();
    assert!(window.designer().design.find("Edit1").is_some(), "o designer continua funcionando");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn uses_a_package_that_comes_with_lazarus() {
    let dir = temp_dir("datas");
    let mut window = window(&dir);
    let lpk = r"datetimectrls\design\datetimectrlsdsgn.lpk";
    install(&mut window, components(&lazarus_dir()).join(lpk)).unwrap();
    window.add("TDateTimePicker", 40.0, 48.0);
    window.settle();
    compile(&mut window);
    // O programa depende dos componentes, e não do pacote que os registra na IDE
    let text = lpi(&window);
    assert!(text.contains(r#"<PackageName Value="DateTimeCtrls"/>"#), "{text}");
    assert!(!text.contains("DateTimeCtrlsDsgn") && !text.contains("DefaultFilename"), "{text}");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Os componentes personalizáveis que vêm com a IDE.
#[test]
fn draws_our_own_components() {
    let dir = temp_dir("pacote nosso");
    let mut window = window(&dir);
    let lpk = Path::new(env!("CARGO_MANIFEST_DIR")).join("componentes/PasCraftUI/PasCraftUI.lpk");
    install(&mut window, lpk).unwrap();
    assert!(in_palette(&window, "TPcButton") && in_palette(&window, "TPcPanel"));
    let pixel = |w: &Window, x: usize, y: usize| {
        let at = (y * w.designer().design.width + x) * 4;
        let bgra = &w.designer().image[at..at + 3];
        [bgra[2], bgra[1], bgra[0]]
    };
    let empty = pixel(&window, 40, 40);
    window.add("TPcPanel", 40.0, 40.0);
    window.set("Radius", "20");
    window.set("Look.Color", "clRed");
    window.set("Look.ColorTo", "clBlue");
    window.set("Look.BorderColor", "clLime");
    window.set("Look.BorderWidth", "4");
    window.set("Caption", "");
    assert_eq!(pixel(&window, 41, 41), empty, "o canto mostra o formulário");
    assert_eq!(pixel(&window, 140, 41), [0, 255, 0]);
    let (top, bottom) = (pixel(&window, 140, 48), pixel(&window, 140, 152));
    assert!(top[0] > 220 && top[2] < 40 && bottom[0] < 40 && bottom[2] > 220, "{top:?} {bottom:?}");

    // O botão dentro do painel mostra o painel nos cantos, também depois de o painel mudar
    window.add("TPcButton", 88.0, 80.0);
    assert_eq!(window.designer().design.find("PcButton1").unwrap().parent, "PcPanel1");
    window.set("Radius", "18");
    let corner = pixel(&window, 89, 81);
    assert!(corner[0] > 120 && corner[1] < 10, "{corner:?}");
    window.run(Command::Design(Action::Select("PcPanel1".into())));
    window.set("Look.Color", "clBlue");
    assert_eq!(pixel(&window, 89, 81), [0, 0, 255]);
    window.set("Shadow.Opacity", "120");
    assert_ne!(pixel(&window, 140, 41), [0, 255, 0], "a borda recua para caber a sombra");

    window.run(Command::Save { overwrite: false });
    let lfm = window.lfm();
    assert!(lfm.contains("Look.BorderWidth = 4") && lfm.contains("Shadow.Opacity = 120"), "{lfm}");
    compile(&mut window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Projetos antigos, como alguns exemplos do Lazarus, vêm sem o .res e sem pedir o manifesto.
#[test]
fn compiles_an_old_project_without_its_resource() {
    let dir = temp_dir("sem-recurso");
    let window = window(&dir);
    let project = window.view.workspace.project.as_ref().unwrap();
    let (file, res) = (project.file.clone(), project.main.with_extension("res"));
    drop(window);
    std::fs::remove_file(&res).unwrap();
    let xml = std::fs::read_to_string(&file).unwrap();
    let old: String = xml.lines().filter(|l| !l.contains("UseXPManifest")).collect();
    assert_ne!(old.len(), xml.lines().map(str::len).sum::<usize>());
    std::fs::write(&file, old).unwrap();

    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::Open(file));
    assert!(!window.view.workspace.project.as_ref().unwrap().manifest);
    compile(&mut window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Um .rc à moda antiga, como os que vêm em projetos velhos.
#[test]
fn compiles_an_old_resource_script() {
    // O windres do GNU, que vem com o Lazarus, não aceita espaço no caminho
    let dir = std::env::temp_dir().join(format!("pascraft-rc-antigo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut window = window(&dir);
    let rc = "#define DADOS 10\n/* \"não é texto\" */\n1 DADOS MOVEABLE PURE\n{\n \"abc\"\n \"d\"\"PURE\"\n}\n";
    std::fs::write(dir.join("velho.rc"), rc).unwrap();
    // Muda a unit no disco e abre o projeto de novo
    window.run(Command::SaveAll { overwrite: false });
    drop(window);
    let unit = dir.join("unit1.pas");
    let source = std::fs::read_to_string(&unit).unwrap();
    std::fs::write(&unit, source.replace("{$R *.lfm}", "{$R *.lfm}\n{$R velho.rc}")).unwrap();
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::Open(dir.join("projeto.lpi")));
    compile(&mut window);
    let left: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".rc"))
        .collect();
    assert_eq!(left, ["velho.rc"]);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Sem lista guardada, os pacotes mais usados já estão instalados.
#[test]
fn starts_with_the_common_packages() {
    let dir = temp_dir("de-fabrica");
    let start = Instant::now();
    let mut window = window(&dir);
    let list = dir.join("config").join("packages.json");
    drop(window);
    std::fs::remove_file(&list).unwrap();

    window = Window::with_list(&dir.join("config"), None);
    window.run(Command::Open(dir.join("projeto.lpi")));
    window.run(Command::ShowForm(true));
    println!("pronto em {:?}", start.elapsed());
    assert_eq!(window.designer().load_error, None);
    let names: Vec<_> =
        window.view.workspace.packages.installed().iter().map(|p| p.name.clone()).collect();
    assert_eq!(names.len(), 13, "{names:?}");
    for class in [
        "TButton", "TSynEdit", "TSQLQuery", "TSQLite3Connection", "TDbf", "TSdfDataSet",
        "TMemDataset", "TChart", "TLazVirtualStringTree", "TIpHtmlPanel", "TTICheckBox",
        "TDateTimePicker", "TDividerBevel", "TPrinterSetupDialog", "TDBGrid",
    ] {
        assert!(in_palette(&window, class), "{class} não está na paleta");
    }
    // O DBF pergunta a pasta do programa à IDE do Lazarus, que aqui não existe
    window.add("TDbf", 400.0, 16.0);
    assert!(window.designer().design.find("Dbf1").is_some(), "{}", window.designer().message);
    // Usar um deles leva o pacote para o projeto, que compila
    for (class, y) in [("TSynEdit", 16.0), ("TChart", 120.0), ("TDateTimePicker", 280.0)] {
        window.add(class, 16.0, y);
    }
    compile(&mut window);
    drop(window);

    // A lista antiga, só com o que a pessoa instalou, ganha os de fábrica uma vez
    std::fs::write(&list, "[]").unwrap();
    let window = Window::with_list(&dir.join("config"), None);
    assert!(window.view.workspace.packages.is_installed("SynEditDsgn"));
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

const USES_BOTH: &str = "program Usa;\n{$mode objfpc}{$H+}\nuses\n  SysUtils, CraftArgon2, CraftLog, CraftSkia;\n\
    begin\n  if SkiaRect(1, 2, 3, 4).Left <> 1 then Halt(1);\n  Log.Info('a senha confere: %s',\n    \
    [BoolToStr(TCraftArgon2.VerifyPassword(TCraftArgon2.HashPassword('abc'), 'abc'), True)]);\nend.\n";

fn wrote_the_log(exe: &Path) {
    assert!(std::process::Command::new(exe).status().unwrap().success());
    let log = std::fs::read_to_string(exe.with_extension("log")).unwrap();
    assert!(log.contains("INFO ") && log.contains("a senha confere: True"), "{log}");
}

/// O CraftArgon2 e o CraftLog não têm componentes: basta o `uses`, e o projeto passa a pedir o pacote.
#[test]
fn uses_the_libraries_of_the_ide() {
    let dir = temp_dir("bibliotecas");
    let project = dir.join("projeto");
    std::fs::create_dir_all(&project).unwrap();
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::NewProject(project, ProjectKind::Console));
    window.settle();
    assert!(!lpi(&window).contains("CraftLog"));
    // Antes do `uses`, a IDE já sabe que elas existem, para completar e procurar units
    let start = Instant::now();
    while window.view.workspace.units.index().origin("craftlog").is_none() {
        assert!(start.elapsed() < Duration::from_secs(30), "a IDE não achou o CraftLog");
        std::thread::sleep(Duration::from_millis(50));
        window.frame(vec![]);
    }
    let index = window.view.workspace.active.unwrap();
    let buffer = &mut window.view.workspace.documents[index].buffer;
    buffer.select_all();
    buffer.insert(USES_BOTH);
    compile(&mut window);
    let saved = lpi(&window);
    assert!(saved.contains("CraftArgon2") && saved.contains("CraftLog") && saved.contains("CraftSkia"), "{saved}");
    wrote_the_log(&window.view.workspace.project.as_ref().unwrap().executable.clone());
    drop(window);

    // Um programa sozinho, sem projeto
    let program = dir.join("usa.pas");
    std::fs::write(&program, USES_BOTH).unwrap();
    let mut window = Window::with_config(&dir.join("config2"));
    window.run(Command::Open(program.clone()));
    compile(&mut window);
    wrote_the_log(&program.with_extension("exe"));
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Uma unit do projeto com o mesmo nome vale mais do que a da IDE.
#[test]
fn prefers_a_unit_of_the_project_over_a_library() {
    let dir = temp_dir("biblioteca-propria");
    let project = dir.join("projeto");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        dir.join("CraftLog.pas"),
        "unit CraftLog;\n{$mode objfpc}{$H+}\ninterface\nconst MINHA = 1;\nimplementation\nend.\n",
    )
    .unwrap();
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::NewProject(project, ProjectKind::Console));
    window.settle();
    let index = window.view.workspace.active.unwrap();
    let buffer = &mut window.view.workspace.documents[index].buffer;
    buffer.select_all();
    buffer.insert("program Usa;\nuses\n  CraftLog;\nbegin\n  WriteLn(MINHA);\nend.\n");
    compile(&mut window);
    assert!(!lpi(&window).contains("CraftLog.lpk"), "{}", lpi(&window));
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O projeto guarda onde o pacote de banco estava, e a IDE pode ter mudado de pasta.
#[test]
fn finds_the_database_package_after_a_move() {
    let old = PathBuf::from("C:/pasta que não existe/CraftDAC.lpk");
    let packages = [("CraftDAC".to_owned(), Some(old))];
    let found = PackageFinder::for_user(&lazarus_dir()).resolve(&packages);
    assert_eq!(found.warnings, Vec::<String>::new());
    assert!(found.owners.contains_key("craftdac.db"), "{:?}", found.sources);
}
