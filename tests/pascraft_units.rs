//! Adicionar, remover e renomear o que o projeto já tem.

mod common;

use std::fs;
use std::path::Path;

use common::{Window, temp_dir};
use eframe::egui::{Event, Key, Modifiers};
use pascraft::model::pascraft_project::ProjectKind;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_project::{NewForm, NewUnit};

fn compiles(window: &mut Window) {
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().any(|m| m.text.starts_with("Compilado em")), "{messages:?}");
}

fn status(window: &Window) -> &str {
    &window.view.workspace.status
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap()
}

fn units(window: &Window) -> usize {
    window.view.workspace.project.as_ref().unwrap().units.len()
}

#[test]
fn renames_a_form_everywhere() {
    let dir = temp_dir("renomear");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    let mut child = window.view.workspace.suggest_unit(true);
    child.form.as_mut().unwrap().origin =
        Some(window.view.workspace.form_origins()[0].clone());
    window.run(Command::NewUnit(child));
    // Uma unit fechada que usa o formulário, e uma que só tem uma palavra igual
    let tool = "unit tools;\n\ninterface\n\nuses unit1;\n\nprocedure Go;\n\nimplementation\n\n\
                procedure Go;\nbegin\n  // Form1 aqui\n  Unit1.Form1.Caption := 'Form1';\n  \
                TForm1(Form1).Show;\nend;\n\nend.\n";
    let alone = "unit alone;\n\ninterface\n\nvar\n  Form1: Integer;\n\nimplementation\n\nend.\n";
    fs::write(dir.join("tools.pas"), tool).unwrap();
    fs::write(dir.join("alone.pas"), alone).unwrap();
    window.run(Command::AddUnits(vec![dir.join("tools.pas"), dir.join("alone.pas")]));
    assert_eq!(units(&window), 5, "{}", status(&window));
    for _ in 0..2 {
        let last = window.view.workspace.documents.len() - 1;
        window.run(Command::Close(last));
    }

    // Nomes que não servem não mudam nada
    let unit = dir.join("unit1.pas");
    let before = read(dir.join("demo.lpr"));
    let check = |window: &Window, name: &str| window.view.workspace.check_rename(&unit, name);
    for name in ["Form2", "Button1", "Unit1", "begin", "1a", "", "Go"] {
        assert!(check(&window, name).is_err(), "{name}");
    }
    window.run(Command::RenameForm { unit: unit.clone(), name: "Go".into() });
    assert!(status(&window).contains("já é usado em tools.pas"), "{}", status(&window));
    assert_eq!(read(dir.join("demo.lpr")), before);

    // O herdado continua na tela enquanto o nome da origem muda
    assert!(window.document().path.ends_with("unit2.pas") && window.document().show_form);
    window.run(Command::RenameForm { unit: unit.clone(), name: "FormMain".into() });
    assert!(status(&window).starts_with("Form1 agora é FormMain."), "{}", status(&window));
    assert_eq!(window.designer().load_error, None);
    assert!(window.designer().design.find("Button1").unwrap().inherited);
    assert!(window.code().contains("class(TFormMain)"));
    assert!(!window.view.workspace.any_modified());

    let lfm = read(dir.join("unit1.lfm"));
    assert!(lfm.starts_with("object FormMain: TFormMain"), "{lfm}");
    assert!(lfm.contains("  Caption = 'FormMain'") && lfm.contains("Button1"), "{lfm}");
    assert!(read(dir.join("demo.lpr")).contains("CreateForm(TFormMain, FormMain)"));
    assert!(read(dir.join("demo.lpi")).contains("<ComponentName Value=\"FormMain\"/>"));
    let tools = read(dir.join("tools.pas"));
    assert!(tools.contains("Unit1.FormMain.Caption := 'Form1'"), "{tools}");
    assert!(tools.contains("// Form1 aqui") && tools.contains("TFormMain(FormMain)"));
    assert_eq!(read(dir.join("alone.pas")), alone);
    compiles(&mut window);

    // O designer continua ligado ao código com o nome novo
    window.run(Command::Open(unit.clone()));
    window.run(Command::ShowForm(true));
    assert_eq!(window.designer().design.form, "FormMain");
    window.add("TEdit", 20.0, 100.0);
    assert!(window.code().contains("Edit1: TEdit;"), "{}", window.code());

    window.run(Command::RenameForm { unit, name: "FormHome".into() });
    assert_eq!(window.designer().design.form, "FormHome", "{}", status(&window));
    assert!(window.code().contains("Edit1: TEdit;"));
    compiles(&mut window);
}

