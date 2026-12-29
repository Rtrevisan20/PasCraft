//! 32 e 64 bits, Debug e Release, e as pastas onde o programa sai.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command as Process;
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use pascraft::controller::pascraft_lazarus::{can_build, lazarus_dir};
use pascraft::controller::pascraft_workspace::{Command, IconChange};
use pascraft::model::pascraft_build_modes::Platform;
use pascraft::model::pascraft_messages::Severity;
use pascraft::view::pascraft_project_view::Page;
use pascraft::model::pascraft_project::{EXE_FOLDER, ProjectKind, add_packages};

const CONSOLE: &str = "program demo;\n{$mode objfpc}{$H+}\nuses SysUtils;\ntype\n  EMeu = class(Exception);\n\
    var\n  X: Extended;\n  Bits: Integer;\nbegin\n  X := 0.1;\n  Bits := SizeOf(Pointer) * 8;\n  \
    WriteLn(Bits, ' ', SizeOf(X), ' ', X:0:3);\n  try\n    raise EMeu.Create('não deu');\n  except\n  end;\n  asm\n    int $3\n  end;\n  WriteLn('fim');\nend.\n";

fn compile(window: &mut Window) {
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(!messages.iter().any(|m| m.severity == Severity::Error), "{messages:?}");
}

/// O tipo de máquina que o Windows lê no programa.
fn is_32(exe: &Path) -> bool {
    let data = fs::read(exe).unwrap_or_else(|e| panic!("{}: {e}", exe.display()));
    let header = u32::from_le_bytes(data[60..64].try_into().unwrap()) as usize;
    match u16::from_le_bytes(data[header + 4..header + 6].try_into().unwrap()) {
        0x14c => true,
        0x8664 => false,
        other => panic!("{other:x}"),
    }
}

