//! O designer, na janela inteira.

mod common;

use std::process::Command as Process;
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::{self, Event, Key, Modifiers, OutputCommand, PointerButton, Pos2, Shape, vec2};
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
fn resizes_many_together() {
    let dir = temp_dir("resize many");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 40.0);
    window.add("TEdit", 160.0, 120.0);
    window.add("TTimer", 300.0, 40.0);
    window.run(Command::Design(Action::Select("Edit1,Button1,Timer1".into())));
    window.settle();
    let size = |w: &Window, name: &str| {
        let c = w.designer().design.find(name).unwrap();
        [c.left, c.top, c.width, c.height]
    };
    let (button, edit) = (size(&window, "Button1"), size(&window, "Edit1"));
    let before = window.lfm();
    // Puxa o lado direito do botão, que não é o primeiro da seleção
    let grip = |r: [i32; 4], x: i32, y: i32| (r[0] as f32 + (r[2] * x / 2) as f32, r[1] as f32 + (r[3] * y / 2) as f32);
    let (x, y) = grip(button, 2, 1);
    let (from, to) = (window.at(x, y), window.at(x + 45.0, y));
    drag(&mut window, from, to);
    let new = size(&window, "Button1");
    let grown = new[2] - button[2];
    assert!((40..=50).contains(&grown), "{grown}");
    assert_eq!(new, [button[0], button[1], button[2] + grown, button[3]]);
    assert_eq!(size(&window, "Edit1"), [edit[0], edit[1], edit[2] + grown, edit[3]]);
    assert_eq!(window.designer().design.selected_names(), "Edit1,Button1,Timer1");
    window.run(Command::Design(Action::Undo));
    window.settle();
    assert_eq!(window.lfm(), before, "um passo só");
    // O canto de cima, à esquerda: o lado oposto de cada um não sai do lugar
    let (x, y) = grip(edit, 0, 0);
    let (from, to) = (window.at(x, y), window.at(x - 16.0, y - 8.0));
    drag(&mut window, from, to);
    let (b, e) = (size(&window, "Button1"), size(&window, "Edit1"));
    assert!(e[0] < edit[0] && e[1] < edit[1]);
    for (new, old) in [(b, button), (e, edit)] {
        assert_eq!((new[0] + new[2], new[0] - old[0]), (old[0] + old[2], e[0] - edit[0]));
    }
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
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

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowExW(parent: isize, after: isize, class: *const u16, title: *const u16) -> isize;
    fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
    fn IsWindowVisible(window: isize) -> i32;
    fn GetWindow(window: isize, command: u32) -> isize;
    fn GetWindowLongW(window: isize, index: i32) -> i32;
}

/// As janelas de um processo: (aparece na barra de tarefas, visível).
fn windows_of(process: u32) -> Vec<(bool, bool)> {
    const GW_OWNER: u32 = 4;
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOOLWINDOW: i32 = 0x80;
    const WS_EX_APPWINDOW: i32 = 0x40000;
    let mut found = Vec::new();
    let mut window = 0;
    loop {
        // SAFETY: só consulta janelas; o único ponteiro é o de uma variável local
        unsafe {
            window = FindWindowExW(0, window, std::ptr::null(), std::ptr::null());
            if window == 0 {
                return found;
            }
            let mut owner = 0;
            GetWindowThreadProcessId(window, &mut owner);
            if owner == process {
                let visible = IsWindowVisible(window) != 0;
                let style = GetWindowLongW(window, GWL_EXSTYLE);
                let alone = GetWindow(window, GW_OWNER) == 0 && style & WS_EX_TOOLWINDOW == 0;
                found.push((visible && (alone || style & WS_EX_APPWINDOW != 0), visible));
            }
        }
    }
}

