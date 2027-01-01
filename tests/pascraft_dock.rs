//! Os painéis em volta do editor: arrastar, juntar em abas, fechar, reabrir e guardar.

mod common;

use std::time::Duration;

use common::{Window, temp_dir};
use eframe::egui::{self, Event, Key, Modifiers, OutputCommand, PointerButton, Pos2, pos2};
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
        // Ao passar pela borda, o Windows avisa que o mouse saiu, e o arraste continua
        if to.x > 1180.0 {
            window.frame(vec![Event::PointerGone]);
        }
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

/// O painel aberto por cima do editor some alguns quadros depois do clique fora dele.
fn leave(window: &mut Window) {
    for _ in 0..5 {
        window.frame(vec![]);
    }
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
    leave(&mut window);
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
        leave(&mut window);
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

fn all_texts(window: &mut Window, text: &str) -> Vec<Pos2> {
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
    found
}

/// O campo de valor vem depois do título do formulário, no painel que está à esquerda.
fn caption_field(window: &mut Window, text: &str) -> Pos2 {
    let found = all_texts(window, text).into_iter().filter(|p| p.x < 330.0);
    found.max_by(|a, b| a.y.total_cmp(&b.y)).expect("o campo Caption")
}

/// Uma linha da árvore: à esquerda, enquanto os componentes da tela ficam à direita.
fn tree_row(window: &mut Window, name: &str) -> Option<Pos2> {
    all_texts(window, name).into_iter().find(|p| p.x < 300.0)
}

#[test]
fn the_structure_shows_where_each_component_is() {
    use eframe::egui::{Key, Modifiers};
    use pascraft::controller::pascraft_designer::Action;
    let folder = temp_dir("estrutura");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    let layout = &mut window.view.workspace.options.options.layout;
    layout.close(Panel::Inspector); // sobra a altura toda para a árvore
    layout.open(Panel::Structure);
    window.add("TPageControl", 16.0, 16.0);
    let mut add = |class: &str, parent: &str| {
        let (class, parent) = (class.to_owned(), parent.to_owned());
        window.run(Command::Design(Action::Add { class, parent, left: 0, top: 0 }));
        assert_eq!(window.designer().message, "");
    };
    add("TTabSheet", "PageControl1");
    add("TTabSheet", "PageControl1");
    add("TEdit", "TabSheet1");
    add("TButton", "TabSheet2");
    window.settle();

    // Cada um dentro do pai, mais para a direita
    let names = ["Form1", "PageControl1", "TabSheet1", "Edit1", "TabSheet2", "Button1"];
    let rows: Vec<Pos2> = names.iter().map(|n| tree_row(&mut window, n).unwrap_or_else(|| panic!("sem {n}"))).collect();
    assert!(rows.windows(2).all(|w| w[0].y < w[1].y), "{rows:?}");
    let shown = |window: &Window, name: &str| window.designer().design.find(name).unwrap().shown;
    assert!(!shown(&window, "Edit1") && shown(&window, "Button1"));

    // O clique seleciona, e mostra a aba em que ele está
    window.click(rows[3]);
    assert_eq!(window.designer().design.selected, "Edit1");
    assert!(shown(&window, "Edit1") && !shown(&window, "Button1"));

    // Fechar esconde o que há dentro; selecionar de outro lugar abre de novo
    window.key(Key::ArrowLeft);
    assert_eq!(window.designer().design.selected, "TabSheet1");
    window.key(Key::ArrowLeft);
    assert_eq!(tree_row(&mut window, "Edit1"), None);
    window.run(Command::Design(Action::Select("Edit1".into())));
    window.settle();
    assert!(tree_row(&mut window, "Edit1").is_some());

    // Ctrl junta à seleção, e as setas andam
    window.click(rows[1]);
    window.key(Key::ArrowDown);
    assert_eq!(window.designer().design.selected, "TabSheet1");
    window.frame(vec![eframe::egui::Event::PointerMoved(rows[4])]);
    for pressed in [true, false] {
        window.frame(vec![
            eframe::egui::Event::Key { key: Key::F20, physical_key: None, pressed, repeat: false, modifiers: Modifiers::COMMAND },
            eframe::egui::Event::PointerButton { pos: rows[4], button: eframe::egui::PointerButton::Primary, pressed, modifiers: Modifiers::COMMAND },
        ]);
    }
    window.settle();
    assert_eq!(window.designer().design.selected_names(), "TabSheet1,TabSheet2");

    // A ordem das abas muda pelo botão do título, e a árvore acompanha
    window.click(rows[4]);
    let up = window.find_text("↑").expect("o botão de ordem");
    window.click(up);
    let (first, second) = (tree_row(&mut window, "TabSheet2").unwrap(), tree_row(&mut window, "TabSheet1").unwrap());
    assert!(first.y < second.y);

    // Delete apaga com tudo o que está dentro
    window.click(first);
    window.key(Key::Delete);
    assert!(window.designer().design.find("TabSheet2").is_none());
    assert_eq!(tree_row(&mut window, "Button1"), None);
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn tabs_are_dragged_like_the_ones_of_the_editor() {
    let folder = temp_dir("paineis abas");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    let tabs = |window: &Window| {
        let layout = &window.view.workspace.options.options.layout;
        layout.groups.iter().find(|g| g.panels.contains(&Panel::Project)).unwrap().panels.clone()
    };
    // Solto entre duas abas, entra entre elas
    let inspector = place(&mut window, Panel::Inspector).unwrap();
    let structure = window.find_text("Estrutura").unwrap();
    drag(&mut window, title(inspector), structure - eframe::egui::vec2(15.0, 0.0));
    assert_eq!(tabs(&window), [Panel::Project, Panel::Inspector, Panel::Structure]);

    // Na fileira só a ordem muda, mesmo com a mão tremendo para cima e para baixo
    let (project, structure) = (window.find_text("Projeto").unwrap(), window.find_text("Estrutura").unwrap());
    let project = if project.y < 80.0 { all_texts(&mut window, "Projeto")[1] } else { project };
    drag(&mut window, project, structure + eframe::egui::vec2(20.0, 9.0));
    assert_eq!(tabs(&window), [Panel::Inspector, Panel::Structure, Panel::Project]);
    let project = all_texts(&mut window, "Projeto")[1];
    let inspector = window.find_text("Inspetor").unwrap();
    drag(&mut window, project, inspector - eframe::egui::vec2(20.0, 9.0));
    assert_eq!(tabs(&window), [Panel::Project, Panel::Inspector, Panel::Structure]);

    // Longe da fileira ele ainda se solta
    let inspector = window.find_text("Inspetor").unwrap();
    drag(&mut window, inspector, pos2(150.0, 600.0));
    assert_eq!(tabs(&window), [Panel::Project, Panel::Structure]);
    assert!(place(&mut window, Panel::Inspector).unwrap().top > 300.0);
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn compiling_shows_the_hidden_messages() {
    let folder = temp_dir("mensagens ocultas");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    window.view.workspace.options.options.layout.hide(Panel::Messages, true);
    window.frame(vec![]);
    assert_eq!(window.view.dock.over, None);

    // Pelo teclado, como a pessoa faz: não há erro nenhum para trazer o painel
    window.key_with(Key::F9, Modifiers::COMMAND);
    window.frame(vec![]);
    assert_eq!(window.view.dock.over, Some(Panel::Messages));
    window.settle();
    assert_eq!(window.view.dock.over, Some(Panel::Messages), "continua à vista ao terminar");
    assert!(place(&mut window, Panel::Messages).is_none(), "abre por cima, sem deixar de ser oculto");

    // Um clique fora esconde, e compilar de novo mostra
    let center = window.view.dock.arranged.center;
    window.click(pos2(center.left + 30.0, center.top + 60.0));
    leave(&mut window);
    assert_eq!(window.view.dock.over, None);
    window.key_with(Key::F9, Modifiers::COMMAND);
    window.settle();
    assert_eq!(window.view.dock.over, Some(Panel::Messages));
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

/// Os botões à direita do título: 0 fecha, os outros vêm antes dele.
fn child_button(window: &mut Window, name: &str, index: usize) {
    use eframe::egui::{Event, PointerButton};
    let width = window.children.borrow()[name].size.x;
    let at = pos2(width - 20.0 - 26.0 * index as f32, 21.0);
    let press = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    window.child_frame(name, vec![Event::PointerMoved(at)]);
    window.child_frame(name, vec![press(true)]);
    window.child_frame(name, vec![press(false)]);
}

/// Arrasta a partir do título em uma janela solta até um ponto da principal.
fn drag_child(window: &mut Window, name: &str, to: Pos2) {
    use common::MAIN;
    use eframe::egui::{Event, PointerButton};
    let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let from = pos2(30.0, 21.0);
    let (corner, scale) = (window.children.borrow()[name].corner, window.children.borrow()[name].scale);
    // De pixels da mesa para pontos da janela solta, abaixo da barra de título
    let to = ((MAIN + to.to_vec2()).to_vec2() - corner.to_vec2()) / scale - eframe::egui::vec2(0.0, 30.0);
    let to = to.to_pos2();
    window.child_frame(name, vec![Event::PointerMoved(from)]);
    window.child_frame(name, vec![press(from, true)]);
    for step in 1..=5 {
        window.child_frame(name, vec![Event::PointerMoved(from + (to - from) * (step as f32 / 5.0))]);
        // Ao passar pela borda, o Windows avisa que o mouse saiu, e o arraste continua
        window.child_frame(name, vec![Event::PointerGone]);
    }
    window.child_frame(name, vec![press(to, false)]);
    window.frame(vec![]);
}

fn titles(window: &mut Window) -> Vec<String> {
    window.frame(vec![]);
    window.frame(vec![]);
    window.children.borrow().keys().cloned().collect()
}

#[test]
fn a_panel_goes_to_its_own_window_and_back() {
    let folder = temp_dir("janela solta");
    let config = folder.join("config");
    let mut window = Window::with_config(&config);
    window.desk(1.5);
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    window.add("TButton", 40.0, 40.0);
    assert!(titles(&mut window).is_empty());

    // O botão ao lado do alfinete solta, perto de onde o painel estava
    let palette = place(&mut window, Panel::Palette).unwrap();
    window.click(pos2(palette.right - 20.0 - 52.0, palette.top + 21.0));
    assert_eq!(titles(&mut window), ["Componentes"]);
    assert_eq!(place(&mut window, Panel::Palette), None);
    assert_eq!(window.view.dock.arranged.center.right, 1180.0);
    let corner = window.children.borrow()["Componentes"].corner;
    let expected = common::MAIN + eframe::egui::vec2(palette.left + 24.0, palette.top + 24.0);
    assert!((corner - expected).length() < 1.0, "{corner:?} {expected:?}");
    assert!(window.child_text("Componentes", "Button").is_some());

    // Encaixar devolve ao mesmo lugar
    child_button(&mut window, "Componentes", 1);
    assert!(titles(&mut window).is_empty());
    assert_eq!(place(&mut window, Panel::Palette), Some(palette));

    // Arrastar para fora da janela também solta, onde o mouse está
    let project = place(&mut window, Panel::Project).unwrap();
    let tab = window.find_text("Estrutura").unwrap();
    drag(&mut window, tab, pos2(1400.0, 300.0));
    assert_eq!(titles(&mut window), ["Estrutura"]);
    assert_eq!(place(&mut window, Panel::Project), Some(project), "o vizinho fica");
    let corner = window.children.borrow()["Estrutura"].corner;
    assert_eq!(corner, common::MAIN + eframe::egui::vec2(1340.0, 286.0));

    // Outro painel solto em cima dela vira aba, e volta por arraste
    let palette_title = title(place(&mut window, Panel::Palette).unwrap());
    drag(&mut window, palette_title, pos2(1400.0, 400.0));
    assert_eq!(titles(&mut window), ["Componentes"], "uma janela, com o último na frente");
    assert!(window.child_text("Componentes", "Estrutura").is_some());
    drag_child(&mut window, "Componentes", pos2(1170.0, 400.0));
    assert_eq!(titles(&mut window).len(), 1, "um foi, o outro ficou");

    // O lugar para onde a pessoa leva a janela fica guardado
    let left = titles(&mut window)[0].clone();
    window.children.borrow_mut().get_mut(&left).unwrap().corner = pos2(300.0, 200.0);
    for _ in 0..5 {
        window.frame(vec![]);
    }
    std::thread::sleep(Duration::from_millis(450));
    window.frame(vec![]);
    window.frame(vec![]);
    let saved = std::fs::read_to_string(config.join("options.json")).unwrap();
    assert!(saved.replace(char::is_whitespace, "").contains("\"x\":300.0,\"y\":200.0"), "{saved}");

    // O X da janela fecha o painel, que volta pelo menu na mesma janela
    window.children.borrow_mut().get_mut(&left).unwrap().close = true;
    assert!(titles(&mut window).is_empty());
    menu(&mut window, &["Exibir", "Painéis"]);
    menu(&mut window, &[left.as_str()]);
    assert_eq!(titles(&mut window), std::slice::from_ref(&left));
    assert_eq!(window.children.borrow()[&left].corner, pos2(300.0, 200.0));
    window.view.workspace.options.options.layout = Default::default();
    assert!(titles(&mut window).is_empty());
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_keyboard_works_from_a_loose_window() {
    use eframe::egui::Event;
    let folder = temp_dir("teclas da janela solta");
    let mut window = Window::with_config(&folder.join("config"));
    window.desk(1.0);
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    window.add("TButton", 40.0, 40.0);
    let palette = place(&mut window, Panel::Palette).unwrap();
    window.click(pos2(palette.right - 20.0 - 52.0, palette.top + 21.0));
    assert_eq!(titles(&mut window), ["Componentes"]);
    let key = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let send = |window: &mut Window, event: Event| {
        window.child_frame("Componentes", vec![event]);
        window.settle();
    };
    // O que nenhum campo usa é do formulário
    let button = window.at(50.0, 50.0);
    window.click(button);
    assert!(window.lfm().contains("Button1"));
    send(&mut window, key(Key::Delete, Modifiers::NONE));
    assert!(!window.lfm().contains("Button1"));
    send(&mut window, key(Key::Z, Modifiers::COMMAND | Modifiers::CTRL));
    assert!(window.lfm().contains("Button1"));
    // E os atalhos da IDE também: F12 vai para o código, e o painel do formulário some
    assert!(window.document().show_form);
    send(&mut window, key(Key::F12, Modifiers::NONE));
    assert!(!window.document().show_form);
    assert!(titles(&mut window).is_empty());
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn only_the_editor_and_back() {
    let folder = temp_dir("so o editor");
    let mut window = Window::with_config(&folder.join("config"));
    window.desk(1.0);
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.run(Command::ShowForm(false));
    window.settle();
    window.view.workspace.options.options.layout.hide(Panel::Messages, true);
    // Um painel solto também sai da frente
    let project = place(&mut window, Panel::Project).unwrap();
    window.click(pos2(project.right - 20.0 - 52.0, project.top + 21.0));
    assert_eq!(titles(&mut window), ["Projeto"]);
    let before = window.view.workspace.options.options.layout.clone();

    let keys = Modifiers::COMMAND | Modifiers::CTRL | Modifiers::SHIFT;
    window.key_with(Key::F12, keys);
    assert!(titles(&mut window).is_empty());
    let center = window.view.dock.arranged.center;
    assert_eq!((center.left, center.right, center.bottom), (0.0, 1180.0, window.view.dock.arranged.area.bottom));
    assert!(window.view.workspace.status.contains("Ctrl+Shift+F12"), "{}", window.view.workspace.status);

    // Um painel chamado aparece, só ele, e o X o dispensa sem mexer no layout
    window.view.workspace.messages.push(Message::new(Severity::Hint, "uma mensagem"));
    assert!(window.find_text("uma mensagem").is_none());
    menu(&mut window, &["Exibir", "Painéis", "Mensagens"]);
    assert!(window.find_text("uma mensagem").is_some());
    let layout = &window.view.workspace.options.options.layout;
    let over = layout.over(Panel::Messages, &window.view.dock.arranged).unwrap().0;
    close(&mut window, over);
    assert!(window.find_text("uma mensagem").is_none());
    assert!(titles(&mut window).is_empty());

    window.key_with(Key::F12, keys);
    assert_eq!(titles(&mut window), ["Projeto"]);
    assert_eq!(window.view.workspace.options.options.layout, before);
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

/// Seleciona várias mensagens com o mouse e o teclado, e copia.
#[test]
fn copies_many_messages() {
    let folder = temp_dir("copiar mensagens");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    window.view.workspace.messages.clear();
    for name in ["alfa", "beta", "gama"] {
        window.view.workspace.messages.push(Message::new(Severity::Hint, format!("Hint: {name}")));
    }
    let copied = |window: &mut Window| {
        let output = window.frame_output(vec![Event::Copy]);
        output.platform_output.commands.iter().find_map(|c| match c {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
    };
    let click = |window: &mut Window, text: &str, modifiers: Modifiers| {
        let pos = window.find_text(text).unwrap();
        for pressed in [true, false] {
            let button = PointerButton::Primary;
            let click = Event::PointerButton { pos, button, pressed, modifiers };
            window.frame(vec![Event::ModifiersChanged(modifiers), Event::PointerMoved(pos), click]);
        }
        window.frame(vec![]);
    };
    window.frame(vec![]);
    click(&mut window, "Hint: alfa", Modifiers::NONE);
    assert_eq!(copied(&mut window).as_deref(), Some("Hint: alfa"));
    click(&mut window, "Hint: gama", Modifiers::COMMAND);
    assert_eq!(copied(&mut window).as_deref(), Some("Hint: alfa\r\nHint: gama"));
    click(&mut window, "Hint: beta", Modifiers::NONE);
    click(&mut window, "Hint: gama", Modifiers::SHIFT);
    assert_eq!(copied(&mut window).as_deref(), Some("Hint: beta\r\nHint: gama"));

    // Arrastando, de baixo para cima
    let (from, to) = (window.find_text("Hint: gama").unwrap(), window.find_text("Hint: alfa").unwrap());
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(from.lerp(to, 0.5))]);
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    assert_eq!(copied(&mut window).as_deref(), Some("Hint: alfa\r\nHint: beta\r\nHint: gama"));

    click(&mut window, "Hint: beta", Modifiers::NONE);
    window.key_with(Key::A, Modifiers::COMMAND);
    assert_eq!(copied(&mut window).unwrap().lines().count(), 3);

    // Outra compilação: a seleção de antes não vale para as mensagens novas
    window.view.workspace.messages = vec![Message::new(Severity::Hint, "Hint: outra")];
    window.frame(vec![]);
    assert_eq!(copied(&mut window), None);

    let pos = window.find_text("Hint: outra").unwrap();
    window.right_click(pos);
    let button = window.find_text("Copiar todas").unwrap();
    window.frame(vec![Event::PointerMoved(button)]);
    let press = |pressed| Event::PointerButton { pos: button, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    window.frame(vec![press(true)]);
    let output = window.frame_output(vec![press(false)]);
    let text = output.platform_output.commands.iter().any(|c| matches!(c, OutputCommand::CopyText(t) if t == "Hint: outra"));
    assert!(text, "pelo botão direito");
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

/// Arrasta sem ter clicado antes, começando no texto, ao lado dele ou abaixo da última mensagem.
#[test]
fn drags_over_messages_from_anywhere() {
    let folder = temp_dir("arrastar mensagens");
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    let unit = folder.join("unit1.pas");
    let mut wrong = Vec::new();
    for (case, right, rows) in [("texto", 0.0, 3), ("ao lado", 400.0, 3), ("abaixo", 400.0, 2)] {
        // Mensagens novas: nada selecionado, e o teclado fora da lista
        let message = |i| Message { file: Some(unit.clone()), line: i, column: 1, ..Message::new(Severity::Hint, format!("{case} {i}")) };
        window.view.workspace.messages = (1..=rows).map(message).collect();
        window.frame(vec![]);
        window.frame(vec![]);
        let row = |window: &mut Window, i: usize| window.find_text(&format!("unit1.pas({i},1) {case} {i}")).unwrap();
        let below = if case == "abaixo" { 25.0 } else { 0.0 };
        let from = row(&mut window, rows) + egui::vec2(right, below);
        let to = row(&mut window, 1) + egui::vec2(right, 0.0);
        window.button(from, true);
        for step in 1..=5 {
            window.frame(vec![Event::PointerMoved(from.lerp(to, step as f32 / 5.0))]);
        }
        window.button(to, false);
        let output = window.frame_output(vec![Event::Copy]);
        let copied = output.platform_output.commands.iter().find_map(|c| match c {
            OutputCommand::CopyText(text) => Some(text.lines().count()),
            _ => None,
        });
        if copied != Some(rows) {
            wrong.push((case, copied));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

fn structure_window(folder: &std::path::Path, kind: ProjectKind) -> Window {
    let mut window = Window::with_config(&folder.join("config"));
    window.run(Command::NewProject(folder.join("demo.lpi"), kind));
    window.settle();
    assert_eq!(window.designer().status, pascraft::controller::pascraft_designer::HostStatus::Ready);
    let layout = &mut window.view.workspace.options.options.layout;
    layout.close(Panel::Inspector); // sobra a altura toda para a árvore
    layout.open(Panel::Structure);
    window
}

fn add_to(window: &mut Window, class: &str, parent: &str, left: i32, top: i32) {
    use pascraft::controller::pascraft_designer::Action;
    let (class, parent) = (class.to_owned(), parent.to_owned());
    window.run(Command::Design(Action::Add { class, parent, left, top }));
    window.settle();
    assert_eq!(window.designer().message, "");
}

/// O pai, e o lugar dentro dele.
fn lives(window: &Window, name: &str) -> (String, i32, i32) {
    let c = window.designer().design.find(name).expect(name);
    (c.parent.clone(), c.left, c.top)
}

fn drag_row(window: &mut Window, name: &str, to: &str) {
    let from = tree_row(window, name).unwrap_or_else(|| panic!("sem {name}"));
    let to = tree_row(window, to).unwrap_or_else(|| panic!("sem {to}"));
    drag(window, from, to);
    window.settle();
}

#[test]
fn drags_a_component_into_another_in_the_structure() {
    use eframe::egui::Key;
    use pascraft::controller::pascraft_designer::Action;
    let folder = temp_dir("estrutura arrastar");
    let mut window = structure_window(&folder, ProjectKind::Window);
    add_to(&mut window, "TPanel", "", 100, 40);
    add_to(&mut window, "TPanel", "", 100, 150);
    add_to(&mut window, "TButton", "", 120, 50);
    add_to(&mut window, "TEdit", "", 10, 200);
    let before = window.lfm();

    // Fica no mesmo lugar da tela
    drag_row(&mut window, "Button1", "Panel1");
    let (parent, left, top) = lives(&window, "Button1");
    assert_eq!(parent, "Panel1");
    assert!((18..=20).contains(&left) && (8..=10).contains(&top), "{left},{top}");
    assert_eq!(window.designer().design.selected, "Button1");
    window.run(Command::Design(Action::Undo));
    window.settle();
    assert_eq!(window.lfm(), before);
    window.run(Command::Design(Action::Redo));
    window.settle();
    assert_eq!(lives(&window, "Button1").0, "Panel1");

    // Longe do painel: entra pela borda, à vista
    drag_row(&mut window, "Edit1", "Button1");
    let (parent, left, _) = lives(&window, "Edit1");
    assert_eq!((parent.as_str(), left), ("Panel1", 0), "sobre quem não aceita, vale o painel em volta");

    // Um painel com tudo dentro; ele não entra no próprio filho
    drag_row(&mut window, "Panel1", "Panel2");
    assert_eq!((lives(&window, "Panel1").0, lives(&window, "Button1").0), ("Panel2".into(), "Panel1".into()));
    let same = window.lfm();
    drag_row(&mut window, "Panel2", "Panel1");
    drag_row(&mut window, "Panel2", "Button1");
    assert_eq!(window.lfm(), same);

    // Vários de uma vez, de volta para o formulário
    window.run(Command::Design(Action::Select("Button1,Edit1".into())));
    window.settle();
    drag_row(&mut window, "Edit1", "Form1");
    assert_eq!((lives(&window, "Button1").0, lives(&window, "Edit1").0), ("Form1".into(), "Form1".into()));
    assert_eq!(window.designer().design.selected_names(), "Button1,Edit1");

    // Esc desiste
    let (from, to) = (tree_row(&mut window, "Edit1").unwrap(), tree_row(&mut window, "Panel2").unwrap());
    let same = window.lfm();
    window.frame(vec![Event::PointerMoved(from)]);
    window.button(from, true);
    window.frame(vec![Event::PointerMoved((from + to.to_vec2()) / 2.0)]);
    window.frame(vec![Event::PointerMoved(to)]);
    window.key(Key::Escape);
    window.button(to, false);
    window.settle();
    assert_eq!(window.lfm(), same);

    // Uma aba só entra em outro TPageControl, e um item de menu em outro menu
    add_to(&mut window, "TPageControl", "", 0, 0);
    add_to(&mut window, "TPageControl", "", 0, 100);
    add_to(&mut window, "TTabSheet", "PageControl1", 0, 0);
    add_to(&mut window, "TMainMenu", "", 300, 10);
    add_to(&mut window, "TPopupMenu", "", 300, 50);
    add_to(&mut window, "TMenuItem", "MainMenu1", 0, 0);
    drag_row(&mut window, "TabSheet1", "Panel2");
    assert_eq!(lives(&window, "TabSheet1").0, "PageControl1");
    drag_row(&mut window, "TabSheet1", "PageControl2");
    assert_eq!(lives(&window, "TabSheet1").0, "PageControl2");
    drag_row(&mut window, "Edit1", "TabSheet1");
    assert_eq!(lives(&window, "Edit1").0, "TabSheet1");
    drag_row(&mut window, "MenuItem1", "PopupMenu1");
    assert!(window.lfm().contains("object PopupMenu1: TPopupMenu"));
    assert_eq!(lives(&window, "MenuItem1").0, "PopupMenu1");
    // Um menu não fica dentro de ninguém
    drag_row(&mut window, "MainMenu1", "Panel2");
    assert_eq!(window.designer().message, "");

    window.run(Command::Compile);
    window.settle();
    let errors: Vec<_> = window.view.workspace.messages.iter().filter(|m| m.severity == Severity::Error).collect();
    assert!(errors.is_empty(), "{errors:?}");
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn drags_lmx_controls_in_the_structure() {
    let folder = temp_dir("estrutura lmx");
    let mut window = structure_window(&folder, ProjectKind::Lmx);
    add_to(&mut window, "TLMXPanel", "", 100, 40);
    add_to(&mut window, "TLMXPanel", "", 20, 180);
    add_to(&mut window, "TLMXButton", "", 120, 60);
    drag_row(&mut window, "LMXButton1", "LMXPanel1");
    assert_eq!(lives(&window, "LMXButton1"), ("LMXPanel1".into(), 20, 20));
    drag_row(&mut window, "LMXPanel1", "LMXPanel2");
    assert_eq!(lives(&window, "LMXPanel1"), ("LMXPanel2".into(), 0, 0));
    let same = window.lfm();
    drag_row(&mut window, "LMXPanel2", "LMXButton1");
    assert_eq!(window.lfm(), same);
    drag_row(&mut window, "LMXButton1", "Form1");
    assert_eq!(lives(&window, "LMXButton1"), ("Form1".into(), 40, 200));
    drop(window);
    let _ = std::fs::remove_dir_all(folder);
}
