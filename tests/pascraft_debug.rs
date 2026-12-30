//! Depura programas de verdade, com o FpDebug.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::{Key, Modifiers};
use pascraft::controller::pascraft_debugger::{DebugStatus, PasCraftDebugger, Step};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_text::Pos;

const PROGRAM: &str = "program teste;
{$mode objfpc}{$H+}
uses SysUtils;
type
  TPessoa = class
    Nome: String;
    Idade: Integer;
  end;

function Soma(A, B: Integer): Integer;
var
  Total: Integer;
begin
  Total := A + B;
  Result := Total;
end;

procedure Cria;
var
  P: TPessoa;
begin
  P := TPessoa.Create;
  P.Nome := 'João';
  P.Idade := Soma(30, 12);
  WriteLn(P.Nome);
  try
    raise Exception.Create('não deu');
  except
  end;
  P.Free;
end;

begin
  Cria;
  Halt(5);
end.
";

fn debugger(window: &Window) -> &PasCraftDebugger {
    let messages = &window.view.workspace.messages;
    window.view.workspace.debugger.as_ref().unwrap_or_else(|| panic!("sem depurador: {messages:?}"))
}

fn wait(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let start = Instant::now();
    window.frame(vec![]);
    while !done(window) {
        if start.elapsed() > Duration::from_secs(20) {
            let messages = &window.view.workspace.messages;
            let values = window.view.workspace.debugger.as_ref().map(|d| &d.values);
            panic!("{what}: não aconteceu {messages:?} {values:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
        window.frame(vec![]);
    }
}

/// Espera parar e devolve a linha, a partir de 1.
fn paused(window: &mut Window) -> usize {
    wait(window, "parar", |w| {
        w.view.workspace.debugger.as_ref().is_some_and(PasCraftDebugger::is_paused)
    });
    window.view.workspace.execution.as_ref().map_or(0, |(_, line)| line + 1)
}

fn line_of(window: &Window, text: &str) -> usize {
    window.code().split('\n').position(|l| l.contains(text)).expect(text)
}

fn value(window: &Window, name: &str) -> String {
    let locals = &debugger(window).locals;
    locals.iter().find(|v| v.name == name).unwrap_or_else(|| panic!("{name}: {locals:?}")).value.clone()
}

fn step(window: &mut Window, step: Step) -> usize {
    window.run(Command::Step(step));
    paused(window)
}

fn open(name: &str, code: &str) -> (PathBuf, Window) {
    let dir = temp_dir(name);
    let file = dir.join("teste.pas");
    std::fs::write(&file, code).unwrap();
    let mut window = Window::open(file);
    window.settle();
    (dir, window)
}

#[test]
fn follows_a_program() {
    let (dir, mut window) = open("depurar", PROGRAM);
    let line = line_of(&window, "P.Idade := Soma");
    window.run(Command::ToggleBreakpoint(Some(line)));
    window.run(Command::AddWatch("P.Nome".into()));
    window.run(Command::Debug);
    window.settle();
    assert_eq!(paused(&mut window), line + 1);
    assert_eq!(value(&window, "P"), "TPessoa (Nome = 'João'; Idade = 0)");
    let known = |w: &Window, name: &str| debugger(w).values.get(name).cloned().flatten();
    wait(&mut window, "avaliar", |w| known(w, "P.Nome") == Some(Ok("'João'".into())));
    window.run(Command::Evaluate("P.Idade + 1".into()));
    wait(&mut window, "avaliar", |w| known(w, "P.Idade + 1") == Some(Ok("1".into())));

    let inside = step(&mut window, Step::Into);
    let names: Vec<_> = debugger(&window).stack.iter().take(2).map(|f| f.name.clone()).collect();
    assert_eq!(names, ["Soma", "Cria"], "linha {inside}");
    step(&mut window, Step::Over);
    assert_eq!((value(&window, "A"), value(&window, "B")), ("30".into(), "12".into()));
    // As variáveis de quem chamou
    window.run(Command::SelectFrame(1));
    wait(&mut window, "trocar de rotina", |w| debugger(w).locals.iter().any(|v| v.name == "P"));
    assert_eq!(window.view.workspace.execution.as_ref().unwrap().1, line);
    let back = step(&mut window, Step::Out);
    assert!(back == line + 1 || back == line + 2, "volta para quem chamou: {back}");
    assert_eq!(step(&mut window, Step::Over), back + 1);

    window.key(Key::F9);
    assert_eq!(paused(&mut window), line_of(&window, "raise") + 1);
    assert_eq!(debugger(&window).text, "Exception: não deu");

    // Correr até o cursor
    let target = line_of(&window, "P.Free");
    window.view.workspace.documents[0].buffer.move_to(Pos::new(target, 0), false);
    window.key(Key::F4);
    assert_eq!(paused(&mut window), target + 1);

    window.key(Key::F9);
    wait(&mut window, "terminar", |w| debugger(w).status == DebugStatus::Finished);
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().any(|m| m.text.contains("código 5")), "{messages:?}");
    window.run(Command::Stop);
    assert!(!window.view.workspace.is_running());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn breakpoints_follow_the_code() {
    let (dir, mut window) = open("pontos", PROGRAM);
    let lines = |w: &Window| w.view.workspace.breakpoints.iter().map(|b| b.line).collect::<Vec<_>>();
    // Um clique na margem liga e não move o cursor
    let margin = window.code_at(9, 0) - eframe::egui::vec2(40.0, 0.0);
    window.click(margin);
    assert_eq!(lines(&window), [10]);
    assert_eq!(window.document().buffer.cursor(), Pos::default());
    let start = window.code_at(2, 0);
    window.click(start);
    window.key(Key::Enter);
    window.key(Key::Enter);
    assert_eq!(lines(&window), [12]);
    window.key_with(Key::Z, Modifiers::COMMAND);
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_eq!(lines(&window), [10]);
    // Enter no começo da própria linha leva o ponto junto, e apagar a linha tira ele
    window.click(window.code_at(9, 0));
    window.key(Key::Enter);
    assert_eq!(lines(&window), [11]);
    window.key(Key::Backspace);
    assert_eq!(lines(&window), [10]);
    window.key_with(Key::ArrowDown, Modifiers::SHIFT);
    window.key(Key::Delete);
    assert!(lines(&window).is_empty());
    window.key_with(Key::Z, Modifiers::COMMAND);
    window.run(Command::ToggleBreakpoint(Some(9)));
    let margin = window.code_at(9, 0) - eframe::egui::vec2(40.0, 0.0);
    std::thread::sleep(Duration::from_millis(10));
    window.click(margin);
    assert!(lines(&window).is_empty());
    window.key(Key::F5);
    assert_eq!(lines(&window).len(), 1, "F5 usa a linha do cursor");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn debugs_a_form() {
    let dir = temp_dir("depurar form");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    window.run(Command::Design(pascraft::controller::pascraft_designer::Action::LinkEvent {
        name: String::new(),
        prop: "OnCreate".into(),
        method: String::new(),
    }));
    window.settle();
    window.type_text("Caption := 'Olá';");
    let line = line_of(&window, "Olá");
    window.run(Command::ToggleBreakpoint(Some(line)));
    window.run(Command::Debug);
    window.settle();
    assert_eq!(paused(&mut window), line + 1);
    assert!(value(&window, "Self").starts_with("TForm1 ("));
    window.run(Command::Evaluate("Self.Button1.Caption".into()));
    window.run(Command::Evaluate("Button1.FTop".into()));
    wait(&mut window, "avaliar", |w| debugger(w).values.values().all(Option::is_some));
    assert_eq!(debugger(&window).values["Self.Button1.Caption"], Some(Ok("'Button1'".into())));
    // Só o que foi pedido aqui: o mouse parado sobre o código também avalia a palavra embaixo dele
    let top = &debugger(&window).values["Button1.FTop"];
    assert!(matches!(top, Some(Ok(_))), "{top:?}");
    let start = Instant::now();
    step(&mut window, Step::Over);
    assert!(start.elapsed() < Duration::from_secs(3), "{:?}", start.elapsed());

    // Solto, pausado e solto de novo; um ponto novo entra com o programa rodando
    window.run(Command::Step(Step::Continue));
    wait(&mut window, "rodar", |w| debugger(w).status == DebugStatus::Running);
    std::thread::sleep(Duration::from_millis(500));
    window.run(Command::Step(Step::Pause));
    paused(&mut window);
    assert_eq!(debugger(&window).text, "Pausado.");
    window.run(Command::Step(Step::Continue));
    wait(&mut window, "rodar", |w| debugger(w).status == DebugStatus::Running);
    window.run(Command::ToggleBreakpoint(Some(0)));
    wait(&mut window, "recusar a linha", |w| w.view.workspace.breakpoints.iter().any(|b| !b.valid));
    assert_eq!(debugger(&window).status, DebugStatus::Running);

    // Parar encerra o programa, e o executável fica livre para compilar de novo
    window.run(Command::Stop);
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().any(|m| m.text.starts_with("Compilado em")), "{messages:?}");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn stops_at_an_invalid_access() {
    let code = "program teste;\nuses SysUtils;\nvar\n  P: PInteger;\nbegin\n  P := nil;\n  P^ := 1;\nend.\n";
    let (dir, mut window) = open("acesso", code);
    window.run(Command::Debug);
    window.settle();
    assert_eq!(paused(&mut window), 7, "{:?}", debugger(&window).stack);
    let text = &debugger(&window).text;
    assert!(!text.is_empty());
    window.run(Command::Stop);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn warns_without_debug_info() {
    let dir = temp_dir("sem depurar");
    drop(Window::new_project(&dir));
    let file = dir.join("demo.lpi");
    let text = std::fs::read_to_string(&file).unwrap();
    let off = r#"<Linking><Debugging><GenerateDebugInfo Value="False"/></Debugging>"#;
    assert!(text.contains("<Linking>"), "{text}");
    std::fs::write(&file, text.replace("<Linking>", off)).unwrap();
    let mut window = Window::open(file);
    window.settle();
    window.run(Command::Debug);
    window.settle();
    wait(&mut window, "avisar", |w| {
        w.view.workspace.messages.iter().any(|m| m.text.contains("sem informação de depuração"))
    });
    wait(&mut window, "rodar", |w| debugger(w).status == DebugStatus::Running);
    window.run(Command::Stop);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O layout de depuração entra sozinho, guarda o que a pessoa mudou nele e sai no fim.
#[test]
fn the_debug_layout_follows_the_program() {
    use pascraft::model::pascraft_layout::{Desk, Panel};
    let (dir, mut window) = open("layout de depuracao", PROGRAM);
    let edit = window.view.workspace.options.options.layout.clone();
    let line = line_of(&window, "P.Idade := Soma");
    window.run(Command::ToggleBreakpoint(Some(line)));
    window.run(Command::Debug);
    paused(&mut window);
    assert_eq!(window.view.desk, Desk::Debug);
    let layout = window.view.workspace.options.options.debug_layout.clone().unwrap();
    assert!(layout.is_hidden(Panel::Inspector) && !layout.is_hidden(Panel::Variables));
    window.view.workspace.options.options.layout_of(Desk::Debug).hide(Panel::Inspector, false);
    window.run(Command::Stop);
    window.settle();
    assert_eq!(window.view.desk, Desk::Edit);
    assert_eq!(window.view.workspace.options.options.layout, edit);

    // Na segunda vez ele volta como ficou
    window.run(Command::Debug);
    paused(&mut window);
    assert_eq!(window.view.desk, Desk::Debug);
    assert!(!window.view.workspace.options.options.layout_of(Desk::Debug).is_hidden(Panel::Inspector));
    window.run(Command::Stop);
    window.settle();

    // E pode ser desligado
    window.view.workspace.options.options.follow_debugger = false;
    window.run(Command::Debug);
    paused(&mut window);
    assert_eq!(window.view.desk, Desk::Edit);
    window.run(Command::Stop);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

const TREE: &str = "program teste;
{$mode objfpc}{$H+}
uses Classes;
type
  IConta = interface ['{6B0E3C52-0D0C-4C0F-9B69-2B7E0A1D5C11}']
    procedure Soma(Valor: Integer);
  end;
  TPonto = record
    X, Y: Integer;
  end;
  TConta = class(TInterfacedObject, IConta)
  private
    FSaldo: Integer;
  public
    procedure Soma(Valor: Integer);
  end;
  TBase = class
    FCodigo: Integer;
  end;
  TDona = class(TBase)
  private
    FConta: IConta;
    FPonto: TPonto;
    FLista: array of Integer;
    FItens: TStringList;
  public
    procedure Roda;
  end;

procedure TConta.Soma(Valor: Integer);
begin
  Inc(FSaldo, Valor);
end;

procedure TDona.Roda;
begin
  FCodigo := 1;
  FPonto.X := 8;
  SetLength(FLista, 2);
  FConta := TConta.Create;
  FConta.Soma(5);
  FConta.Soma(6);
  FItens := TStringList.Create;
  FItens.Free;
end;

var
  Dona: TDona;
begin
  Dona := TDona.Create;
  Dona.Roda;
  Dona.Free;
end.
";

/// A árvore das variáveis, na tela: abre, continua aberta a cada passo e mostra a classe de verdade
/// de uma interface.
#[test]
fn opens_objects_in_the_variables() {
    let (dir, mut window) = open("arvore", TREE);
    let line = line_of(&window, "FConta := TConta.Create");
    window.run(Command::ToggleBreakpoint(Some(line)));
    window.run(Command::AddWatch("FConta".into()));
    window.run(Command::Debug);
    paused(&mut window);
    let known = |w: &Window, start: &str| {
        let value = debugger(w).values.get("FConta").cloned().flatten();
        value.is_some_and(|v| v.is_ok_and(|v| v.starts_with(start)))
    };
    wait(&mut window, "avaliar", |w| known(w, "nil"));
    let show = |window: &mut Window, text: &str| {
        let start = Instant::now();
        // Os valores chegam aos poucos e empurram as linhas: o clique espera elas pararem
        let mut still = (None, Instant::now());
        loop {
            window.frame(vec![]);
            let pos = window.find_text(text);
            if pos != still.0 {
                still = (pos, Instant::now());
            } else if let Some(pos) = pos.filter(|_| still.1.elapsed() > Duration::from_millis(150)) {
                return pos;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "{text} não apareceu");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let pos = show(&mut window, "Self");
    assert_eq!(window.find_text("FPonto"), None);
    window.double_click(pos);
    let pos = show(&mut window, "FPonto");
    window.double_click(pos);
    show(&mut window, "X");
    show(&mut window, "8");
    let pos = show(&mut window, "FLista");
    window.double_click(pos);
    show(&mut window, "[1]");
    // O que a classe de cima declara vem em uma linha só, fechada
    assert_eq!(window.find_text("FCodigo"), None);
    let pos = show(&mut window, "TBase");
    window.double_click(pos);
    show(&mut window, "FCodigo");

    step(&mut window, Step::Over);
    wait(&mut window, "avaliar", |w| known(w, "TConta($"));
    show(&mut window, "FCodigo");
    let pos = show(&mut window, "FConta");
    window.double_click(pos);
    show(&mut window, "FSaldo");
    step(&mut window, Step::Over);
    show(&mut window, "5");
    step(&mut window, Step::Over);
    show(&mut window, "11");
    window.run(Command::Stop);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