/// O processo de design não pode parecer outro programa aberto.
#[test]
fn host_stays_out_of_the_taskbar() {
    use std::process::{Command, Stdio};
    let lazarus = pascraft::controller::pascraft_lazarus::lazarus_dir();
    let exe = pascraft::controller::pascraft_host_build::build_host(&lazarus, &[]).unwrap();
    let mut host =
        Command::new(exe).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
    // A janela do formulário, fora da tela, é a última a abrir
    let start = std::time::Instant::now();
    let mut windows = Vec::new();
    while start.elapsed() < std::time::Duration::from_secs(10) {
        windows = windows_of(host.id());
        if windows.iter().any(|(taskbar, visible)| *visible && !taskbar) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    host.kill().unwrap();
    host.wait().unwrap();
    assert!(windows.iter().any(|(_, visible)| *visible), "o host não abriu: {windows:?}");
    assert!(windows.iter().all(|(taskbar, _)| !taskbar), "{windows:?}");
}

/// O meio de um texto que está na tela.
fn text_at(window: &mut Window, text: &str) -> Pos2 {
    let output = window.frame_output(vec![]);
    let found = output.shapes.iter().find_map(|s| match &s.shape {
        Shape::Text(shape) if shape.galley.text() == text => Some(shape.visual_bounding_rect()),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("{text} não está na tela")).center()
}

#[test]
fn the_inspector_keeps_its_width() {
    let dir = temp_dir("inspector-width");
    let mut window = Window::new_project(&dir);
    // Botão, imagem, itens e cores: cada tipo de linha do Inspetor
    for (class, x) in [("TButton", 40.0), ("TImage", 140.0), ("TListView", 240.0)] {
        window.add(class, x, 48.0);
        for tab in ["Eventos", "Propriedades"] {
            let width = window.at(0.0, 0.0).x;
            let tab_at = text_at(&mut window, tab);
            window.click(tab_at);
            for _ in 0..40 {
                window.frame(vec![]);
            }
            assert_eq!(window.at(0.0, 0.0).x, width, "{class}: a aba {tab} mudou a largura");
        }
    }
}

/// O texto que está na altura `y`.
fn text_at_row(window: &mut Window, text: &str, y: f32) -> Pos2 {
    let output = window.frame_output(vec![]);
    let found = output.shapes.iter().find_map(|s| match &s.shape {
        Shape::Text(shape) if shape.galley.text() == text => {
            Some(shape.visual_bounding_rect().center()).filter(|at| (at.y - y).abs() < 10.0)
        }
        _ => None,
    });
    found.unwrap_or_else(|| panic!("{text} não está nessa linha"))
}

#[test]
fn chooses_a_color_by_name() {
    let dir = temp_dir("inspector-colors");
    let mut window = Window::new_project(&dir);
    window.add("TLabel", 40.0, 48.0);
    let colors = window.designer().colors.clone();
    let hex = |name: &str| colors.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("sem {name}")).color.clone();
    assert_eq!((colors[0].name.as_str(), hex("clNone").as_str()), ("clDefault", ""));
    assert_eq!((hex("clRed"), hex("clNavy")), ("0000FF".into(), "800000".into()));
    assert_eq!(hex("clBtnFace").len(), 6, "as do Windows também têm uma cor");

    // A seta fica na mesma linha do valor, na beirada direita
    let arrow = |window: &mut Window| {
        let value = value(window, "Color");
        // Só o que está à vista é desenhado
        for _ in 0..20 {
            if window.find_text(&value).is_some_and(|at| at.y < 600.0) {
                break;
            }
            window.wheel(eframe::egui::pos2(150.0, 550.0), Event::MouseWheel {
                source: eframe::egui::MouseWheelSource::Wheel,
                unit: eframe::egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -60.0),
                phase: eframe::egui::TouchPhase::Move,
                modifiers: Default::default(),
            });
            for _ in 0..15 {
                window.frame(vec![]);
            }
        }
        let at = window.find_text(&value).expect("a linha de Color");
        let right = text_at_row(window, "▼", at.y);
        window.click(right);
        window.settle();
    };
    arrow(&mut window);
    let red = text_at(&mut window, "clRed");
    let squares = window.frame_output(vec![]).shapes;
    let painted = squares.iter().any(|s| match &s.shape {
        Shape::Rect(r) => r.fill == eframe::egui::Color32::RED && r.rect.y_range().contains(red.y),
        _ => false,
    });
    assert!(painted, "o quadrado da cor fica na linha dela");
    window.click(red);
    window.settle();
    assert_eq!(value(&window, "Color"), "clRed");
    assert!(window.lfm().contains("Color = clRed"), "{}", window.lfm());
    assert_eq!(window.find_text("clMaroon"), None, "a lista fechou");

    // Uma do fim da lista: ao abrir de novo, ela está à vista
    window.set("Color", "clInfoBk");
    window.settle();
    arrow(&mut window);
    assert!(window.find_text("clInfoText").is_some());
    assert_eq!(window.find_text("clMaroon"), None, "o começo ficou para cima");
}

