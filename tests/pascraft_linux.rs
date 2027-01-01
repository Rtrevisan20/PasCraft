//! Executa e depura programas no Linux: no WSL, e por SSH quando há um para o teste.
//!
//! O do SSH vem de `PASCRAFT_SSH`, como `usuario@endereco:porta|chave`.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::time::{Duration, Instant};

use common::{Window, remove_dir, temp_dir};
use pascraft::controller::pascraft_debugger::{PasCraftDebugger, Step};
use pascraft::controller::pascraft_lazarus::{can_build, lazarus_dir};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_build_modes::Platform;
use pascraft::model::pascraft_linux_targets::{LinuxOptions, LinuxTarget};
use pascraft::view::pascraft_options_view::Page;

/// Sem console, para o teste não abrir janelas nem esperar uma tecla.
const PROGRAM: &str = "program demo;
{$mode objfpc}{$H+}
uses SysUtils;
function Soma(A, B: Integer): Integer;
var
  Total: Integer;
begin
  Total := A + B;
  Result := Total;
end;
{$asmmode intel}
var
  Nome: String;
begin
  Nome := 'João';
  asm {$ifdef cpu64} lea rax, [rbp-$34]; {$else} lea eax, [ebp-$34]; {$endif} nop; nop end ['eax'];
  if Soma(30, 12) <> 42 then
    Nome := '';
  while FileExists('fique-aberto') do
    Sleep(20);
  raise Exception.Create('não deu');
end.
";

const PROJECT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<CONFIG><ProjectOptions><Version Value="12"/>
<Units><Unit><Filename Value="demo.lpr"/><IsPartOfProject Value="True"/></Unit></Units></ProjectOptions>
<CompilerOptions><Version Value="11"/><Target><Filename Value="demo"/></Target>
<CodeGeneration><Optimizations><OptimizationLevel Value="0"/></Optimizations></CodeGeneration>
<Linking><Options><Win32><GraphicApplication Value="True"/></Win32></Options></Linking>
</CompilerOptions></CONFIG>"#;

