//! Os painéis em volta do editor: arrastar, juntar em abas, fechar, reabrir e guardar.

mod common;

use common::{Window, temp_dir};
use eframe::egui::{Pos2, pos2};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_layout::{Panel, Place, Region};
use pascraft::model::pascraft_messages::{Message, Severity};
use pascraft::model::pascraft_project::ProjectKind;

fn place(window: &mut Window, panel: Panel) -> Option<Place> {
    window.frame(vec![]);
    let layout = &window.view.workspace.options.options.layout;
    let group = layout.groups.iter().position(|g| g.panels.contains(&panel)).unwrap();
    let arranged = &window.view.dock.arranged;
    arranged.groups.iter().find(|(g, _)| *g == group).map(|(_, place)| *place)
}

fn region(window: &Window, panel: Panel) -> Region {
    let layout = &window.view.workspace.options.options.layout;
    layout.groups.iter().find(|g| g.panels.contains(&panel)).unwrap().region
}

fn drag(window: &mut Window, from: Pos2, to: Pos2) {
    use eframe::egui::Event;
    window.frame(vec![Event::PointerMoved(from)]);
    window.button(from, true);
    for step in 1..=5 {
        window.frame(vec![Event::PointerMoved(from + (to - from) * (step as f32 / 5.0))]);
    }
    window.button(to, false);
    window.frame(vec![]);
}

fn title(place: Place) -> Pos2 {
    pos2(place.left + 30.0, place.top + 21.0)
}

fn close(window: &mut Window, place: Place) {
    window.click(pos2(place.right - 20.0, place.top + 21.0));
}

fn menu(window: &mut Window, items: &[&str]) {
    for item in items {
        let at = window.find_text(item).unwrap_or_else(|| panic!("sem {item}"));
        window.click(at);
    }
}

#[test]
fn panels_move_close_and_come_back() {
    let folder = temp_dir("paineis");
    let config = folder.join("config");
    let mut window = Window::with_config(&config);
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    window.view.workspace.messages.push(Message::new(Severity::Hint, "uma mensagem"));

    // A janela começa como sempre foi
    let project = place(&mut window, Panel::Project).unwrap();
    let palette = place(&mut window, Panel::Palette).unwrap();
    assert_eq!((project.left, project.right), (0.0, 300.0));
    assert_eq!((palette.left, palette.right), (980.0, 1180.0));
    let messages = place(&mut window, Panel::Messages).unwrap();
    assert_eq!((messages.left, messages.right), (300.0, 980.0));

    // Sobre o Inspetor vira aba, e a direita deixa de ocupar lugar
    let inspector = place(&mut window, Panel::Inspector).unwrap();
    let middle = pos2(150.0, (inspector.top + inspector.bottom) / 2.0);
    drag(&mut window, title(palette), middle);
    assert_eq!(place(&mut window, Panel::Palette), Some(inspector));
    assert_eq!(window.view.dock.arranged.center.right, 1180.0);
    assert!(window.find_text("Procurar").is_some(), "o que foi solto fica na frente");
    menu(&mut window, &["Inspetor"]);
    assert!(window.find_text("Propriedades").is_some(), "a aba troca com um clique");

    // Escape desiste no meio do arraste
    let before = window.view.workspace.options.options.layout.clone();
    window.button(title(messages), true);
    window.frame(vec![eframe::egui::Event::PointerMoved(pos2(1170.0, 300.0))]);
    window.frame(vec![eframe::egui::Event::PointerMoved(pos2(1172.0, 300.0))]);
    assert_eq!(window.view.dock.dragging, Some(Panel::Messages));
    window.key(eframe::egui::Key::Escape);
    window.button(pos2(1172.0, 300.0), false);
    assert_eq!(window.view.workspace.options.options.layout, before);

    // Mensagens para a borda direita, e a divisão muda o tamanho
    drag(&mut window, title(messages), pos2(1172.0, 300.0));
    assert_eq!(region(&window, Panel::Messages), Region::Right);
    let left = place(&mut window, Panel::Messages).unwrap().left;
    drag(&mut window, pos2(left, 300.0), pos2(left - 100.0, 300.0));
    let messages = place(&mut window, Panel::Messages).unwrap();
    assert!((messages.left - (left - 100.0)).abs() < 1.0, "{left} {messages:?}");

    // Fechar e reabrir no mesmo lugar
    close(&mut window, messages);
    assert_eq!(place(&mut window, Panel::Messages), None);
    menu(&mut window, &["Exibir", "Painéis", "Mensagens"]);
    assert_eq!(place(&mut window, Panel::Messages), Some(messages));
    window.key(eframe::egui::Key::Escape);
    close(&mut window, messages);
    window.view.workspace.messages.push(Message::new(Severity::Error, "um erro"));
    assert_eq!(place(&mut window, Panel::Messages), Some(messages), "um erro reabre o painel");

    // Outra janela, com a mesma configuração, abre igual
    window.frame(vec![]);
    let saved = window.view.workspace.options.options.layout.clone();
    let mut other = Window::with_config(&config);
    other.frame(vec![]);
    assert_eq!(other.view.workspace.options.options.layout, saved);

    menu(&mut window, &["Exibir", "Restaurar layout padrão"]);
    assert_eq!(place(&mut window, Panel::Palette), Some(palette));
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn closing_the_results_ends_the_search() {
    let folder = temp_dir("paineis busca");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Console));
    window.settle();
    for _ in 0..2 {
        let query = pascraft::model::pascraft_search::Query { text: "begin".into(), ..Default::default() };
        window.run(Command::SearchProject(query));
        window.view.workspace.options.options.layout.open(Panel::Search);
        window.settle();
        let results = place(&mut window, Panel::Search).expect("os resultados na tela");
        close(&mut window, results);
        assert_eq!(place(&mut window, Panel::Search), None);
        assert!(window.view.workspace.search.results.is_none());
    }
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