#[test]
fn the_scroll_bar_does_not_cover_the_event_button() {
    let dir = temp_dir("inspector-scroll");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    let tab = text_at(&mut window, "Eventos");
    window.click(tab);
    // A beirada direita do botão, onde a barra de rolagem engrossa com o mouse por perto
    let button = text_at(&mut window, "...") + vec2(9.0, 0.0);
    for _ in 0..10 {
        window.frame(vec![Event::PointerMoved(button)]);
    }
    window.click(button);
    assert!(window.code().contains("procedure TForm1.Button1"), "{}", window.code());
}

#[test]
fn edits_an_inherited_form() {
    let dir = temp_dir("herdado");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    window.add("TEdit", 40.0, 100.0);
    window.add("TPanel", 200.0, 100.0);
    let link = |name: &str, method: &str| {
        Command::Design(Action::LinkEvent {
            name: name.into(),
            prop: "OnClick".into(),
            method: method.into(),
        })
    };
    window.run(link("Button1", "Button1Click"));
    window.type_text("Tag := 1;");
    window.run(link("Panel1", "Panel1Click"));
    window.type_text("Tag := 2;");
    window.run(Command::SaveAll { overwrite: false });
    assert!(window.lfm().contains("OnClick = Panel1Click"), "{}", window.code());
    let folder = window.document().path.parent().unwrap().to_owned();

    // A unit do filho é .pp, como as do próprio Free Pascal. Ele desliga um evento do pai
    let child = "inherited Form2: TForm2\n  Caption = 'Filho'\n  inherited Button1: TButton\n    \
                 Caption = 'Outro'\n  end\n  inherited Panel1: TPanel\n    OnClick = nil\n  end\nend\n";
    let unit = "unit Unit2;\n\n{$mode objfpc}{$H+}\n\ninterface\n\nuses\n  Classes, Unit1;\n\ntype\n  \
                TForm2 = class(TForm1)\n  private\n  public\n  end;\n\nvar\n  Form2: TForm2;\n\n\
                implementation\n\n{$R *.lfm}\n\nend.\n";
    std::fs::write(folder.join("unit2.lfm"), child).unwrap();
    std::fs::write(folder.join("unit2.pp"), unit).unwrap();
    window.run(Command::Open(folder.join("unit2.lfm")));
    assert_eq!(window.designer().load_error, None);
    assert!(window.document().path.ends_with("unit2.pp"));
    assert_eq!(window.position("Button1"), (40, 48));
    assert!(window.designer().design.find("Edit1").unwrap().inherited);
    assert!(!window.designer().form(window.document().id).unwrap().modified);

    // Só a diferença é gravada
    let lfm = window.lfm();
    assert!(lfm.starts_with("inherited Form2: TForm2"), "{lfm}");
    assert!(lfm.contains("Caption = 'Outro'") && !lfm.contains("Button1Click"), "{lfm}");
    assert!(lfm.contains("OnClick = nil") && !lfm.contains("TabOrder"), "{lfm}");
    select(&mut window, "Button1");
    window.set("Left", "60");
    assert!(window.lfm().contains("Left = 60"), "{}", window.lfm());
    window.set("Left", "40");
    assert_eq!(window.lfm(), lfm, "igual ao pai de novo, some do filho");

    // O que é do pai não sai nem muda de nome aqui
    window.run(Command::Design(Action::Delete("Button1".into())));
    assert!(window.designer().message.contains("formulário de origem"));
    select(&mut window, "Button1");
    window.set("Name", "Botao");
    assert!(window.designer().design.find("Button1").is_some());

    // Um componente novo entra só na classe do filho, e o desfazer continua herdado
    window.add("TCheckBox", 40.0, 200.0);
    assert!(window.lfm().contains("object CheckBox1: TCheckBox"), "{}", window.lfm());
    let code = window.code();
    assert!(code.contains("CheckBox1: TCheckBox;") && !code.contains("Button1"), "{code}");
    window.run(Command::Design(Action::Undo));
    assert_eq!(window.lfm(), lfm);

    // O pai muda na tela, sem gravar: o filho acompanha
    window.run(Command::Open(folder.join("unit1.pas")));
    window.run(Command::ShowForm(true));
    select(&mut window, "Edit1");
    window.set("Left", "72");
    window.run(Command::Open(folder.join("unit2.pp")));
    window.run(Command::ShowForm(true));
    assert_eq!(window.position("Edit1").0, 72);
    assert_eq!(window.lfm(), lfm);

    // Sem o pai, avisa e não mexe em nada
    std::fs::write(folder.join("unit3.lfm"), child.replace("Form2", "Form3")).unwrap();
    let lost = unit.replace("Form2", "Form3").replace("Unit2", "Unit3").replace("TForm1", "TSumiu");
    std::fs::write(folder.join("unit3.pas"), lost).unwrap();
    window.run(Command::Open(folder.join("unit3.lfm")));
    let error = window.designer().load_error.clone().unwrap_or_default();
    assert!(error.contains("TSumiu"), "{error}");
}