fn wsl(script: &str) -> Option<String> {
    let out = Process::new("wsl.exe").args(["--exec", "sh", "-c", script]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn ready() -> bool {
    let ready = can_build(&lazarus_dir(), Platform::Linux64).is_ok() && wsl("echo ok").is_some();
    if !ready {
        assert!(std::env::var_os("PASCRAFT_EXIGE_LINUX").is_none(), "falta o WSL ou o compilador para Linux");
        eprintln!("sem o WSL ou o compilador para Linux, o teste não roda");
    }
    ready
}

/// Um nome de pasta com espaço, acento e apóstrofo: nada pode se perder no caminho.
fn open(name: &str, platform: Platform) -> (PathBuf, Window) {
    let dir = temp_dir(name);
    std::fs::write(dir.join("demo.lpr"), PROGRAM).unwrap();
    std::fs::write(dir.join("demo.lpi"), PROJECT).unwrap();
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::Open(dir.join("demo.lpi")));
    window.run(Command::Open(dir.join("demo.lpr")));
    window.run(Command::SetPlatform(platform));
    window.settle();
    (dir, window)
}

fn wait(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let start = Instant::now();
    window.frame(vec![]);
    while !done(window) {
        let workspace = &window.view.workspace;
        assert!(start.elapsed() < Duration::from_secs(30), "{what}: {:?} {}", workspace.messages, workspace.status);
        std::thread::sleep(Duration::from_millis(10));
        window.frame(vec![]);
    }
}

fn says(window: &Window, text: &str) -> bool {
    window.view.workspace.messages.iter().any(|m| m.text.contains(text))
}

fn paused(window: &mut Window) -> usize {
    wait(window, "parar", |w| w.view.workspace.debugger.as_ref().is_some_and(PasCraftDebugger::is_paused));
    window.view.workspace.execution.as_ref().map_or(0, |(_, line)| line + 1)
}

fn debug(window: &mut Window) {
    let line = PROGRAM.lines().position(|l| l.contains("Total := A + B")).unwrap();
    window.run(Command::ToggleBreakpoint(Some(line)));
    window.run(Command::AddWatch("Nome".into()));
    // O lea acaba no mesmo byte de um ponto de parada, e o passo não pode se perder nele
    let tricky = PROGRAM.lines().position(|l| l.contains("asm {$ifdef")).unwrap();
    window.run(Command::ToggleBreakpoint(Some(tricky)));
    window.run(Command::Debug);
    assert_eq!(paused(window), tricky + 1);
    window.run(Command::Step(Step::Over));
    assert_eq!(paused(window), tricky + 2);
    window.run(Command::Step(Step::Continue));
    assert_eq!(paused(window), line + 1);
    wait(window, "o valor", |w| {
        w.view.workspace.debugger.as_ref().is_some_and(|d| d.values.iter().any(|v| format!("{v:?}").contains("João")))
    });
    window.run(Command::Step(Step::Over));
    assert_eq!(paused(window), line + 2);
    window.run(Command::ToggleBreakpoint(Some(line)));
    window.run(Command::ToggleBreakpoint(Some(tricky)));
    window.run(Command::Step(Step::Continue));
    wait(window, "a exceção", |w| w.view.workspace.status.contains("não deu"));
    window.run(Command::Step(Step::Continue));
    wait(window, "acabar", |w| w.view.workspace.debugger.is_none());
}

/// Parar na IDE tem de encerrar também o programa de lá.
fn run_and_stop(window: &mut Window, folder: &str) {
    window.run(Command::Run);
    wait(window, "abrir", |_| running(folder));
    window.run(Command::Stop);
    let start = Instant::now();
    while running(folder) {
        assert!(start.elapsed() < Duration::from_secs(10), "o programa continuou aberto no Linux");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Algum programa aberto nesta pasta do Linux.
fn running(folder: &str) -> bool {
    let script = format!("for p in /proc/[0-9]*/exe; do readlink $p; done 2>/dev/null | grep -F '{folder}/demo'; true");
    wsl(&script).is_some_and(|text| !text.trim().is_empty())
}

fn linux_path(dir: &Path) -> String {
    let text = dir.to_string_lossy().replace('\\', "/");
    format!("/mnt/{}{}", text[..1].to_lowercase(), &text[2..])
}

#[test]
fn debugs_in_wsl() {
    if !ready() {
        return;
    }
    let (dir, mut window) = open("depura no linux", Platform::Linux64);
    debug(&mut window);
    drop(window);
    remove_dir(&dir);
}

/// Com o console à parte, parar fecha a janela dele e o programa.
#[test]
fn stops_a_console_program_in_wsl() {
    if !ready() {
        return;
    }
    let (dir, mut window) = open("console no linux", Platform::Linux64);
    // Muda só isto: a plataforma escolhida também fica no .lpi
    let project = std::fs::read_to_string(dir.join("demo.lpi")).unwrap();
    let console = project.replace("GraphicApplication Value=\"True\"", "GraphicApplication Value=\"False\"");
    assert_ne!(console, project);
    std::fs::write(dir.join("demo.lpi"), console).unwrap();
    std::fs::write(dir.join("fique-aberto"), "").unwrap();
    let line = PROGRAM.lines().position(|l| l.contains("Sleep(20)")).unwrap();
    window.run(Command::ToggleBreakpoint(Some(line)));
    window.run(Command::Debug);
    assert_eq!(paused(&mut window), line + 1);
    let folder = linux_path(&dir);
    assert!(running(&folder));
    window.run(Command::Stop);
    let start = Instant::now();
    while running(&folder) {
        assert!(start.elapsed() < Duration::from_secs(10), "o programa continuou aberto no Linux");
        std::thread::sleep(Duration::from_millis(100));
    }
    let id = std::process::id();
    let left = wsl(&format!("sleep 0.5; ls -a ~ | grep -F .pascraft-terminal-{id}-; true")).unwrap();
    assert_eq!(left, "");
    drop(window);
    remove_dir(&dir);
}

#[test]
fn debugs_32_bits_in_wsl() {
    if !ready() {
        return;
    }
    let (dir, mut window) = open("depura no linux 32", Platform::Linux32);
    debug(&mut window);
    drop(window);
    remove_dir(&dir);
}

#[test]
fn runs_and_stops_in_wsl() {
    if !ready() {
        return;
    }
    let (dir, mut window) = open("executa no linux", Platform::Linux64);
    window.run(Command::Run);
    wait(&mut window, "o erro", |w| says(w, "não deu"));
    std::fs::write(dir.join("fique-aberto"), "").unwrap();
    run_and_stop(&mut window, &linux_path(&dir));
    drop(window);
    remove_dir(&dir);
}

fn ssh_target(folder: &str) -> Option<LinuxTarget> {
    let text = std::env::var("PASCRAFT_SSH").ok()?;
    let (address, key) = text.split_once('|')?;
    let (user, host) = address.split_once('@')?;
    let (host, port) = host.split_once(':')?;
    Some(LinuxTarget {
        name: "teste".into(),
        host: host.into(),
        port: port.parse().ok()?,
        user: user.into(),
        key: key.into(),
        folder: folder.into(),
    })
}

/// O servidor do teste é o do próprio WSL, e por isso dá para conferir pelos dois lados.
#[test]
fn runs_and_debugs_by_ssh() {
    let folder = format!("pascraft teste d'água {}", std::process::id());
    let Some(target) = ssh_target(&folder).filter(|_| ready()) else {
        eprintln!("sem PASCRAFT_SSH, o teste não roda");
        return;
    };
    let (dir, mut window) = open("por ssh", Platform::Linux64);
    window.view.workspace.options.options.linux = LinuxOptions { targets: vec![target], current: Some(0) };

    window.view.options.open = true;
    window.view.options.page = Page::Linux;
    window.frame(vec![]);
    let button = window.find_text("Testar a conexão").unwrap();
    window.click(button);
    wait(&mut window, "o teste", |w| w.view.options.linux.answer.is_some());
    let answer = window.view.options.linux.answer.clone().unwrap().1;
    assert!(answer.as_ref().is_ok_and(|t| t.contains("64 bits")), "{answer:?}");
    window.view.options.open = false;

    window.run(Command::Run);
    wait(&mut window, "o erro", |w| says(w, "não deu"));
    debug(&mut window);

    let id = std::process::id();
    let home = wsl(&format!("cd ~/'pascraft teste d'*' {id}' && pwd && touch demo/fique-aberto")).unwrap();
    let home = home.trim().to_owned();
    assert!(home.contains("água"), "{home}");
    run_and_stop(&mut window, &format!("{}/demo", home.replace('\'', "'\\''")));

    // Um endereço sem servidor explica o que houve
    window.view.workspace.options.options.linux.targets[0].port = 2;
    window.run(Command::Run);
    wait(&mut window, "a falha", |w| says(w, "Não foi possível entrar em teste"));
    drop(window);
    wsl(&format!("rm -rf ~/'pascraft teste d'*' {id}'")).unwrap();
    remove_dir(&dir);
}
