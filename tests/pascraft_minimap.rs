//! A quebra visual das linhas e o minimapa.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::{Event, Key, Modifiers, Pos2, pos2, vec2};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_options::EditorOptions;
use pascraft::model::pascraft_text::Pos;

fn open(name: &str, code: &str, change: impl Fn(&mut EditorOptions)) -> (PathBuf, Window) {
    let dir = temp_dir(name);
    let file = dir.join("teste.pas");
    std::fs::write(&file, code).unwrap();
    let mut window = Window::with_config(&dir.join("config"));
    change(&mut window.view.workspace.options.options.editor);
    window.run(Command::Open(file));
    window.settle();
    (dir, window)
}

/// Um ponto pela linha da tela, e não pela do arquivo.
fn at(window: &Window, row: usize, column: usize) -> Pos2 {
    let (origin, size) = window.view.editor.origin.unwrap();
    origin + vec2((column as f32 + 0.1) * size.x, (row as f32 + 0.5) * size.y)
}

fn cursor(window: &Window) -> Pos {
    window.document().buffer.cursor()
}

fn wait_double_click() {
    std::thread::sleep(Duration::from_millis(5));
}

#[test]
fn wraps_only_on_screen() {
    let code = "begin\n  Primeiro(Segundo, Terceiro, Quarto);\nend.\n";
    let (dir, mut window) = open("quebra", code, |o| (o.wrap, o.margin) = (true, 20));
    // "  Primeiro(Segundo, " e, com recuo 4, "Terceiro, " e "Quarto);"
    assert_eq!(window.view.editor.rows.total(), 6);
    let second = at(&window, 2, 4);
    window.click(second);
    assert_eq!(cursor(&window), Pos::new(1, 20));
    window.key(Key::ArrowDown);
    assert_eq!(cursor(&window), Pos::new(1, 30));
    window.key(Key::ArrowDown);
    assert_eq!(cursor(&window).line, 2);
    window.key(Key::ArrowUp);
    window.key(Key::ArrowUp);
    assert_eq!(cursor(&window), Pos::new(1, 20), "volta pela mesma coluna");
    // Depois do fim de uma parte o cursor fica nela
    wait_double_click();
    let end = at(&window, 1, 40);
    window.click(end);
    assert_eq!(cursor(&window), Pos::new(1, 19));
    // Escrever refaz a conta, e a margem de cliques acompanha
    window.key(Key::Home);
    window.type_text("Chamada; ");
    window.frame(vec![]);
    assert!(window.view.editor.rows.total() > 6);
    let last = window.view.editor.rows.first(2);
    wait_double_click();
    let gutter = at(&window, last, 0) - vec2(40.0, 0.0);
    window.click(gutter);
    assert_eq!(window.view.workspace.breakpoints[0].line, 3);
    assert_eq!(window.code().lines().count(), 3, "o arquivo não ganhou linhas");

    // Desligar com o arquivo aberto
    window.view.workspace.options.options.editor.wrap = false;
    window.frame(vec![]);
    window.frame(vec![]);
    assert_eq!(window.view.editor.rows.total(), 4);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn minimap_scrolls_the_code() {
    let code = "  WriteLn('uma linha do programa'); // comentário\n".repeat(2000);
    let (dir, mut window) = open("minimapa", &code, |o| o.minimap = true);
    let start = at(&window, 0, 0);
    window.click(start);
    let top = |w: &Window| w.view.editor.origin.unwrap().0.y;
    let first = top(&window);
    // No minimapa, 3 pontos por linha: a linha 150
    let target = pos2(1130.0, first + 150.5 * 3.0);
    window.click(target);
    window.frame(vec![]);
    let row = window.view.editor.origin.unwrap().1.y;
    let middle = first + 150.0 * row + top(&window) - first;
    assert!((250.0..550.0).contains(&middle), "a linha 150 ficou em {middle}");
    assert_eq!(cursor(&window), Pos::default(), "só rola");

    // Arrastar desce, e não passa do fim
    let before = top(&window);
    window.frame(vec![Event::PointerMoved(target)]);
    window.button(target, true);
    let down = target + vec2(0.0, 30.0);
    window.frame(vec![Event::PointerMoved(down)]);
    window.frame(vec![]);
    let dragged = top(&window);
    assert!(dragged < before, "{dragged} {before}");
    window.frame(vec![Event::PointerMoved(target + vec2(0.0, 5000.0))]);
    window.frame(vec![]);
    window.button(target, false);
    window.frame(vec![]);
    let end = -(2001.0 * row);
    assert!(top(&window) > end && top(&window) < end / 2.0, "{}", top(&window));
    // O teclado continua no editor
    window.key(Key::ArrowDown);
    assert_eq!(cursor(&window).line, 1);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn stays_fast_with_everything_on() {
    let line = "  if (Primeiro and Segundo) or not Terceiro then WriteLn('texto', Quarto, Quinto);\n";
    let code = line.repeat(50_000);
    let (dir, mut window) = open("rápido", &code, |o| {
        (o.wrap, o.margin, o.minimap) = (true, 40, true);
    });
    let start = at(&window, 0, 0);
    window.click(start);
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        window.type_text("a");
        best = best.min(start.elapsed());
    }
    window.key_with(Key::End, Modifiers::COMMAND);
    assert_eq!(cursor(&window).line, 50_000);
    assert!(best < Duration::from_millis(300), "{best:?}");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
