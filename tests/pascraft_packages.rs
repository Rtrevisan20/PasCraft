//! Instala pacotes de componentes de verdade e usa o que eles trazem em um projeto.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use pascraft::controller::pascraft_host_build::lazarus_dir;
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
    window.run(Command::NewProject(project));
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