#[test]
fn renames_the_file_in_the_menu_and_the_form_in_the_inspector() {
    let dir = temp_dir("janela-renomear");
    let mut window = Window::new_project(&dir);

    // Botão direito na lista do projeto
    let row = window.find_text("unit1.pas").unwrap();
    window.right_click(row);
    assert!(window.find_text("Remover do projeto...").is_some());
    let item = window.find_text("Renomear arquivo...").unwrap();
    window.click(item);
    window.view.rename.draft.as_mut().unwrap().name = "Begin".into();
    window.key(Key::Enter);
    assert!(window.view.rename.draft.is_some(), "um nome que não serve não fecha a janela");
    window.view.rename.draft.as_mut().unwrap().name = "UMain.pas".into();
    window.key(Key::Enter);
    window.settle();
    assert!(window.view.rename.draft.is_none());
    assert_eq!(window.document().name(), "UMain.pas", "{}", status(&window));

    // O programa principal não tem o que renomear nem remover
    let row = window.find_text("demo.lpr").unwrap();
    window.right_click(row);
    assert!(window.find_text("Remover do projeto...").is_none());

    // A propriedade Name do formulário já troca tudo, sem perguntar de novo
    let filter = window.find_text("Filtrar").unwrap();
    window.click(filter);
    window.frame(vec![Event::Text("Name".into())]);
    window.settle();
    let field = window.find_text("Form1").unwrap();
    window.click(field);
    window.key_with(Key::A, Modifiers { ctrl: true, command: true, ..Default::default() });
    window.frame(vec![Event::Text("FormHome".into())]);
    window.key(Key::Enter);
    window.settle();
    assert!(window.view.rename.draft.is_none());
    assert_eq!(window.designer().design.form, "FormHome", "{}", status(&window));
    assert!(window.code().contains("TFormHome = class(TForm)"), "{}", window.code());
}

/// Uma unit com pontos no nome: o arquivo, o programa e o formulário ficam certos, e compila.
#[test]
fn creates_a_form_in_a_unit_with_dots() {
    let dir = temp_dir("unit-com-pontos");
    let mut window = Window::new_project(&dir);
    let new = NewUnit {
        unit: "Teste.View.Main".into(),
        form: Some(NewForm { name: "ViewClientes".into(), origin: None, auto_create: true, module: false }),
    };
    assert_eq!(window.view.workspace.check_new_unit(&new), Ok(()));
    window.run(Command::NewUnit(new.clone()));
    window.settle();
    assert_eq!(status(&window), "");
    assert_eq!(window.document().name(), "Teste.View.Main.pas");
    assert!(dir.join("Teste.View.Main.lfm").is_file());
    assert!(window.view.workspace.check_new_unit(&new).is_err(), "não cria duas vezes");
    let program = fs::read_to_string(dir.join("demo.lpr")).unwrap();
    assert!(program.contains("Teste.View.Main") && program.contains("TViewClientes"), "{program}");

    // O tamanho da letra aparece mesmo sem ninguém ter escolhido um
    let size = window.designer().design.props.iter().find(|p| p.name == "Font.Size").unwrap();
    assert!((8..=12).contains(&size.value.parse::<i32>().unwrap()), "{}", size.value);
    assert!(!window.lfm().contains("Font"), "{}", window.lfm());

    compiles(&mut window);
}

