//! Instala pacotes de componentes de verdade e usa o que eles trazem em um projeto.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::Event;
use pascraft::controller::pascraft_designer::Action;
use pascraft::controller::pascraft_lazarus::lazarus_dir;
use pascraft::model::pascraft_project::ProjectKind;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_messages::Severity;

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
    let lpk = r"components\datetimectrls\design\datetimectrlsdsgn.lpk";
    install(&mut window, lazarus_dir().join(lpk)).unwrap();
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
    let lpk = Path::new(env!("CARGO_MANIFEST_DIR")).join("componentes/PasCraftUI.lpk");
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
/// Precisa da DLL do Skia em `lmx`: `sh lmx/baixar-skia.sh`.
#[test]
fn draws_and_moves_lmx_controls() {
    let dir = temp_dir("pacote lmx");
    let mut window = window(&dir);
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("lmx");
    if !folder.join("libSkiaSharp.dll").is_file() {
        eprintln!("sem a DLL do Skia: rode lmx/baixar-skia.sh");
        return;
    }
    install(&mut window, folder.join("LMX.lpk")).unwrap();
    assert!(in_palette(&window, "TLmxPanel") && in_palette(&window, "TLmxButton"));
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

    // E aceita um tamanho novo pelo Inspetor
    window.set("Width", "240");
    window.run(Command::Save { overwrite: false });
    let lfm = window.lfm().replace("\r\n", "\n");
    assert!(lfm.contains("  object LmxPanel1: TLmxPanel\n    Left = 120\n    Top = 88\n    Width = 240"), "{lfm}");
    assert!(lfm.contains("    object LmxButton1: TLmxButton\n      Left = 24\n      Top = 24"), "{lfm}");
    assert!(lfm.contains("Caption = 'Olá, ação'"), "{lfm}");

    // Um componente da LCL não entra em um painel do LMX, e nada quebra
    window.view.choose_tool("TButton");
    let inside = window.at(200.0, 180.0);
    window.click(inside);
    assert!(window.designer().message.contains("não aceita"), "{}", window.designer().message);
    assert!(window.designer().design.find("Button1").is_none());
    assert!(window.designer().design.find("LmxPanel1").is_some());
    if let Some(folder) = std::env::var_os("LMX_IMAGEM") {
        let design = &window.designer().design;
        let head = format!("{} {}\n", design.width, design.height);
        let mut data = head.into_bytes();
        data.extend(&window.designer().image);
        std::fs::write(Path::new(&folder).join("designer.bgra"), data).unwrap();
    }
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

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
    assert_eq!(names.len(), 12, "{names:?}");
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