#[test]
fn creates_units_and_forms_in_the_project() {
    let dir = temp_dir("novo-form");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);

    // Unit simples
    let unit = window.view.workspace.suggest_unit(false);
    assert_eq!(unit.unit, "Unit2");
    window.run(Command::NewUnit(unit));
    assert!(window.document().path.ends_with("unit2.pas") && !window.document().show_form);

    // Formulário novo, com o programa aberto e mudado: o que não foi salvo continua lá
    window.run(Command::Open(dir.join("demo.lpr")));
    assert_eq!(window.view.workspace.documents.len(), 3, "abrir o programa não fecha os outros");
    window.run(Command::GoTo { file: dir.join("demo.lpr"), line: 1, column: 1 });
    window.type_text("// meu\n");
    assert!(window.code().starts_with("// meu\n"), "{}", window.code());
    let mut form = window.view.workspace.suggest_unit(true);
    assert_eq!((form.unit.as_str(), form.form.as_ref().unwrap().name.as_str()), ("Unit3", "Form3"));
    form.unit = "UClientes".into();
    form.form.as_mut().unwrap().name = "FormClientes".into();
    window.run(Command::NewUnit(form.clone()));
    assert!(window.document().show_form);
    let disk = std::fs::read_to_string(dir.join("demo.lpr")).unwrap();
    assert!(!disk.contains("meu"), "o que não foi salvo não é gravado sem pedir");
    assert_eq!(window.designer().load_error, None);
    assert!(window.view.workspace.check_new_unit(&form).is_err(), "não cria duas vezes");
    window.add("TEdit", 20.0, 20.0);

    // Herdado do primeiro, que ainda nem foi salvo
    let mut child = window.view.workspace.suggest_unit(true);
    let origins = window.view.workspace.form_origins();
    let classes: Vec<_> = origins.iter().map(|o| o.class.as_str()).collect();
    assert_eq!(classes, ["TForm1", "TFormClientes"]);
    child.form.as_mut().unwrap().origin = Some(origins[0].clone());
    window.run(Command::NewUnit(child));
    assert_eq!(window.designer().load_error, None);
    assert!(window.designer().design.find("Button1").unwrap().inherited);
    assert!(window.code().contains("= class(TForm1)"), "{}", window.code());

    window.run(Command::Open(dir.join("demo.lpr")));
    let program = window.code();
    assert!(program.contains("// meu") && program.contains("Unit1, Unit2, UClientes, Unit3;"), "{program}");
    assert_eq!(program.matches("CreateForm").count(), 3, "{program}");

    // Tudo compila, e o projeto reaberto tem as mesmas units
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().any(|m| m.text.starts_with("Compilado em")), "{messages:?}");
    let units = window.view.workspace.project.as_ref().unwrap().units.clone();
    window.run(Command::Open(dir.join("demo.lpi")));
    assert_eq!(window.view.workspace.project.as_ref().unwrap().units, units);
    assert_eq!(units.len(), 5);
}

#[test]
fn the_new_form_window_creates_it() {
    let dir = temp_dir("janela-novo");
    let mut window = Window::new_project(&dir);
    let modifiers = Modifiers { ctrl: true, command: true, alt: true, ..Default::default() };
    window.key_with(Key::N, modifiers);
    window.frame(Vec::new());
    assert_eq!(window.view.new_unit.draft.as_ref().unwrap().unit, "Unit2");
    window.key(Key::Enter);
    window.settle();
    assert!(window.view.new_unit.draft.is_none());
    assert!(window.document().path.ends_with("unit2.pas") && window.document().show_form);
}