#[test]
fn adds_and_removes_existing_units() {
    let dir = temp_dir("existente");
    let shared = dir.join("comum & útil");
    fs::create_dir_all(&shared).unwrap();
    let new = |unit: &str, form: Option<&str>| NewUnit {
        unit: unit.into(),
        form: form.map(|name| NewForm { name: name.into(), origin: None, auto_create: true, module: false }),
    };
    let helper = new("Helper", None);
    let about = new("About", Some("FormAbout"));
    fs::write(shared.join("helper.pas"), helper.source()).unwrap();
    fs::write(shared.join("about.pas"), about.source()).unwrap();
    fs::write(shared.join("about.lfm"), about.lfm().unwrap()).unwrap();
    fs::write(shared.join("errado.pas"), helper.source()).unwrap();
    fs::write(shared.join("prog.pas"), "program prog;\nbegin\nend.\n").unwrap();

    let app = dir.join("app");
    fs::create_dir_all(&app).unwrap();
    let mut window = Window::new_project(&app);
    let (list, program) = (read(app.join("demo.lpi")), read(app.join("demo.lpr")));
    for wrong in ["errado.pas", "prog.pas", "nada.pas"] {
        window.run(Command::AddUnits(vec![shared.join(wrong)]));
        assert!(status(&window).starts_with(wrong), "{}", status(&window));
    }
    window.run(Command::AddUnits(vec![app.join("unit1.pas")]));
    assert!(status(&window).contains("já está"));
    assert_eq!(read(app.join("demo.lpi")), list, "um erro não muda o projeto");

    window.run(Command::AddUnits(vec![shared.join("helper.pas"), shared.join("about.pas")]));
    assert!(status(&window).contains("cria FormAbout ao iniciar"), "{}", status(&window));
    assert!(window.document().path.ends_with("about.pas") && window.document().show_form);
    assert_eq!(window.designer().load_error, None);
    let text = read(app.join("demo.lpi"));
    assert!(text.contains("comum &amp; útil"), "{text}");
    assert!(read(app.join("demo.lpr")).contains("CreateForm(TFormAbout, FormAbout)"));
    compiles(&mut window);

    // Reaberto, o projeto tem as mesmas units e continua compilando
    window.run(Command::Open(app.join("demo.lpi")));
    assert_eq!(units(&window), 4);
    compiles(&mut window);

    // Sai do projeto com o formulário, e o arquivo fica
    window.run(Command::RemoveUnit(shared.join("about.pas")));
    window.run(Command::RemoveUnit(shared.join("helper.pas")));
    assert_eq!(units(&window), 2, "{}", status(&window));
    assert!(shared.join("about.pas").is_file() && shared.join("about.lfm").is_file());
    assert_eq!(read(app.join("demo.lpr")), program, "o programa volta a ser como era");
    window.run(Command::RemoveUnit(app.join("demo.lpr")));
    assert!(status(&window).contains("principal"));
    compiles(&mut window);

    // Uma unit apagada do disco também pode sair
    fs::remove_file(app.join("unit1.pas")).unwrap();
    window.run(Command::RemoveUnit(app.join("unit1.pas")));
    assert_eq!(units(&window), 1, "{}", status(&window));
}

#[test]
fn renames_the_unit_file_everywhere() {
    let dir = temp_dir("renomear-arquivo");
    let mut window = Window::new_project(&dir);
    window.add("TButton", 40.0, 48.0);
    let mut child = window.view.workspace.suggest_unit(true);
    child.form.as_mut().unwrap().origin = Some(window.view.workspace.form_origins()[0].clone());
    window.run(Command::NewUnit(child));
    let tool = "unit tools;\n\ninterface\n\nuses unit1;\n\nprocedure Go;\n\nimplementation\n\n\
                procedure Go;\nbegin\n  Unit1.Form1.Show; // Unit1\nend;\n\nend.\n";
    fs::write(dir.join("tools.pas"), tool).unwrap();
    window.run(Command::AddUnits(vec![dir.join("tools.pas")]));
    let last = window.view.workspace.documents.len() - 1;
    window.run(Command::Close(last));
    window.run(Command::Open(dir.join("unit1.pas")));
    window.run(Command::ToggleBreakpoint(Some(5)));

    let unit = dir.join("unit1.pas");
    for name in ["Unit2", "Forms", "Button1", "end", "a b", ""] {
        assert!(window.view.workspace.check_unit_name(&unit, name).is_err(), "{name}");
    }
    window.run(Command::RenameUnit { unit: dir.join("demo.lpr"), name: "outro".into() });
    assert!(dir.join("demo.lpr").is_file(), "{}", status(&window));

    window.run(Command::RenameUnit { unit: unit.clone(), name: "UPrincipal".into() });
    assert!(status(&window).starts_with("unit1.pas agora é UPrincipal.pas."), "{}", status(&window));
    assert!(!unit.exists() && !dir.join("unit1.lfm").exists());
    assert!(dir.join("UPrincipal.pas").is_file() && dir.join("UPrincipal.lfm").is_file());
    assert_eq!(window.document().name(), "UPrincipal.pas");
    assert!(window.code().starts_with("unit UPrincipal;"), "{}", window.code());
    assert!(!window.view.workspace.any_modified());
    let breakpoint = &window.view.workspace.breakpoints[0].file;
    assert!(breakpoint.ends_with("UPrincipal.pas"), "{}", breakpoint.display());
    assert!(read(dir.join("demo.lpr")).contains("UPrincipal, Unit2"));
    let list = read(dir.join("demo.lpi"));
    assert!(list.contains("Value=\"UPrincipal.pas\"") && list.contains("<UnitName Value=\"UPrincipal\"/>"));
    let tools = read(dir.join("tools.pas"));
    assert!(tools.contains("uses UPrincipal;") && tools.contains("UPrincipal.Form1.Show; // Unit1"));
    compiles(&mut window);

    // O designer, o herdado e o salvar continuam no arquivo novo
    window.run(Command::ShowForm(true));
    window.add("TEdit", 20.0, 100.0);
    window.run(Command::Save { overwrite: false });
    assert!(read(dir.join("UPrincipal.lfm")).contains("Edit1: TEdit"), "{}", status(&window));
    window.run(Command::Open(dir.join("unit2.pas")));
    window.run(Command::ShowForm(true));
    assert_eq!(window.designer().load_error, None);
    // Trocar só as maiúsculas também vale
    window.run(Command::RenameUnit { unit: dir.join("UPrincipal.pas"), name: "uprincipal".into() });
    assert!(read(dir.join("demo.lpr")).contains("uprincipal, Unit2"), "{}", status(&window));
    compiles(&mut window);
    window.run(Command::Open(dir.join("demo.lpi")));
    assert_eq!(units(&window), 4);
}

