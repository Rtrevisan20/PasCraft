//! As opções mudam a janela na hora e continuam valendo depois de fechar.

mod common;

use std::path::Path;

use common::{Window, temp_dir};
use eframe::egui::{Event, Id, Key, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, vec2};
use pascraft::controller::pascraft_options_manager::{export_theme, import_theme};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_options::{Options, Palette, Rgb, Theme};
use pascraft::model::pascraft_shortcuts::{Shortcut, Shortcuts, Style};
use pascraft::model::pascraft_text::Pos;
use pascraft::view::pascraft_options_view::Page;
use pascraft::view::pascraft_theme as theme;

fn options(window: &mut Window) -> &mut Options {
    &mut window.view.workspace.options.options
}

fn open(dir: &Path) -> Window {
    let file = dir.join("teste.pas");
    if !file.exists() {
        std::fs::write(&file, "program teste;\nbegin\n  WriteLn(1);\nend.\n").unwrap();
    }
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::Open(file));
    window.settle();
    window
}

fn row(window: &Window) -> f32 {
    window.view.editor.origin.unwrap().1.y
}

#[test]
fn remembers_the_choices() {
    let dir = temp_dir("opções");
    let mut window = open(&dir);
    assert!(!dir.join("config/options.json").exists(), "nada mudou, nada a gravar");
    assert!(theme::is_dark());
    window.view.options.open = true;
    options(&mut window).theme = "Claro".into();
    options(&mut window).editor.show_margin = true;
    window.frame(vec![]);
    window.frame(vec![]);
    assert!(!theme::is_dark());
    assert!(!window.ctx.global_style().visuals.dark_mode);

    let mut colors = Palette::CLASSIC;
    colors.panel = Rgb(0x123456);
    options(&mut window).add_theme(Theme { name: "Meu".into(), colors });
    window.frame(vec![]);
    assert_eq!(theme::panel(), eframe::egui::Color32::from_rgb(0x12, 0x34, 0x56));
    drop(window);

    let mut window = open(&dir);
    let read = options(&mut window);
    assert_eq!((read.theme.as_str(), read.editor.show_margin), ("Meu", true));
    assert_eq!(read.palette(), colors);

    // Levar um tema para outro computador
    let file = dir.join("tema.json");
    export_theme(&file, &read.themes[0]).unwrap();
    assert_eq!(import_theme(&file).unwrap(), read.themes[0]);
    assert!(import_theme(&dir.join("teste.pas")).is_err());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn changes_the_letter_size() {
    let dir = temp_dir("letra");
    let mut window = open(&dir);
    let start = window.code_at(1, 0);
    window.click(start);
    let normal = row(&window);
    window.key_with(Key::Plus, Modifiers::COMMAND);
    window.key_with(Key::Equals, Modifiers::COMMAND);
    window.frame(vec![]);
    assert_eq!(options(&mut window).editor.font_size, 16.0);
    assert!(row(&window) > normal);
    assert_eq!(window.ctx.zoom_factor(), 1.0, "só a letra do editor");
    window.key_with(Key::Num0, Modifiers::COMMAND);
    window.frame(vec![]);
    assert_eq!(row(&window), normal);

    let turn = |y: f32| Event::MouseWheel {
        source: MouseWheelSource::Wheel,
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, y),
        phase: TouchPhase::Move,
        modifiers: Modifiers::COMMAND,
    };
    let at = window.code_at(1, 2);
    window.wheel(at, turn(3.0));
    assert!(options(&mut window).editor.font_size > 14.0);
    assert!(window.code().starts_with("program teste;\nbegin\n"), "os atalhos não digitam");
    for _ in 0..60 {
        window.key_with(Key::Minus, Modifiers::COMMAND);
    }
    assert_eq!(options(&mut window).editor.font_size, 8.0);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn adjusts_the_editor() {
    let dir = temp_dir("ajustes");
    let mut window = open(&dir);
    let with_numbers = window.code_at(1, 0).x;
    options(&mut window).editor.line_numbers = false;
    options(&mut window).editor.indent = 4;
    window.frame(vec![]);
    window.frame(vec![]);
    assert!(window.code_at(1, 0).x < with_numbers);
    let start = window.code_at(1, 0);
    window.click(start);
    assert_eq!(window.document().buffer.cursor(), Pos::new(1, 0));
    window.key(Key::Tab);
    assert!(window.code().contains("\n    begin\n"));
    window.key_with(Key::Tab, Modifiers::SHIFT);
    assert!(window.code().contains("\nbegin\n"));
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Só quem muda o tamanho das opções é a pessoa, pela borda.
#[test]
fn the_window_keeps_its_size() {
    let dir = temp_dir("tamanho");
    let mut window = open(&dir);
    window.view.options.open = true;
    let area = |w: &mut Window| {
        for _ in 0..8 {
            w.frame(vec![]);
        }
        w.ctx.memory(|m| m.area_rect(Id::unique("options"))).unwrap()
    };
    let first = area(&mut window);
    let pages = ["Editor", "Formatação", "Templates", "Atalhos", "Uses", "Library Path", "Conexões Linux", "Aparência"];
    for page in pages {
        let button = window.find_text(page).unwrap();
        window.click(button);
        assert_eq!(area(&mut window), first, "{page}");
    }
    assert!(!dir.join("config/options.json").exists(), "trocar de página não é mudar o tamanho");

    let corner = first.right_bottom() - vec2(1.0, 1.0);
    let drag = |w: &mut Window, by| {
        w.frame(vec![Event::PointerMoved(corner)]);
        w.button(corner, true);
        w.frame(vec![Event::PointerMoved(corner + by / 2.0)]);
        w.frame(vec![Event::PointerMoved(corner + by)]);
        w.button(corner + by, false);
    };
    drag(&mut window, vec2(-90.0, -60.0));
    let smaller = area(&mut window);
    assert!((first.size() - smaller.size() - vec2(90.0, 60.0)).length() < 3.0, "{first:?} {smaller:?}");
    for page in pages {
        let button = window.find_text(page).unwrap();
        window.click(button);
        assert_eq!(area(&mut window), smaller, "{page}");
    }
    drop(window);

    let mut window = open(&dir);
    window.view.options.open = true;
    assert!((area(&mut window).size() - smaller.size()).length() < 2.0, "vale também depois de reabrir a IDE");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn survives_bad_files() {
    let dir = temp_dir("defeito");
    let config = dir.join("config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("options.json"), "{ quebrado").unwrap();
    let mut window = open(&dir);
    let warned = |w: &Window, text: &str| {
        w.view.workspace.messages.iter().any(|m| m.text.contains(text))
    };
    assert!(warned(&window, "As opções não puderam ser lidas"));
    let kept = std::fs::read_to_string(config.join("options.json.invalido")).unwrap();
    assert_eq!(kept, "{ quebrado");

    // Uma fonte que não é fonte: avisa e segue com a que já vem na IDE
    options(&mut window).editor.font = Some(dir.join("teste.pas"));
    window.frame(vec![]);
    window.frame(vec![]);
    assert!(warned(&window, "não pôde ser usada"));
    let width = window.view.editor.origin.unwrap().1.x;
    let font = Path::new(r"C:\Windows\Fonts\consola.ttf");
    if font.exists() {
        options(&mut window).editor.font = Some(font.into());
        window.frame(vec![]);
        window.frame(vec![]);
        assert_ne!(window.view.editor.origin.unwrap().1.x, width);
    }
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn changes_the_shortcuts() {
    let dir = temp_dir("atalhos");
    let mut window = open(&dir);
    let points = |w: &Window| w.view.workspace.breakpoints.len();
    let start = window.code_at(1, 0);
    window.click(start);
    window.key(Key::F5);
    assert_eq!(points(&window), 1);
    // Exato: Ctrl+F5 não é F5
    window.key_with(Key::F5, Modifiers::COMMAND);
    assert_eq!(points(&window), 1);

    window.view.options.open = true;
    window.view.options.page = Page::Shortcuts;
    window.view.options.shortcuts.wait_for(Shortcut::Breakpoint);
    window.frame(vec![]);
    // Uma letra sozinha é recusada, e não vai parar no código
    let code = window.code();
    window.type_text("k");
    window.key(Key::K);
    window.frame(vec![Event::Copy]);
    assert_eq!(options(&mut window).shortcuts, Shortcuts::default());
    window.key_with(Key::S, Modifiers::COMMAND);
    assert_eq!(window.code(), code);
    let changed = &options(&mut window).shortcuts;
    assert_eq!(changed.label(Shortcut::Breakpoint), "Ctrl+S");
    assert_eq!(changed.label(Shortcut::Save), "", "Salvar perdeu a tecla");
    window.key(Key::F5);
    assert_eq!(points(&window), 1, "a tecla antiga não vale mais");
    window.key_with(Key::S, Modifiers::COMMAND);
    assert_eq!(points(&window), 0);

    // Esc desiste
    window.view.options.shortcuts.wait_for(Shortcut::Find);
    window.key(Key::Escape);
    assert!(window.view.options.open, "só a espera acaba");
    window.key_with(Key::K, Modifiers::COMMAND);
    assert_eq!(options(&mut window).shortcuts.label(Shortcut::Find), "Ctrl+F");
    drop(window);

    let mut window = open(&dir);
    assert_eq!(options(&mut window).shortcuts.label(Shortcut::Breakpoint), "Ctrl+S");
    options(&mut window).shortcuts = Shortcuts::styled(Style::VsCode);
    window.key(Key::F9);
    assert_eq!(points(&window), 1);
    window.key_with(Key::Comma, Modifiers::COMMAND);
    assert!(window.view.options.open);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Um símbolo que a fonte não tem aparece como um quadrado.
#[test]
fn fonts_have_every_symbol() {
    let dir = temp_dir("símbolos");
    let window = open(&dir);
    let sizes = [eframe::egui::FontId::proportional(13.0), eframe::egui::FontId::monospace(13.0)];
    for font in sizes {
        for symbol in "▼×↑↓←→ção".chars() {
            assert!(window.ctx.fonts_mut(|f| f.has_glyph(&font, symbol)), "{symbol} {font:?}");
        }
    }
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Esc fecha as janelas de configuração, uma por vez, mesmo com o cursor em um campo.
#[test]
fn escape_closes_the_windows() {
    use pascraft::model::pascraft_project::ProjectKind;
    use pascraft::view::pascraft_new_unit_view::Kind;
    let dir = temp_dir("esc");
    let mut window = open(&dir);
    window.run(Command::NewProject(dir.join("app").join("demo.lpi"), ProjectKind::Window));
    window.settle();

    window.view.options.open = true;
    window.settle();
    window.key_with(Key::F11, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(window.view.project_options.draft.is_some());
    window.settle();
    let title = window.find_text("Título").unwrap();
    window.click(title + eframe::egui::vec2(200.0, 0.0));
    window.key(Key::Escape);
    assert!(window.view.project_options.draft.is_none());
    assert!(window.view.options.open, "uma por vez");
    // A lista aberta fecha antes da janela
    window.settle();
    let theme = window.find_text("Tema").unwrap();
    window.click(theme + eframe::egui::vec2(200.0, 0.0));
    window.settle();
    window.key(Key::Escape);
    assert!(window.view.options.open);
    window.settle();
    window.key(Key::Escape);
    assert!(!window.view.options.open);

    window.view.packages.open = true;
    window.settle();
    window.key(Key::Escape);
    assert!(!window.view.packages.open);
    window.view.new_project.open(&window.view.workspace);
    window.settle();
    window.key(Key::Escape);
    assert!(window.view.new_project.draft.is_none());
    window.view.new_unit.open(Kind::Unit, &window.view.workspace);
    window.settle();
    window.key(Key::Escape);
    assert!(window.view.new_unit.draft.is_none());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