fn pin(window: &mut Window, place: Place) {
    window.click(pos2(place.right - 42.0, place.top + 21.0));
}

#[test]
fn hidden_panels_open_over_the_editor() {
    let folder = temp_dir("paineis ocultos");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.settle();

    // O alfinete deixa só a aba na borda
    let palette = place(&mut window, Panel::Palette).unwrap();
    pin(&mut window, palette);
    assert_eq!(place(&mut window, Panel::Palette), None);
    let center = window.view.dock.arranged.center;
    assert!(center.right > 1140.0, "{center:?}");
    let edge = window.view.dock.arranged.strips[0].1;
    let tab = pos2((edge.left + edge.right) / 2.0, edge.top + 40.0);

    // Um clique abre por cima, sem mexer no editor, e outro na aba esconde
    window.click(tab);
    assert_eq!(window.view.dock.over, Some(Panel::Palette));
    assert!(window.find_text("Procurar").is_some());
    assert_eq!(window.view.dock.arranged.center, center);
    window.click(tab);
    assert_eq!(window.view.dock.over, None);
    window.click(tab);

    // Escolher um componente não esconde; o clique no formulário esconde e já o coloca
    let button = window.find_text("Button").unwrap();
    window.click(button);
    assert_eq!(window.view.dock.over, Some(Panel::Palette));
    let at = window.at(64.0, 80.0);
    window.click(at);
    assert_eq!(window.view.dock.over, None);
    assert_eq!(window.position("Button1"), (64, 80));

    // Esc também esconde
    window.click(tab);
    window.key(eframe::egui::Key::Escape);
    assert_eq!(window.view.dock.over, None);

    // O que foi digitado no Inspetor não se perde quando ele se esconde
    let inspector = place(&mut window, Panel::Inspector).unwrap();
    pin(&mut window, inspector);
    let edges = window.view.dock.arranged.strips.clone();
    let left = edges.iter().find(|(region, ..)| *region == Region::Left).unwrap().1;
    for (end, tag) in [(0, "pelo editor"), (1, "pela aba"), (2, "pelo X")] {
        let left_tab = pos2((left.left + left.right) / 2.0, left.top + 30.0);
        window.click(left_tab);
        assert_eq!(window.view.dock.over, Some(Panel::Inspector));
        let filter = window.find_text("Filtrar");
        if let Some(filter) = filter {
            window.click(filter);
            window.type_text("Caption");
            window.settle();
        }
        let caption = window.designer().design.props.iter().find(|p| p.name == "Caption").unwrap().value.clone();
        let row = caption_field(&mut window, &caption);
        window.double_click(row);
        window.key_with(eframe::egui::Key::A, eframe::egui::Modifiers::COMMAND);
        window.type_text(tag);
        match end {
            0 => {
                let empty = window.at(300.0, 200.0);
                window.click(empty);
            }
            1 => window.click(left_tab),
            _ => {
                let over = window.view.workspace.options.options.layout.over(Panel::Inspector, &window.view.dock.arranged).unwrap().0;
                close(&mut window, over);
            }
        }
        window.settle();
        assert!(window.lfm().contains(&format!("'{tag}'")), "{tag}: {}", window.lfm());
        assert_eq!(window.view.dock.over, None);
    }
    // Pelo menu ele volta aberto, e o alfinete o fixa de novo
    menu(&mut window, &["Exibir", "Painéis", "Inspetor"]);
    assert_eq!(window.view.dock.over, Some(Panel::Inspector));
    window.key(eframe::egui::Key::Escape);
    let layout = &window.view.workspace.options.options.layout;
    let over = layout.over(Panel::Inspector, &window.view.dock.arranged).unwrap().0;
    if window.view.dock.over.is_none() {
        window.click(pos2((left.left + left.right) / 2.0, left.top + 30.0));
    }
    pin(&mut window, over);
    assert_eq!(place(&mut window, Panel::Inspector), Some(inspector));
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

/// O último texto igual na tela: o campo de valor vem depois do título do formulário.
fn caption_field(window: &mut Window, text: &str) -> Pos2 {
    fn find(shape: &eframe::egui::Shape, text: &str, found: &mut Vec<Pos2>) {
        match shape {
            eframe::egui::Shape::Text(t) if t.galley.text() == text => {
                found.push(t.pos + t.galley.rect.center().to_vec2());
            }
            eframe::egui::Shape::Vec(list) => list.iter().for_each(|s| find(s, text, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    window.frame_output(vec![]).shapes.iter().for_each(|s| find(&s.shape, text, &mut found));
    // O painel está à esquerda, por cima do editor
    found.into_iter().filter(|p| p.x < 330.0).max_by(|a, b| a.y.total_cmp(&b.y)).expect("o campo Caption")
}