#[test]
fn dragging_lines_up_with_the_neighbours() {
    let mut window = Window::new_project(&temp_dir("guias"));
    window.add("TButton", 40.0, 40.0);
    window.set("Left", "43");
    window.add("TEdit", 160.0, 120.0);
    let (from, to) = (window.at(170.0, 130.0), window.at(55.0, 130.0));
    window.button(from, true);
    for step in 1..=10 {
        window.frame(vec![Event::PointerMoved(from.lerp(to, step as f32 / 10.0))]);
        window.settle();
    }
    // A guia vai do botão até o campo, e as réguas marcam o mouse
    let lines = |window: &mut Window| -> Vec<[Pos2; 2]> {
        let shapes = window.frame_output(vec![Event::PointerMoved(to)]).shapes;
        let line = |shape: egui::epaint::ClippedShape| match shape.shape {
            Shape::LineSegment { points, .. } => Some(points),
            _ => None,
        };
        shapes.into_iter().filter_map(line).collect()
    };
    let form = window.at(0.0, 0.0);
    let guide = |[a, b]: &[Pos2; 2]| {
        a.x == form.x + 43.0 && b.x == a.x && a.y == form.y + 40.0 && b.y > form.y + 120.0
    };
    let drawn = lines(&mut window);
    assert!(drawn.iter().any(guide), "{drawn:?}");
    assert!(drawn.iter().any(|[a, b]| a.x == to.x && b.x == to.x && b.y < form.y), "régua de cima");
    assert!(drawn.iter().any(|[a, b]| a.y == to.y && b.y == to.y && b.x < form.x), "régua do lado");
    window.button(to, false);
    window.settle();
    assert!(!lines(&mut window).iter().any(guide), "some ao soltar");
    // Na grade seria 48 ou 40
    assert_eq!(window.position("Edit1"), (43, 120));
}

/// Com um componente escolhido na paleta, os que não são visuais continuam no formulário.
#[test]
fn icons_stay_while_a_component_is_chosen() {
    let dir = temp_dir("icones a vista");
    let mut window = Window::new_project(&dir);
    window.add("TMainMenu", 304.0, 200.0);
    let menu = window.designer().design.find("MainMenu1").unwrap();
    let place = egui::Rect::from_min_size(
        window.at(menu.x as f32, menu.y as f32),
        vec2(menu.width as f32, menu.height as f32),
    );
    let drawn = |window: &mut Window| {
        let shapes = window.frame_output(vec![]).shapes;
        shapes.iter().filter(|s| matches!(&s.shape, Shape::Rect(r) if r.rect == place)).count()
    };
    let before = drawn(&mut window);
    assert!(before > 0, "o ícone não foi achado");
    window.view.choose_tool("TButton");
    assert_eq!(drawn(&mut window), before, "o ícone sumiu");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O FPC não lê o .lfm: sem este aviso, o programa compila e só falha ao usar o campo.
#[test]
fn a_field_without_its_component_does_not_compile() {
    use pascraft::model::pascraft_messages::Severity;
    let dir = temp_dir("campo sem componente");
    let mut window = Window::new_project(&dir);
    window.add("TEdit", 40.0, 40.0);
    // Desfazer no formulário e depois no código deixa só o código com o nome novo
    window.set("Name", "edt1");
    window.settle();
    window.run(Command::Design(Action::Undo));
    window.settle();
    window.run(Command::ShowForm(false));
    let index = window.view.workspace.active.unwrap();
    window.view.workspace.documents[index].buffer.undo();
    assert!(window.code().contains("edt1: TEdit;") && window.lfm().contains("object Edit1: TEdit"));
    let text = window.code().replace("implementation\n", "implementation\n\nprocedure Usa;\nbegin\n  Form1.edt1.Clear;\nend;\n");
    let buffer = &mut window.view.workspace.documents[index].buffer;
    buffer.select_all();
    buffer.insert(&text);

    window.run(Command::Compile);
    window.settle();
    let errors = |window: &Window| {
        let list = window.view.workspace.messages.iter().filter(|m| m.severity == Severity::Error);
        list.map(|m| m.text.clone()).collect::<Vec<_>>()
    };
    let list = errors(&window);
    assert!(list[0].starts_with("edt1 não está no formulário") && list[0].contains("Lá existe Edit1"), "{list:?}");
    let line = window.code().lines().position(|l| l.contains("edt1: TEdit;")).unwrap() + 1;
    let start = Instant::now();
    while !window.document().problems.iter().any(|p| p.line == line && p.severity == Severity::Error) {
        assert!(start.elapsed() < Duration::from_secs(30), "o editor não mostra o erro");
        std::thread::sleep(Duration::from_millis(5));
        window.frame(vec![]);
    }

    // O botão ao lado do erro iguala os nomes, sem mexer no código
    window.view.workspace.status.clear();
    let code = window.code();
    let button = window.find_text("Chamar Edit1 de edt1").expect("sem botão ao lado do erro");
    window.click(button);
    window.settle();
    assert!(window.lfm().contains("object edt1: TEdit"), "{}", window.lfm());
    assert_eq!(window.code(), code);
    let start = Instant::now();
    while window.view.workspace.is_checking() || !window.document().problems.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(30), "{:?}", window.document().problems);
        std::thread::sleep(Duration::from_millis(5));
        window.frame(vec![]);
    }
    window.run(Command::Compile);
    window.settle();
    assert_eq!(errors(&window), Vec::<String>::new());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Como no Delphi: Button1Click passa a ser btn1Click, no código e no formulário.
