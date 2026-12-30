//! O grupo de projetos, a árvore dele, a paleta que abre e fecha, e a barra em uma linha só.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{Window, temp_dir};
use eframe::egui::{Event, pos2, vec2};
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_layout::Panel;
use pascraft::model::pascraft_messages::Severity;
use pascraft::model::pascraft_project::ProjectKind;

fn same(a: &std::path::Path, b: &std::path::Path) -> bool {
    a.canonicalize().unwrap() == b.canonicalize().unwrap()
}

fn open_name(window: &Window) -> String {
    window.view.workspace.project.as_ref().unwrap().name()
}

fn texts(window: &Window) -> Vec<String> {
    window.view.workspace.messages.iter().map(|m| m.text.clone()).collect()
}

/// Três projetos: `demo`, com janela, e dois de console.
fn three(name: &str) -> (PathBuf, Window) {
    let dir = temp_dir(name);
    let mut window = Window::new_project(&dir);
    for name in ["um", "dois"] {
        window.run(Command::NewInGroup(dir.join(name).join(name).with_extension("lpi"), ProjectKind::Console));
        assert_eq!(window.view.workspace.status, "");
        assert_eq!(open_name(&window), name);
    }
    (dir, window)
}

#[test]
fn keeps_several_projects_together() {
    let (dir, mut window) = three("grupo");
    assert_eq!(window.view.workspace.group.projects.len(), 3);
    assert!(window.view.workspace.group.is_unsaved());

    // Vai de um para outro salvando, sem sair do grupo
    let mark = "// mudou aqui\n";
    window.view.workspace.documents[0].buffer.insert(mark);
    window.run(Command::SwitchProject { project: dir.join("demo.lpi"), save: true });
    assert_eq!(open_name(&window), "demo");
    assert_eq!(window.view.workspace.group.projects.len(), 3);
    assert!(fs::read_to_string(dir.join("dois").join("dois.lpr")).unwrap().contains(mark.trim()));

    window.run(Command::SaveGroup(dir.join("Todos.lpg")));
    let text = fs::read_to_string(dir.join("Todos.lpg")).unwrap();
    assert!(text.contains("FileName=\"demo.lpi\"") && text.contains("FileName=\"dois/dois.lpi\""), "{text}");

    // Depois de salvo, a lista do arquivo acompanha
    window.run(Command::RemoveProject { project: dir.join("um").join("um.lpi"), save: false });
    assert!(!fs::read_to_string(dir.join("Todos.lpg")).unwrap().contains("um.lpi"));
    assert!(dir.join("um").join("um.lpi").is_file(), "o projeto continua no disco");
    window.run(Command::AddProject { project: dir.join("um").join("um.lpi"), save: false });
    assert_eq!(open_name(&window), "um");
    assert!(fs::read_to_string(dir.join("Todos.lpg")).unwrap().contains("um/um.lpi"));
    // Tirar o que está aberto vai para outro
    window.run(Command::RemoveProject { project: dir.join("um").join("um.lpi"), save: false });
    assert_eq!(open_name(&window), "demo");
    window.run(Command::CloseProject);
    assert!(window.view.workspace.group.projects.is_empty());

    window.run(Command::Open(dir.join("Todos.lpg")));
    assert_eq!(window.view.workspace.group.name(), "Todos");
    assert_eq!(window.view.workspace.group.projects.len(), 2);
    // Um projeto de fora fecha o grupo, sem mudar o arquivo
    window.run(Command::Open(dir.join("um").join("um.lpi")));
    assert_eq!(window.view.workspace.group.projects.len(), 1);
    assert!(window.view.workspace.group.file.is_none());
    assert_eq!(fs::read_to_string(dir.join("Todos.lpg")).unwrap().matches("<Target ").count(), 2);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn comes_back_with_the_group() {
    let dir = temp_dir("grupo-sessao");
    let config = dir.join("config");
    for saved in [false, true] {
        let mut window = Window::with_config(&config);
        window.view.workspace.start_session(None);
        for name in ["a", "b"] {
            let file = dir.join(format!("{name}{saved}")).join(name).with_extension("lpi");
            window.run(Command::NewInGroup(file, ProjectKind::Console));
        }
        if saved {
            window.run(Command::SaveGroup(dir.join("Dois")));
        }
        window.view.workspace.save_session();
        let group = window.view.workspace.group.clone();
        drop(window);
        let mut window = Window::with_config(&config);
        window.view.workspace.start_session(None);
        window.settle();
        assert_eq!(window.view.workspace.group.projects.len(), group.projects.len(), "salvo: {saved}");
        assert_eq!(window.view.workspace.group.file, group.file);
        assert_eq!(open_name(&window), "b");
        window.run(Command::CloseProject);
        assert_eq!(window.view.workspace.session.recent_groups().len(), usize::from(saved));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn compiles_the_whole_group() {
    let (dir, mut window) = three("grupo-compila");
    window.run(Command::CompileGroup);
    let messages = texts(&window);
    assert_eq!(messages.last().map(String::as_str), Some("Grupo compilado: 3 projetos."), "{messages:#?}");
    for name in ["demo", "um", "dois"] {
        assert!(messages.contains(&format!("Compilando {name}...")), "{messages:#?}");
    }
    assert_eq!(open_name(&window), "dois", "o projeto aberto não muda");

    // Para no que falha, e mostra onde foi
    let broken = dir.join("um").join("um.lpr");
    let text = fs::read_to_string(&broken).unwrap();
    fs::write(&broken, text.replacen("begin", "begin\n  naoexiste;", 1)).unwrap();
    window.run(Command::CompileGroup);
    let messages = texts(&window);
    assert!(!messages.contains(&"Compilando dois...".to_owned()), "{messages:#?}");
    assert!(window.view.workspace.messages.iter().any(|m| m.severity == Severity::Error));
    assert!(same(&window.document().path, &broken));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shows_the_group_as_a_tree() {
    let (dir, mut window) = three("grupo-arvore");
    window.run(Command::SwitchProject { project: dir.join("demo.lpi"), save: false });
    window.view.workspace.options.options.layout.close(Panel::Inspector); // a árvore inteira à vista
    window.settle();
    for text in ["Grupo não salvo", "demo", "um", "dois", "demo.lpr", "unit1.pas"] {
        assert!(window.find_text(text).is_some(), "{text}");
    }
    let place = window.view.dock.arranged.center;
    assert!(window.find_text("⋯").unwrap().x < place.left - 12.0, "os botões cabem no painel estreito");
    assert!(window.find_text("um.lpr").is_none(), "os outros começam fechados");
    let at = window.find_text("um").unwrap();
    window.click(at);
    assert!(window.find_text("um.lpr").is_some());

    let at = window.find_text("Plataformas (Windows 64 bits)").expect("as plataformas");
    window.click(at);
    let before = window.view.workspace.project.as_ref().unwrap().platform;
    let other = pascraft::model::pascraft_build_modes::Platform::ALL.into_iter().find(|p| *p != before).unwrap();
    let at = window.find_text(other.name()).expect("a outra plataforma");
    window.click(at);
    window.settle();
    // Um Lazarus que só compila para 64 bits recusa a troca, e a IDE diz por quê
    let changed = window.view.workspace.project.as_ref().unwrap().platform == other;
    assert!(changed || window.view.workspace.status.contains("32 bits"), "{}", window.view.workspace.status);

    let modes = window.view.workspace.project.as_ref().unwrap().modes.clone();
    let now = window.view.workspace.project.as_ref().unwrap().mode.clone();
    let at = window.find_text(&format!("Configurações ({now})")).unwrap();
    window.click(at);
    let mode = modes.iter().find(|m| **m != now).expect("Debug e Release");
    let at = window.find_text(mode).unwrap();
    window.click(at);
    window.settle();
    assert_eq!(&window.view.workspace.project.as_ref().unwrap().mode, mode);

    let at = window.find_text("dois").unwrap();
    window.double_click(at);
    window.settle();
    assert_eq!(open_name(&window), "dois");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn opens_and_closes_the_palette() {
    let mut window = Window::new_project(&temp_dir("paleta-abre"));
    window.settle();
    // O botão fica no fim da linha da busca
    let field = window.find_text("Procurar").expect("a busca");
    let button = |window: &mut Window| {
        let right = (0..400).map(|x| pos2(field.x + x as f32, field.y));
        let mut found = None;
        for at in right {
            window.frame(vec![Event::PointerMoved(at)]);
            for _ in 0..12 {
                window.frame(vec![]);
            }
            if window.find_text("Fechar todas as páginas").or_else(|| window.find_text("Abrir todas as páginas")).is_some() {
                found = Some(at + vec2(10.0, 0.0));
                break;
            }
        }
        found.expect("o botão de abrir e fechar")
    };
    assert!(window.find_text("Button").is_some() && window.find_text("Timer").is_none());
    let at = button(&mut window);
    window.click(at);
    window.settle();
    for _ in 0..12 {
        window.frame(vec![]);
    }
    assert!(window.find_text("Button").is_none(), "fechou todas");
    window.click(at);
    for _ in 0..12 {
        window.frame(vec![]);
    }
    assert!(window.find_text("Button").is_some(), "abriu todas");

    let click = window.find_text("Procurar").unwrap();
    window.click(click);
    window.type_text("memo");
    window.settle();
    assert!(window.find_text("Button").is_none());
    // O × fica dentro do campo, à esquerda do botão
    window.click(pos2(at.x - 34.0, at.y));
    window.settle();
    assert!(window.find_text("Button").is_some() && window.find_text("Procurar").is_some());
    window.type_text("memo");
    window.settle();
    assert!(window.find_text("Button").is_none(), "o teclado continua na busca");
}

#[test]
fn fits_the_buttons_in_the_menu_line() {
    let mut window = Window::new_project(&temp_dir("uma-linha"));
    window.settle();
    let top = |window: &mut Window| window.find_text("unit1.pas").unwrap().y;
    let two = top(&mut window);
    assert!(window.find_text("Compilar").is_some());
    window.view.workspace.options.options.one_line_bar = true;
    window.settle();
    assert!(top(&mut window) < two - 20.0, "sobra a altura de uma linha");
    assert!(window.find_text("Compilar").is_none() && window.find_text("Ajuda").is_some());
    // O item do menu continua chegando aos botões
    let menu = window.find_text("Arquivo").unwrap();
    window.click(menu);
    let item = window.find_text("Novo projeto...").unwrap();
    window.click(item);
    window.settle();
    assert!(window.view.new_project.draft.is_some());
}

#[test]
fn builds_and_cleans_from_the_menu() {
    let (dir, mut window) = three("grupo-menu");
    window.run(Command::SwitchProject { project: dir.join("demo.lpi"), save: false });
    window.view.workspace.options.options.layout.close(Panel::Inspector);
    window.settle();
    let choose = |window: &mut Window, project: &str, item: &str| {
        let at = window.find_text(project).unwrap();
        window.right_click(at);
        // "Compilar" também está na barra: o do menu fica logo acima do Build
        let (item, up) = if item == "Compilar" { ("Compilar tudo (Build)", 28.0) } else { (item, 0.0) };
        let at = window.find_text(item).unwrap_or_else(|| panic!("{item}"));
        window.click(at - eframe::egui::vec2(0.0, up));
        window.settle();
    };
    choose(&mut window, "demo", "Compilar");
    let project = window.view.workspace.project.clone().unwrap();
    let unit = project.unit_output.join("unit1.ppu");
    let time = |file: &PathBuf| fs::metadata(file).unwrap().modified().unwrap();
    // Passa da precisão de 2 segundos do FPC: compilar de novo não refaz a unit
    std::thread::sleep(std::time::Duration::from_millis(3200));
    window.run(Command::Compile);
    std::thread::sleep(std::time::Duration::from_millis(100));
    window.run(Command::Compile);
    let first = time(&unit);
    window.run(Command::Compile);
    assert_eq!(time(&unit), first, "nada mudou");
    choose(&mut window, "demo", "Compilar tudo (Build)");
    assert_eq!(texts(&window)[0], "Compilando tudo de demo...");
    assert!(time(&unit) > first, "o Build refaz tudo: {:#?}", texts(&window));

    // Uma unit compilada sem o código dela não é nossa para apagar
    let foreign = project.unit_output.join("terceiros.ppu");
    fs::write(&foreign, "x").unwrap();
    choose(&mut window, "demo", "Limpar (Clean)");
    assert!(window.view.workspace.status.starts_with("demo limpo"), "{}", window.view.workspace.status);
    assert!(!unit.exists() && !project.executable.exists() && foreign.exists());
    assert!(dir.join("unit1.pas").is_file() && dir.join("unit1.lfm").is_file() && dir.join("demo.res").is_file());
    window.run(Command::Compile);
    assert!(project.executable.is_file(), "{:#?}", texts(&window));

    // Outro projeto compila sem deixar de ser o de fundo
    choose(&mut window, "um", "Compilar");
    assert_eq!(texts(&window)[0], "Compilando um...");
    assert_eq!(texts(&window).len(), texts(&window).iter().filter(|t| !t.contains("dois")).count());
    assert_eq!(open_name(&window), "demo");
    choose(&mut window, "dois", "Compilar antes");
    let names: Vec<_> = window.view.workspace.group.projects.iter().map(|p| p.file_stem().unwrap().to_owned()).collect();
    assert_eq!(names, ["demo", "dois", "um"]);
    window.run(Command::MoveProject { project: dir.join("demo.lpi"), up: true });
    assert_eq!(window.view.workspace.group.projects.len(), 3);
    drop(window);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renames_the_project() {
    let (dir, mut window) = three("grupo-renomear");
    window.run(Command::SaveGroup(dir.join("Todos.lpg")));
    window.run(Command::SwitchProject { project: dir.join("demo.lpi"), save: false });
    window.view.workspace.options.options.layout.close(Panel::Inspector);
    window.run(Command::Open(dir.join("demo.lpr")));
    window.view.workspace.documents.last_mut().unwrap().buffer.insert("// sem salvar\n");

    // Pelo menu, com o nome escrito na janela
    let at = window.find_text("demo").unwrap();
    window.right_click(at);
    let at = window.find_text("Renomear...").unwrap();
    window.click(at);
    for bad in ["1x", "um dois", "unit1", "begin"] {
        assert!(window.view.workspace.check_project_name(&dir.join("demo.lpi"), bad).is_err(), "{bad}");
    }
    window.view.rename.draft.as_mut().unwrap().name = "Loja".into();
    window.settle();
    assert!(window.find_text("Renomear o projeto demo").is_some());
    window.key(eframe::egui::Key::Enter);
    window.settle();
    let work = &window.view.workspace;
    assert_eq!(work.status, "O projeto demo agora é Loja.");
    assert_eq!(open_name(&window), "Loja");
    for extension in ["lpi", "lpr", "res", "ico"] {
        assert!(!dir.join(format!("demo.{extension}")).exists() && dir.join(format!("Loja.{extension}")).is_file(), "{extension}");
    }
    let program = fs::read_to_string(dir.join("Loja.lpr")).unwrap();
    assert!(program.contains("program Loja;") && program.contains("// sem salvar"), "{program}");
    assert!(window.view.workspace.conflict.is_none());
    let document = window.document();
    assert!(document.path.ends_with("Loja.lpr") && !document.buffer.modified());
    assert_eq!(document.buffer.text(), program.replace("\r\n", "\n"));
    let lpi = fs::read_to_string(dir.join("Loja.lpi")).unwrap();
    assert!(!lpi.contains("demo"), "{lpi}");
    let group = fs::read_to_string(dir.join("Todos.lpg")).unwrap();
    assert!(group.contains("Loja.lpi") && !group.contains("demo.lpi"), "{group}");
    window.run(Command::Compile);
    let exe = window.view.workspace.project.as_ref().unwrap().executable.clone();
    assert!(exe.ends_with("Loja.exe") && exe.is_file(), "{:#?}", texts(&window));

    // Um que não está aberto, e um nome que já existe
    let one = dir.join("um").join("um.lpi");
    fs::write(dir.join("um").join("Caixa.res"), "x").unwrap();
    window.run(Command::RenameProject { project: one.clone(), name: "Caixa".into() });
    assert!(window.view.workspace.status.contains("já existe") && one.is_file());
    window.run(Command::RenameProject { project: one.clone(), name: "Vendas".into() });
    assert_eq!(window.view.workspace.status, "O projeto um agora é Vendas.");
    assert_eq!(open_name(&window), "Loja");
    let new = dir.join("um").join("Vendas.lpi");
    assert!(new.is_file() && !one.exists());
    window.run(Command::CompileProjects { projects: vec![new.clone()], rebuild: false });
    let failed = window.view.workspace.messages.iter().any(|m| m.severity == Severity::Error);
    assert!(!failed, "{:#?}", texts(&window));
    // O plugin.json diz qual é o programa
    let plugin = dir.join("plug").join("plug.lpi");
    window.run(Command::NewInGroup(plugin.clone(), ProjectKind::Plugin));
    window.run(Command::RenameProject { project: plugin, name: "Extra".into() });
    let manifest = fs::read_to_string(dir.join("plug").join("plugin.json")).unwrap();
    assert!(manifest.contains("\"Extra.lpr\""), "{manifest}");
    // Só as maiúsculas
    window.run(Command::RenameProject { project: new, name: "VENDAS".into() });
    assert_eq!(window.view.workspace.status, "O projeto Vendas agora é VENDAS.");
    drop(window);
    fs::remove_dir_all(dir).unwrap();
}
