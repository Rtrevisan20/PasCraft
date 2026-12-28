//! O designer, na janela inteira.

mod common;

use std::process::Command as Process;
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::{Event, Key, Modifiers, OutputCommand, PointerButton, Pos2};
use pascraft::controller::pascraft_designer::{Action, HostStatus};
use pascraft::controller::pascraft_workspace::Command;

#[test]
fn draws_moves_edits_and_deletes() {
    let dir = temp_dir("designer");
    let mut window = Window::new_project(&dir);
    window.add("TPanel", 200.0, 104.0);
    window.add("TCheckBox", 216.0, 120.0);
    assert_eq!(window.designer().design.find("CheckBox1").unwrap().parent, "Panel1");
    window.add("TButton", 40.0, 48.0);
    assert_eq!(window.position("Button1"), (40, 48));
    assert_eq!(window.designer().design.selected, "Button1");
    let code = window.code();
    assert!(code.contains("  TForm1 = class(TForm)\n    Panel1: TPanel;\n    CheckBox1: TCheckBox;\n    Button1: TButton;\n  private"), "{code}");
    assert!(code.contains("Dialogs, ExtCtrls, StdCtrls;"), "{code}");

    // Arrasta 80 x 40 em dois passos
    let (from, middle, to) =
        (window.at(60.0, 60.0), window.at(100.0, 70.0), window.at(140.0, 100.0));
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(middle)]);
    window.settle();
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    window.settle();
    assert_eq!(window.position("Button1"), (120, 88));

    // Setas ajustam de 1 em 1
    window.key(Key::ArrowRight);
    window.key(Key::ArrowDown);
    assert_eq!(window.position("Button1"), (121, 89));

    window.set("Caption", "Olá, ação");
    assert!(window.lfm().contains("Caption = 'Olá, ação'"));
    window.set("Width", "abc");
    assert!(!window.designer().message.is_empty(), "valor inválido precisa avisar");
    window.set("Name", "BtnOk");
    assert!(window.code().contains("    BtnOk: TButton;\n  private"));

    // Clique vazio seleciona o formulário, e Delete não o apaga
    let empty = window.at(400.0, 280.0);
    window.click(empty);
    assert_eq!(window.designer().design.selected, "");
    window.key(Key::Delete);
    assert_eq!(window.designer().design.components.len(), 3);

    let panel = window.at(350.0, 145.0);
    window.click(panel);
    assert_eq!(window.designer().design.selected, "Panel1");
    window.key(Key::Delete);
    assert_eq!(window.designer().design.components.len(), 1, "o filho vai junto");
    assert!(!window.code().contains("Panel1") && !window.code().contains("CheckBox1"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn resizes_and_undoes() {
    let dir = temp_dir("resize");
    let mut window = Window::new_project(&dir);
    let empty = window.lfm();
    window.add("TButton", 40.0, 48.0);
    let added = window.lfm();
    let size = |w: &Window| {
        let c = w.designer().design.find("Button1").unwrap();
        (c.left, c.top, c.width, c.height)
    };
    assert_eq!(size(&window), (40, 48, 75, 25));

    // A alça de baixo à direita
    let (from, middle, to) =
        (window.at(115.0, 73.0), window.at(130.0, 80.0), window.at(168.0, 104.0));
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(middle)]);
    window.settle();
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    window.settle();
    assert_eq!(size(&window), (40, 48, 128, 56));

    // O arrasto inteiro é um passo de desfazer
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_eq!(window.lfm(), added);
    window.key_with(Key::Y, Modifiers::COMMAND);
    assert_eq!(size(&window), (40, 48, 128, 56));
    window.key_with(Key::Z, Modifiers::COMMAND);
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert_eq!(window.lfm(), empty);
    assert!(!window.code().contains("Button1"), "a declaração também sai");
    window.key_with(Key::Y, Modifiers::COMMAND);
    assert!(window.code().contains("Button1: TButton;"));

    // O formulário, pela borda direita
    let blank = window.at(400.0, 280.0);
    window.click(blank);
    let (from, to) = (window.at(480.0, 160.0), window.at(560.0, 160.0));
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    window.settle();
    assert_eq!((window.designer().design.width, window.designer().design.height), (560, 320));
    assert!(window.lfm().contains("  Width = 560") && window.lfm().contains("  Left = 300"));

    window.run(Command::Save { overwrite: false });
    assert!(!window.view.workspace.any_modified());
    window.key_with(Key::Z, Modifiers::COMMAND);
    assert!(window.view.workspace.any_modified());
    window.key_with(Key::Y, Modifiers::COMMAND);
    assert!(!window.view.workspace.any_modified(), "voltou ao que está no disco");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn survives_a_dead_host() {
    let dir = temp_dir("dead");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    window.set("Caption", "Fica");
    let before = window.lfm();

    let pid = window.designer().host_pid().unwrap().to_string();
    let killed = Process::new("taskkill").args(["/F", "/PID", &pid]).output().unwrap();
    assert!(killed.status.success());
    let start = Instant::now();
    while !matches!(window.designer().status, HostStatus::Stopped(_)) {
        assert!(start.elapsed() < Duration::from_secs(5), "a queda não foi notada");
        std::thread::sleep(Duration::from_millis(5));
        window.frame(vec![]);
    }

    window.run(Command::Design(Action::Restart));
    assert_eq!(window.designer().status, HostStatus::Ready);
    assert_eq!(window.lfm(), before);
    assert!(window.view.workspace.any_modified(), "ainda falta salvar");
    window.add("TEdit", 40.0, 200.0);
    assert_eq!(window.designer().design.components.len(), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn two_forms_keep_their_own_changes() {
    let dir = temp_dir("two");
    let mut window = Window::new_project(&dir);
    let copy = |name: &str| {
        let text = std::fs::read_to_string(dir.join(format!("unit1.{name}"))).unwrap();
        let text = text.replace("Form1", "Form2").replace("Unit1", "unit2");
        std::fs::write(dir.join(format!("unit2.{name}")), text).unwrap();
    };
    copy("pas");
    copy("lfm");
    window.add("TButton", 40.0, 48.0);
    window.run(Command::Open(dir.join("unit2.lfm")));
    assert_eq!(window.designer().design.form, "Form2");
    window.add("TMemo", 80.0, 80.0);
    assert!(window.code().contains("Memo1: TMemo;") && !window.code().contains("Button1"));
    window.run(Command::Activate(0));
    assert_eq!(window.designer().design.form, "Form1");
    assert_eq!(window.designer().design.components.len(), 1);
    assert!(window.code().contains("Button1: TButton;") && !window.code().contains("Memo1"));
    window.run(Command::SaveAll { overwrite: false });
    assert!(!window.view.workspace.any_modified());
    let saved = std::fs::read_to_string(dir.join("unit2.lfm")).unwrap();
    assert!(saved.contains("object Memo1: TMemo") && saved.contains("Form2: TForm2"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bad_form_is_never_overwritten() {
    let dir = temp_dir("bad");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    let good = window.lfm();
    let bad = "object Form2: TForm2\n  object X: TNaoExiste\n  end\nend\n";
    std::fs::write(dir.join("ruim.lfm"), bad).unwrap();
    std::fs::write(dir.join("ruim.pas"), "unit ruim;\ninterface\nimplementation\nend.").unwrap();
    window.run(Command::Open(dir.join("ruim.lfm")));
    assert!(window.designer().load_error.as_ref().unwrap().contains("TNaoExiste"));
    // Um comando agora não pode cair no formulário anterior, que o processo ainda tem
    window.run(Command::Design(Action::Delete("Button1".into())));
    window.run(Command::SaveAll { overwrite: false });
    assert_eq!(std::fs::read_to_string(dir.join("ruim.lfm")).unwrap(), bad);
    window.run(Command::Activate(0));
    assert_eq!(window.lfm(), good);
    std::fs::remove_dir_all(dir).unwrap();
}

fn value(window: &Window, prop: &str) -> String {
    let props = &window.designer().design.props;
    props.iter().find(|p| p.name == prop).unwrap_or_else(|| panic!("sem {prop}")).value.clone()
}

fn add_item(window: &mut Window, class: &str, parent: &str) {
    window.run(Command::Design(Action::Add {
        class: class.into(),
        parent: parent.into(),
        left: 0,
        top: 0,
    }));
    assert_eq!(window.designer().message, "");
}

#[test]
fn edits_what_is_inside_properties() {
    let dir = temp_dir("nested");
    let mut window = Window::new_project(&dir);
    window.add("TMemo", 40.0, 48.0);
    window.set("Font.Color", "clRed");
    window.set("Font.Style", "[fsBold]");
    window.set("Lines", "um\nação");
    assert_eq!(value(&window, "Font.Color"), "clRed");
    assert!(value(&window, "Lines").contains("ação"));
    let lfm = window.lfm();
    assert!(lfm.contains("Font.Color = clRed") && lfm.contains("Font.Style = [fsBold]"), "{lfm}");
    window.set("Font.Nada", "1");
    assert!(window.designer().message.contains("Font.Nada"));

    // Passos do mesmo arrasto no seletor de cores: um só no desfazer
    let before = window.lfm();
    for color in ["$000000FF", "$0000FF00", "$00FF0000"] {
        window.run(Command::Design(Action::SetProperty {
            name: "Memo1".into(),
            prop: "Color".into(),
            value: color.into(),
            gesture: 7,
        }));
    }
    window.run(Command::Design(Action::Undo));
    assert_eq!(window.lfm(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn handles_icons_menus_and_pages() {
    let dir = temp_dir("icons");
    let mut window = Window::new_project(&dir);
    window.add("TPopupMenu", 200.0, 80.0);
    let find = |w: &Window, name: &str| w.designer().design.find(name).unwrap().clone();
    let icon = find(&window, "PopupMenu1");
    assert_eq!((icon.icon, icon.x, icon.y), (true, 200, 80));

    // Um ícone se move com o mouse e não muda de tamanho
    let (from, to) = (window.at(210.0, 90.0), window.at(250.0, 130.0));
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    window.settle();
    let icon = find(&window, "PopupMenu1");
    assert_eq!((icon.x, icon.y), (240, 120));
    assert!(window.lfm().contains("    Left = 240"));

    add_item(&mut window, "TMenuItem", "PopupMenu1");
    add_item(&mut window, "TMenuItem", "MenuItem1");
    assert_eq!(find(&window, "MenuItem2").parent, "MenuItem1");
    assert!(!find(&window, "MenuItem2").icon);

    window.add("TPageControl", 16.0, 16.0);
    window.set("PopupMenu", "PopupMenu1");
    assert!(window.lfm().contains("PopupMenu = PopupMenu1"));
    add_item(&mut window, "TTabSheet", "PageControl1");
    add_item(&mut window, "TTabSheet", "PageControl1");
    add_item(&mut window, "TEdit", "TabSheet2");
    assert!(find(&window, "Edit1").shown);
    // A primeira aba
    let tab = window.at(26.0, 26.0);
    window.click(tab);
    assert!(find(&window, "TabSheet1").shown && !find(&window, "Edit1").shown);
    assert!(window.lfm().contains("ActivePage = TabSheet1"));

    // O que está dentro sai junto, do formulário e do código
    window.run(Command::Design(Action::Delete("PageControl1".into())));
    window.run(Command::Design(Action::Delete("PopupMenu1".into())));
    assert!(window.designer().design.components.is_empty());
    let code = window.code();
    assert!(!code.contains("TabSheet") && !code.contains("MenuItem"), "{code}");
    std::fs::remove_dir_all(dir).unwrap();
}

fn select(window: &mut Window, names: &str) {
    window.run(Command::Design(Action::Select(names.into())));
    assert_eq!(window.designer().design.selected_names(), names);
}

/// Um clique com Ctrl.
fn ctrl_click(window: &mut Window, pos: Pos2) {
    window.frame(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        window.frame(vec![
            Event::Key {
                key: Key::F24,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::COMMAND,
            },
        ]);
    }
    window.settle();
}

fn drag(window: &mut Window, from: Pos2, to: Pos2) {
    window.time += 5.0;
    window.button(from, true);
    window.frame(vec![Event::PointerMoved(from + (to - from) / 2.0)]);
    window.settle();
    window.frame(vec![Event::PointerMoved(to)]);
    window.button(to, false);
    window.settle();
}

#[test]
fn selects_and_changes_many() {
    let dir = temp_dir("many");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 40.0);
    window.add("TButton", 160.0, 80.0);
    window.add("TEdit", 40.0, 200.0);
    let names = |w: &Window| w.designer().design.selected_names();

    // O retângulo pega os dois botões
    let (from, to) = (window.at(20.0, 20.0), window.at(250.0, 130.0));
    drag(&mut window, from, to);
    assert_eq!(names(&window), "Button1,Button2");
    // Arrastar um leva os dois, em um passo só
    let before = window.lfm();
    let (from, to) = (window.at(170.0, 90.0), window.at(186.0, 122.0));
    drag(&mut window, from, to);
    assert_eq!((window.position("Button1"), window.position("Button2")), ((56, 72), (176, 112)));
    assert_eq!(names(&window), "Button1,Button2");
    window.run(Command::Design(Action::Undo));
    assert_eq!((window.lfm(), names(&window)), (before, "Button1,Button2".into()));
    window.key(Key::ArrowRight);
    assert_eq!((window.position("Button1"), window.position("Button2")), ((41, 40), (161, 80)));

    // Uma propriedade em todos; o que é diferente vem vazio
    assert_eq!((value(&window, "Caption"), value(&window, "Width")), (String::new(), "75".into()));
    assert!(window.designer().design.props.iter().all(|p| p.name != "Name"));
    window.run(Command::Design(Action::SetProperty {
        name: names(&window),
        prop: "Caption".into(),
        value: "Igual".into(),
        gesture: 0,
    }));
    assert_eq!(window.lfm().matches("Caption = 'Igual'").count(), 2);
    let edit = window.at(50.0, 210.0);
    window.time += 5.0;
    ctrl_click(&mut window, edit);
    assert_eq!(names(&window), "Button1,Button2,Edit1");
    assert!(window.designer().design.props.iter().any(|p| p.name == "Font.Color"));
    // Os três chamam o mesmo método
    window.run(Command::Design(Action::LinkEvent {
        name: names(&window),
        prop: "OnClick".into(),
        method: String::new(),
    }));
    assert_eq!(window.lfm().matches("OnClick = Button1Click").count(), 3);
    window.run(Command::ShowForm(true));

    // Soltar sem mover escolhe só aquele
    window.time += 5.0;
    let button = window.at(170.0, 90.0);
    window.click(button);
    assert_eq!(names(&window), "Button2");
    window.key_with(Key::A, Modifiers::COMMAND);
    assert_eq!(names(&window).split(',').count(), 3);
    window.key(Key::Delete);
    assert!(window.designer().design.components.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

/// O texto que foi para a área de transferência.
fn copied(window: &mut Window, event: Event) -> String {
    let output = window.frame_output(vec![event]);
    let copied = output.platform_output.commands.iter().find_map(|c| match c {
        OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    });
    window.settle();
    copied.expect("nada foi copiado")
}

#[test]
fn copies_cuts_and_pastes() {
    let dir = temp_dir("paste");
    let mut window = Window::new_project(&dir);
    window.add("TPopupMenu", 300.0, 200.0);
    add_item(&mut window, "TMenuItem", "PopupMenu1");
    window.add("TPanel", 40.0, 40.0);
    window.set("PopupMenu", "PopupMenu1");
    window.add("TButton", 56.0, 56.0);
    window.run(Command::Design(Action::LinkEvent {
        name: "Button1".into(),
        prop: String::new(),
        method: String::new(),
    }));
    window.run(Command::ShowForm(true));
    window.time += 5.0;
    let panel = window.at(200.0, 50.0);
    window.click(panel);
    assert_eq!(window.designer().design.selected, "Panel1");
    let text = copied(&mut window, Event::Copy);
    window.frame(vec![Event::Paste(text.clone())]);
    window.settle();
    assert_eq!(window.designer().message, "");
    assert_eq!(window.designer().design.selected, "Panel2");
    assert_eq!(window.position("Panel2"), (48, 48));
    assert_eq!(window.designer().design.find("Button2").unwrap().parent, "Panel2");
    assert!(window.code().contains("Panel2: TPanel;") && window.code().contains("Button2: TButton;"));
    let lfm = window.lfm();
    assert_eq!(lfm.matches("OnClick = Button1Click").count(), 2, "{lfm}");
    assert_eq!(lfm.matches("PopupMenu = PopupMenu1").count(), 2);

    // Recortar o menu e colar de volta mantém o nome e os itens
    select(&mut window, "PopupMenu1");
    let menu = copied(&mut window, Event::Cut);
    assert!(window.designer().design.find("MenuItem1").is_none());
    window.run(Command::Design(Action::Paste(menu)));
    assert_eq!(window.designer().design.find("MenuItem1").unwrap().parent, "PopupMenu1");

    window.run(Command::Design(Action::Paste("um texto qualquer".into())));
    assert!(window.designer().message.contains("não tem componentes"));

    // Em outro formulário, o método e o menu não existem
    for name in ["pas", "lfm"] {
        let text = if name == "pas" {
            "unit unit2;\ninterface\nuses Forms;\ntype\n  TForm2 = class(TForm)\n  private\n  end;\nimplementation\n{$R *.lfm}\nend.\n"
        } else {
            "object Form2: TForm2\n  Left = 0\n  Height = 240\n  Top = 0\n  Width = 320\nend\n"
        };
        std::fs::write(dir.join(format!("unit2.{name}")), text).unwrap();
    }
    window.run(Command::Open(dir.join("unit2.lfm")));
    window.run(Command::Design(Action::Paste(text)));
    assert_eq!(window.designer().message, "");
    assert_eq!(window.designer().design.selected, "Panel1");
    let lfm = window.lfm();
    assert!(!lfm.contains("OnClick") && !lfm.contains("PopupMenu"), "{lfm}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn edits_the_menu_on_the_form() {
    let dir = temp_dir("menu");
    let mut window = Window::new_project(&dir);
    window.add("TMainMenu", 300.0, 200.0);
    assert_eq!(window.designer().design.menu, "MainMenu1");
    let new_item = |window: &mut Window, x: f32, y: f32| {
        window.time += 5.0;
        let pos = window.at(x, y);
        window.click(pos);
    };
    // "Novo item", na barra e no menu aberto
    new_item(&mut window, 20.0, -10.0);
    assert_eq!(window.designer().design.selected, "MenuItem1");
    window.set("Caption", "&Arquivo");
    new_item(&mut window, 20.0, 10.0);
    assert_eq!(window.designer().design.find("MenuItem2").unwrap().parent, "MenuItem1");
    window.set("Caption", "Sair");
    assert_eq!(value(&window, "ShortCut"), "");
    window.set("ShortCut", "Ctrl+Q");
    new_item(&mut window, 20.0, 32.0);
    let order = |w: &Window| -> Vec<String> {
        w.designer().design.menu_items("MenuItem1").iter().map(|i| i.name.clone()).collect()
    };
    assert_eq!(order(&window), ["MenuItem2", "MenuItem3"]);
    window.run(Command::Design(Action::Reorder { name: "MenuItem3".into(), step: "up" }));
    assert_eq!(order(&window), ["MenuItem3", "MenuItem2"]);
    let lfm = window.lfm();
    assert!(lfm.find("MenuItem3").unwrap() < lfm.find("MenuItem2").unwrap(), "{lfm}");
    // As setas não movem um item, e dois cliques criam o evento
    window.key(Key::ArrowDown);
    assert_eq!(window.designer().message, "");
    let exit = window.at(20.0, 32.0);
    window.double_click(exit);
    let selected = &window.designer().design.selected;
    let code = window.code();
    let created = code.contains("procedure TForm1.MenuItem2Click(Sender: TObject);");
    assert!(created, "{selected} {:?} {} {code}", window.designer().message, window.lfm());
    std::fs::remove_dir_all(dir).unwrap();
}

fn edit_item(window: &mut Window, prop: &str, step: &'static str, index: usize) {
    let name = window.designer().design.selected.clone();
    window.run(Command::Design(Action::EditItem { name, prop: prop.into(), step, index }));
    assert_eq!(window.designer().message, "");
}

#[test]
fn edits_lists_columns_and_trees() {
    let dir = temp_dir("lists");
    let mut window = Window::new_project(&dir);
    window.add("TListView", 16.0, 16.0);
    window.set("ViewStyle", "vsReport");
    edit_item(&mut window, "Columns", "add", 0);
    edit_item(&mut window, "Columns", "add", 0);
    window.set("Columns.0.Caption", "Nome");
    window.set("Columns.1.Caption", "Preço");
    window.set("Columns.1.Width", "120");
    assert_eq!((value(&window, "Columns"), value(&window, "Columns.0")), ("2".into(), "Nome".into()));
    edit_item(&mut window, "Columns", "up", 1);
    assert_eq!(value(&window, "Columns.0.Caption"), "Preço");
    edit_item(&mut window, "Columns", "delete", 1);
    assert_eq!(value(&window, "Columns"), "1");
    window.set("Items", "Café\t10\nPão\t2");
    assert_eq!(value(&window, "Items"), "Café\t10\nPão\t2\n");
    window.set("Columns.9.Caption", "x");
    assert!(window.designer().message.contains("Columns.9"));

    window.add("TTreeView", 300.0, 16.0);
    window.set("Items", "Raiz\n\tFilho ação\n\t\tNeto\nOutra\n\t\t\tMuito fundo");
    let tree = "Raiz\n\tFilho ação\n\t\tNeto\nOutra\n\tMuito fundo\n";
    assert_eq!(value(&window, "Items"), tree);

    // O que foi gravado volta igual
    window.run(Command::Save { overwrite: false });
    window.run(Command::Close(0));
    window.run(Command::Open(dir.join("unit1.lfm")));
    select(&mut window, "TreeView1");
    assert_eq!(value(&window, "Items"), tree);
    select(&mut window, "ListView1");
    assert_eq!(value(&window, "Items"), "Café\t10\nPão\t2\n");
    assert_eq!(value(&window, "Columns.0.Width"), "120");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn changes_what_is_in_front() {
    let dir = temp_dir("front");
    let mut window = Window::new_project(&dir);
    window.add("TPanel", 40.0, 40.0);
    select(&mut window, "");
    window.run(Command::Design(Action::Add {
        class: "TPanel".into(),
        parent: String::new(),
        left: 60,
        top: 50,
    }));
    let at = |w: &Window| w.designer().design.component_at(100, 70).unwrap().name.clone();
    assert_eq!(at(&window), "Panel2");
    window.run(Command::Design(Action::Reorder { name: "Panel1".into(), step: "last" }));
    assert_eq!(at(&window), "Panel1");
    window.run(Command::Design(Action::Undo));
    assert_eq!(at(&window), "Panel2");
    std::fs::remove_dir_all(dir).unwrap();
}