#[test]
fn renaming_a_component_renames_its_events() {
    use pascraft::model::pascraft_messages::Severity;
    let dir = temp_dir("nome dos eventos");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 40.0);
    let link = Action::LinkEvent { name: "Button1".into(), prop: "OnClick".into(), method: String::new() };
    window.run(Command::Design(link));
    window.settle();
    let index = window.view.workspace.active.unwrap();
    let old = window.code().replace("begin\n\nend;", "begin\n  Button1.Caption := 'Button1';\nend;");
    let old = old.replace("begin\n  \nend;", "begin\n  Button1.Caption := 'Button1';\nend;");
    assert!(old.contains("Button1.Caption") && old.contains("TForm1.Button1Click"), "{old}");
    let buffer = &mut window.view.workspace.documents[index].buffer;
    buffer.select_all();
    buffer.insert(&old);
    window.run(Command::ShowForm(true));
    window.settle();

    let select = |window: &mut Window, name: &str| {
        window.run(Command::Design(Action::Select(name.into())));
        window.settle();
    };
    select(&mut window, "Button1");
    window.set("Name", "btn1");
    window.settle();
    let new = old.replace("Button1", "btn1").replace("'btn1'", "'Button1'");
    assert_eq!(window.code(), new);
    let lfm = window.lfm();
    assert!(lfm.contains("object btn1: TButton") && lfm.contains("OnClick = btn1Click"), "{lfm}");

    // Desfazer e refazer levam os dois juntos
    window.run(Command::Design(Action::Undo));
    window.settle();
    assert_eq!(window.code(), old);
    assert!(window.lfm().contains("OnClick = Button1Click"));
    window.run(Command::Design(Action::Redo));
    window.settle();
    assert_eq!(window.code(), new);

    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().all(|m| m.severity != Severity::Error), "{messages:?}");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Um componente sem lugar na tela mostra o nome embaixo do ícone, se a pessoa quiser.
#[test]
fn icons_show_their_names() {
    let dir = temp_dir("nomes dos ícones");
    let mut window = Window::new_project(&dir);
    window.add("TTimer", 40.0, 40.0);
    let below = |window: &mut Window| {
        let area = egui::Rect::from_min_max(window.at(20.0, 68.0), window.at(90.0, 95.0));
        let shapes = window.frame_output(vec![]).shapes;
        shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t)
            if t.galley.text() == "Timer1" && area.contains(t.pos)))
    };
    assert!(below(&mut window));
    // Pelo botão direito no formulário
    for shown in [false, true] {
        let empty = window.at(200.0, 150.0);
        window.right_click(empty);
        let item = window.find_text("Nomes embaixo dos ícones do formulário").expect("o menu não tem a opção");
        window.click(item);
        window.key(egui::Key::Escape);
        assert_eq!(window.view.workspace.options.options.icon_names, shown);
        assert_eq!(below(&mut window), shown);
    }
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