#[test]
fn goes_back_to_a_saved_version() {
    let dir = temp_dir("versões");
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::NewProject(dir.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    let first = window.code();
    assert!(!window.lfm().contains("Button1"));
    window.add("TButton", 40.0, 48.0);
    window.run(Command::Save { overwrite: false });
    let code = window.find_text("Código").unwrap();
    window.click(code);
    assert!(!window.document().show_form);
    window.run(Command::GoTo { file: dir.join("unit1.pas"), line: 1, column: 1 });
    window.type_text("// segunda\n");
    window.run(Command::Save { overwrite: false });
    window.type_text("// sem salvar\n");

    let page = window.find_text("Histórico").unwrap();
    window.click(page);
    let versions = &window.view.history.versions;
    assert_eq!(versions.len(), 3, "a original, o botão e o comentário");
    assert_eq!(versions[2].code, first);
    assert!(window.find_text("Voltar a esta versão").is_some());
    window.view.history.selected = 2;
    window.settle();
    let restore = window.find_text("Voltar a esta versão").unwrap();
    window.click(restore);
    assert_eq!(window.code(), first);
    assert!(!window.lfm().contains("Button1"), "{}", window.lfm());
    assert!(window.view.workspace.any_modified(), "só vale depois de salvar");
    assert!(read(dir.join("unit1.pas")).contains("// segunda"));

    // O que ainda não tinha sido salvo não se perdeu
    let page = window.find_text("Histórico").unwrap();
    window.click(page);
    assert!(window.view.history.versions[0].code.contains("// sem salvar"));
    let form = window.find_text("Formulário").unwrap();
    window.click(form);
    assert!(window.document().show_form && window.designer().design.find("Button1").is_none());
    assert_eq!(window.designer().load_error, None);
}

#[test]
fn closes_what_left_the_project() {
    let dir = temp_dir("fecha-removida");
    let mut window = Window::new_project(&dir);
    let unit = window.view.workspace.suggest_unit(false);
    window.run(Command::NewUnit(unit));
    window.run(Command::GoTo { file: dir.join("unit2.pas"), line: 1, column: 1 });
    window.type_text("// escrito\n");
    // Pelo menu, como a pessoa faz: cancelar não muda nada
    let mut choose = |button: &str| {
        let row = window.find_text("unit2.pas").unwrap();
        window.right_click(row);
        for text in ["Remover do projeto...", button] {
            let at = window.find_text(text).unwrap_or_else(|| panic!("{text}"));
            window.click(at);
            window.settle();
        }
        assert!(window.view.remove.draft.is_none());
        units(&window)
    };
    assert_eq!((choose("Cancelar"), choose("Remover")), (3, 2));
    let open: Vec<_> = window.view.workspace.documents.iter().map(|d| d.name()).collect();
    assert!(!open.iter().any(|name| name == "unit2.pas"), "{open:?} {}", status(&window));
    assert!(read(dir.join("unit2.pas")).contains("// escrito"), "salva antes de fechar");
}

#[test]
fn drags_the_tabs() {
    let dir = temp_dir("abas");
    let mut window = Window::new_project(&dir);
    for _ in 0..2 {
        let unit = window.view.workspace.suggest_unit(false);
        window.run(Command::NewUnit(unit));
    }
    let names = |window: &Window| -> Vec<String> {
        window.view.workspace.documents.iter().map(|d| d.name().to_string()).collect()
    };
    let old = names(&window);
    let last = old.last().unwrap().clone();
    let tab = |window: &Window, name: &str| {
        let index = names(window).iter().position(|n| n == name).unwrap();
        window.view.tab_places[index].center()
    };
    let (from, to) = (tab(&window, &last), tab(&window, &old[0]));
    let drag = |window: &mut Window, from: eframe::egui::Pos2, to: eframe::egui::Pos2| {
        window.button(from, true);
        for step in 1..=10 {
            window.frame(vec![eframe::egui::Event::PointerMoved(from.lerp(to, step as f32 / 10.0))]);
        }
        window.button(to, false);
        window.settle();
    };
    drag(&mut window, from, to);
    assert_eq!(names(&window)[0], last, "{:?}", names(&window));
    assert_eq!(names(&window)[1..], old[..old.len() - 1]);
    assert_eq!(window.document().name(), last, "a aba arrastada fica ativa");
    let (from, to) = (tab(&window, &last), tab(&window, &old[old.len() - 2]));
    drag(&mut window, from, to);
    assert_eq!(names(&window), old);
}

#[test]
fn finds_units_in_the_search_paths() {
    let dir = temp_dir("pastas");
    let mut window = Window::with_config(&dir.join("config"));
    fs::create_dir_all(dir.join("app")).unwrap();
    fs::create_dir_all(dir.join("outro")).unwrap();
    window.run(Command::NewProject(dir.join("app").join("demo.lpi"), ProjectKind::Window));
    window.settle();
    let lib = |folder: &std::path::Path, name: &str, value: &str| {
        fs::create_dir_all(folder).unwrap();
        let code = format!("unit {name};\ninterface\nconst {name}Value = {value};\nimplementation\nend.\n");
        fs::write(folder.join(format!("{name}.pas")), code).unwrap();
    };
    let app = dir.join("app");
    lib(&app.join("modules").join("horse").join("src"), "horse", "'boss'");
    lib(&dir.join("minhas libs"), "geral", "'global'");
    lib(&dir.join("minhas libs"), "horse", "1");

    window.run(Command::ShowForm(false));
    let code = window.code().replace("Dialogs;", "Dialogs, horse, geral;").replace(
        "implementation\n",
        "implementation\n\nconst\n  Both: string = horseValue + geralValue;\n",
    );
    window.run(Command::Save { overwrite: false });
    let index = window.view.workspace.active.unwrap();
    window.run(Command::Close(index));
    fs::write(app.join("unit1.pas"), code).unwrap();
    window.run(Command::Open(app.join("unit1.pas")));

    // O Boss muda o .lpi com a IDE aberta
    let lpi = read(app.join("demo.lpi"));
    let changed = lpi.replace(
        "<SearchPaths>",
        "<SearchPaths>\n      <OtherUnitFiles Value=\"modules\\horse\\src\"/>",
    );
    assert_ne!(lpi, changed);
    fs::write(app.join("demo.lpi"), changed).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    window.settle();
    let project = window.view.workspace.project.clone().unwrap();
    assert_eq!(project.unit_paths, [app.join(r"modules\horse\src")]);

    // A janela: a pasta de todos os projetos
    window.view.options.open = true;
    window.settle();
    let page = window.find_text("Library Path").unwrap();
    window.click(page);
    window.view.workspace.options.options.library.push(dir.join("minhas libs"));
    std::thread::sleep(std::time::Duration::from_millis(1100));
    window.settle();
    assert!(window.view.workspace.project.as_ref().unwrap().unit_paths.contains(&dir.join("minhas libs")));
    assert!(!read(app.join("demo.lpi")).contains("minhas libs"), "não é do projeto");
    assert!(read(dir.join("config").join("options.json")).contains("minhas libs"));
    // A mesma unit nas duas: a do projeto ganha, senão a soma seria com um número
    compiles(&mut window);

    window.run(Command::NewProject(dir.join("outro").join("outro.lpi"), ProjectKind::Window));
    let project = window.view.workspace.project.clone().unwrap();
    assert_eq!(project.unit_paths, [dir.join("minhas libs")]);
}

/// O FPC acharia na pasta uma unit que saiu do projeto, e até a já compilada.
#[test]
fn a_removed_unit_can_not_be_used() {
    use pascraft::model::pascraft_messages::Severity;
    let dir = temp_dir("removida");
    let config = dir.join("config");
    let app = dir.join("app");
    let mut window = Window::with_config(&config);
    window.view.workspace.start_session(None);
    window.run(Command::NewProject(app.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    let unit = window.view.workspace.suggest_unit(true);
    window.run(Command::NewUnit(unit));
    window.settle();
    let main = app.join("unit1.pas");
    let old = read(&main);
    let new = old.replace("implementation\r\n", "implementation\r\n\r\nuses\r\n  Unit2;\r\n");
    assert_ne!(old, new);
    let index = window.view.workspace.documents.iter().position(|d| d.path == main).unwrap();
    window.run(Command::Close(index));
    fs::write(&main, new).unwrap();
    window.run(Command::Open(main.clone()));
    compiles(&mut window);
    let output = app.join(r"win64\Debug\units\Unit2.ppu");
    assert!(output.is_file());

    let second = app.join("unit2.pas");
    assert_eq!(window.view.workspace.users_of(&second), ["unit1.pas"]);
    window.run(Command::RemoveUnit(second.clone()));
    assert!(status(&window).contains("Ainda é usada em unit1.pas"), "{}", status(&window));
    assert!(second.is_file() && !output.exists());
    let fails = |window: &mut Window| {
        window.run(Command::Compile);
        while window.view.workspace.is_building() {
            window.frame(vec![]);
        }
        let messages = &window.view.workspace.messages;
        let error = messages.iter().find(|m| m.severity == Severity::Error && m.file.is_some());
        let error = error.unwrap_or_else(|| panic!("{messages:?}")).clone();
        assert!(error.text.contains("Unit2 saiu do projeto"), "{}", error.text);
        let code = window.code();
        assert!(code.lines().nth(error.line - 1).unwrap().contains("Unit2;"));
        assert!(window.document().path.ends_with("unit1.pas") && !window.document().problems.is_empty());
    };
    fails(&mut window);

    // Continua valendo ao abrir o projeto outra vez, e acaba quando a unit volta
    window.run(Command::CloseProject);
    window.run(Command::Open(app.join("demo.lpi")));
    fails(&mut window);
    window.run(Command::AddUnits(vec![second.clone()]));
    compiles(&mut window);

    // Apagar leva o código e o formulário. No teste, sem encher a Lixeira de quem o roda
    window.view.workspace.recycle = |files| {
        files.iter().try_for_each(fs::remove_file).map_err(|e| e.to_string())
    };
    window.run(Command::DeleteUnit(second.clone()));
    assert!(status(&window).contains("foi para a Lixeira"), "{}", status(&window));
    assert!(!second.exists() && !app.join("unit2.lfm").exists() && main.is_file());
    fails(&mut window);
}

/// Projetos do Lazarus podem usar uma unit da pasta sem listar: compila, com um aviso.
#[test]
fn an_unlisted_unit_is_only_a_warning() {
    let dir = temp_dir("fora-da-lista");
    let mut window = Window::new_project(&dir);
    fs::write(dir.join("solta.pas"), "unit solta;\ninterface\nimplementation\nend.\n").unwrap();
    let main = dir.join("unit1.pas");
    let text = read(&main).replace("Dialogs;", "Dialogs, Solta;");
    window.run(Command::Close(0));
    fs::write(&main, text).unwrap();
    window.run(Command::Open(main));
    compiles(&mut window);
    let said = |m: &pascraft::model::pascraft_messages::Message| m.text.contains("Solta está na pasta");
    assert_eq!(window.view.workspace.messages.iter().filter(|m| said(m)).count(), 1);
}