fn output(exe: &Path) -> String {
    let output = Process::new(exe).output().unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn console(dir: &Path) -> Window {
    let mut window = Window::new_project(&dir.join("outro"));
    window.run(Command::NewProject(dir.join("demo.lpi"), ProjectKind::Console));
    window
}

/// Os testes de 32 bits precisam do Pascal que vai com a IDE.
fn has_32() -> bool {
    let result = can_build(&lazarus_dir(), Platform::Win32);
    if let Err(error) = &result {
        assert!(std::env::var_os("PASCRAFT_EXIGE_32").is_none(), "{error}");
        eprintln!("pulado: {error}");
    }
    result.is_ok()
}

#[test]
fn builds_debug_and_release_apart() {
    let dir = temp_dir("modos");
    let mut window = Window::with_config(&dir.join("config"));
    window.view.workspace.start_session(None);
    window.run(Command::NewProject(dir.join("demo.lpi"), ProjectKind::Window));
    compile(&mut window);
    window.run(Command::SetMode("Release".into()));
    compile(&mut window);
    let size = |mode: &str| fs::metadata(dir.join("win64").join(mode).join("demo.exe")).unwrap().len();
    assert!(size("Release") * 2 < size("Debug"), "{} {}", size("Release"), size("Debug"));

    // O modo volta com o projeto, e as opções são só dele
    let mut settings = window.view.workspace.settings().unwrap();
    assert_eq!((settings.optimization.as_str(), settings.debug_info), ("3", false));
    settings.checks[1] = true;
    settings.unit_paths = "comum".into();
    settings.target = format!("saida/{EXE_FOLDER}/loja");
    window.run(Command::SetProject(Box::new(settings), IconChange::Keep));
    window.run(Command::CloseProject);
    window.run(Command::Open(dir.join("demo.lpi")));
    assert_eq!(window.view.workspace.project.as_ref().unwrap().mode, "Release");
    assert!(window.view.workspace.settings().unwrap().checks[1]);
    compile(&mut window);
    assert!(dir.join(r"saida\win64\Release\loja.exe").is_file());
    window.run(Command::SetMode("Debug".into()));
    let debug = window.view.workspace.settings().unwrap();
    assert!(!debug.checks[1] && debug.debug_info);
    assert_eq!(debug.unit_paths, "comum", "as pastas valem para os dois modos");
    compile(&mut window);
    assert!(dir.join(r"saida\win64\Debug\loja.exe").is_file());
    drop(window);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_old_project_gets_the_modes() {
    let dir = temp_dir("modo unico");
    drop(Window::new_project(&dir));
    let file = dir.join("demo.lpi");
    let text = fs::read_to_string(&file).unwrap();
    let (start, end) = (text.find("<BuildModes>").unwrap(), text.find("</BuildModes>").unwrap());
    let one = "<BuildModes>\n      <Item Name=\"Default\" Default=\"True\"/>\n    ";
    let text = format!("{}{one}{}", &text[..start], &text[end..]);
    fs::write(&file, text.replace("$(TargetOS)/$(BuildMode)/demo", "demo")).unwrap();
    let mut window = Window::open(file);
    window.settle();
    assert_eq!(window.view.workspace.project.as_ref().unwrap().modes, ["Default"]);
    window.run(Command::CreateModes);
    assert_eq!(window.view.workspace.project.as_ref().unwrap().modes, ["Debug", "Release"]);
    compile(&mut window);
    let size = || fs::metadata(dir.join("demo.exe")).unwrap().len();
    let debug = size();
    window.run(Command::SetMode("Release".into()));
    compile(&mut window);
    assert!(size() * 2 < debug);
    drop(window);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_console_program_in_32_bits() {
    if !has_32() {
        return;
    }
    let dir = temp_dir("trinta e dois");
    let mut window = console(&dir);
    window.run(Command::CloseProject);
    fs::write(dir.join("demo.lpr"), CONSOLE).unwrap();
    window.run(Command::Open(dir.join("demo.lpi")));
    compile(&mut window);
    window.run(Command::SetPlatform(Platform::Win32));
    assert_eq!(window.view.workspace.status, "");
    compile(&mut window);
    let (new, old) = (dir.join(r"win32\Debug\demo.exe"), dir.join(r"win64\Debug\demo.exe"));
    assert!(is_32(&new) && !is_32(&old));
    assert!(output(&old).starts_with("64 8 0.100"));
    assert!(output(&new).starts_with("32 10 0.100"));

    // O depurador é de 64 bits, e acompanha um programa de 32
    window.run(Command::Open(dir.join("demo.lpr")));
    window.run(Command::ToggleBreakpoint(Some(11)));
    window.run(Command::Debug);
    window.settle();
    let mut paused = || {
        let start = Instant::now();
        while !window.view.workspace.debugger.as_ref().is_some_and(|d| d.is_paused()) {
            assert!(start.elapsed() < Duration::from_secs(20), "{:?}", window.view.workspace.messages);
            std::thread::sleep(Duration::from_millis(5));
            window.frame(vec![]);
        }
        let line = window.view.workspace.execution.as_ref().map_or(0, |(_, line)| line + 1);
        let text = window.view.workspace.debugger.as_ref().unwrap().text.clone();
        window.run(Command::Debug);
        (line, text)
    };
    assert_eq!(paused().0, 12);
    let (line, text) = paused();
    assert_eq!((line, text.as_str()), (14, "EMeu: não deu"));
    // Uma parada escrita no código também vale
    let line = paused().0;
    assert!((17..=20).contains(&line), "{line}");
    window.settle();
    window.run(Command::Stop);
    drop(window);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_window_in_32_bits() {
    if !has_32() {
        return;
    }
    let dir = temp_dir("janela de 32");
    let mut window = Window::new_project(&dir);
    window.run(Command::CloseProject);
    let (lpi, unit) = (dir.join("demo.lpi"), dir.join("unit1.pas"));
    let packages = ["Printer4Lazarus", "TAChartLazarusPkg", "SQLDBLaz", "DateTimeCtrls"];
    let packages = packages.map(|name| (name.to_owned(), None));
    fs::write(&lpi, add_packages(&fs::read_to_string(&lpi).unwrap(), &packages).unwrap()).unwrap();
    let code = fs::read_to_string(&unit).unwrap();
    let more = "Forms, Printers, TAGraph, SQLDB, DateTimePicker,";
    assert!(code.contains("Forms,"));
    fs::write(&unit, code.replacen("Forms,", more, 1)).unwrap();
    window.run(Command::Open(lpi));
    window.run(Command::SetPlatform(Platform::Win32));
    for mode in ["Debug", "Release"] {
        window.run(Command::SetMode(mode.into()));
        compile(&mut window);
        let exe = dir.join("win32").join(mode).join("demo.exe");
        assert!(is_32(&exe));
        let mut program = Process::new(&exe).spawn().unwrap();
        std::thread::sleep(Duration::from_secs(2));
        let ended = program.try_wait().unwrap();
        let _ = program.kill();
        let _ = program.wait();
        assert!(ended.is_none(), "{ended:?}");
    }
    drop(window);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn each_platform_and_mode_has_its_folder() {
    if !has_32() {
        return;
    }
    let dir = temp_dir("quatro pastas");
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::NewProject(dir.join("demo.lpi"), ProjectKind::Console));
    window.view.project_options.page = Page::Paths;
    window.view.project_options.open(&window.ctx.clone(), &window.view.workspace);
    window.settle();
    let draft = window.view.project_options.draft.as_mut().unwrap();
    assert_eq!(draft.folders, ["", "", "", ""], "o padrão aparece vazio");
    // 32 Debug, 32 Release, 64 Debug, e o último fica no padrão
    draft.folders[0] = "teste32".into();
    draft.folders[1] = "entrega\\x86".into();
    draft.folders[2] = ".".into();
    window.settle();
    let save = window.find_text("Salvar opções").unwrap();
    window.click(save);
    assert_eq!(window.view.workspace.status, "Opções do projeto salvas.");

    let builds = [
        (Platform::Win32, "Debug", "teste32\\demo.exe"),
        (Platform::Win64, "Release", "win64\\Release\\demo.exe"),
        (Platform::Win64, "Debug", "demo.exe"),
        (Platform::Win32, "Release", "entrega\\x86\\demo.exe"),
    ];
    for (platform, mode, exe) in builds {
        window.run(Command::SetPlatform(platform));
        window.run(Command::SetMode(mode.into()));
        assert!(!dir.join(exe).exists(), "{exe}");
        compile(&mut window);
        assert_eq!(is_32(&dir.join(exe)), platform == Platform::Win32);
    }
    window.view.project_options.open(&window.ctx.clone(), &window.view.workspace);
    let draft = window.view.project_options.draft.as_ref().unwrap();
    assert_eq!(draft.folders, ["teste32", "entrega\\x86", ".", ""]);
    if let Some(copy) = std::env::var_os("PASCRAFT_COPIA") {
        fs::copy(dir.join("demo.lpi"), copy).unwrap();
    }
    drop(window);
    fs::remove_dir_all(dir).unwrap();
}
