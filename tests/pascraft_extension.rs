//! Os projetos que estendem a IDE, do Novo projeto até instalados.

mod common;

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use pascraft::controller::pascraft_plugin_manager::PluginState;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_messages::Severity;
use pascraft::model::pascraft_project::ProjectKind;

fn wait(window: &mut Window, what: &str, ready: impl Fn(&Window) -> bool) {
    let start = Instant::now();
    while !ready(window) {
        assert!(start.elapsed() < Duration::from_secs(60), "{what}: {:?}", window.view.workspace.messages);
        std::thread::sleep(Duration::from_millis(20));
        window.frame(vec![]);
    }
    window.settle();
}

fn compiles(window: &mut Window) {
    window.run(Command::Compile);
    wait(window, "compilar", |w| !w.view.workspace.is_building());
    let messages = &window.view.workspace.messages;
    let bad = |s: Severity| matches!(s, Severity::Error | Severity::Warning);
    assert!(!messages.iter().any(|m| bad(m.severity)), "{messages:?}");
    assert!(messages.last().unwrap().text.starts_with("Compilado"), "{messages:?}");
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn a_new_package_goes_to_the_palette() {
    let dir = temp_dir("pacote novo");
    let mut window = Window::with_config(&dir.join("config"));
    let root = dir.join("Meu");
    window.run(Command::NewProject(root.join("Meu"), ProjectKind::Package));
    window.settle();
    assert!(window.document().path.ends_with("MeuControls.pas"), "{}", window.view.workspace.status);
    compiles(&mut window);

    // Uma unit nova é do pacote, e um nome novo também chega ao .lpk
    let mut unit = window.view.workspace.suggest_unit(false);
    unit.unit = "Extra".into();
    window.run(Command::NewUnit(unit));
    let extra = root.join("extra.pas");
    assert!(extra.is_file(), "{}", window.view.workspace.status);
    assert!(read(root.join("Meu.lpk")).contains("Value=\"extra.pas\""));
    window.run(Command::RenameUnit { unit: extra, name: "Outra".into() });
    let list = read(root.join("Meu.lpk"));
    assert!(list.contains("Value=\"Outra.pas\"") && !list.contains("xtra"), "{list}");
    compiles(&mut window);
    window.run(Command::RemoveUnit(root.join("Outra.pas")));
    assert!(!read(root.join("Meu.lpk")).contains("Outra"), "{}", window.view.workspace.status);
    compiles(&mut window);

    let install = |window: &mut Window| {
        window.run(Command::InstallExtension);
        wait(window, "instalar", |w| w.view.workspace.packages.working().is_none());
        window.view.workspace.packages.result.clone().unwrap().unwrap()
    };
    assert!(install(&mut window).contains("1 componente (TMeuLabel)"));
    // No formulário, com a propriedade que só ele tem
    window.run(Command::Open(root.join("teste").join("unit1.pas")));
    window.run(Command::ShowForm(true));
    window.settle();
    window.add("TMeuLabel", 40.0, 120.0);
    window.set("Radius", "20");
    assert!(window.lfm().contains("Radius = 20"), "{}", window.lfm());
    compiles(&mut window);

    // Mudou o código: instalar de novo atualiza
    let controls = root.join("MeuControls.pas");
    window.run(Command::Open(controls.clone()));
    let index = window.view.workspace.active.unwrap();
    let code = window.code().replace("Radius", "Curve").replace("FRadius", "FCurve");
    window.view.workspace.documents[index].buffer.select_all();
    window.view.workspace.documents[index].buffer.insert(&code);
    install(&mut window);
    assert_eq!(window.view.workspace.packages.installed().iter().filter(|p| p.name == "Meu").count(), 1);
    assert!(read(&controls).contains("property Curve"), "salva antes de instalar");
}

#[test]
fn a_new_plugin_runs_in_the_ide() {
    let dir = temp_dir("plugin novo");
    let mut window = Window::with_config(&dir.join("config"));
    let root = dir.join("Datas");
    window.run(Command::NewProject(root.join("Datas"), ProjectKind::Plugin));
    window.settle();
    assert!(window.document().path.ends_with("Datas.lpr"), "{}", window.view.workspace.status);
    compiles(&mut window);
    for title in ["Escrever a data de hoje", "Escrever a data"] {
        // F9 instala e, depois, atualiza
        let index = window.view.workspace.active.unwrap();
        let code = window.code().replace("Escrever a data de hoje", title);
        window.view.workspace.documents[index].buffer.select_all();
        window.view.workspace.documents[index].buffer.insert(&code);
        window.run(Command::Run);
        wait(&mut window, "instalar", |w| {
            let plugins = &w.view.workspace.plugins.plugins;
            plugins.len() == 1 && plugins[0].state == PluginState::Running
                && plugins[0].menu.first().is_some_and(|m| m.title == title)
        });
    }
    assert!(!window.view.workspace.is_running());
    let plugin = &window.view.workspace.plugins.plugins[0];
    let (file, id) = (plugin.file.clone(), plugin.menu[0].id.clone());
    window.run(Command::PluginMenu { plugin: file, id });
    wait(&mut window, "escrever", |w| {
        w.code().split_whitespace().any(|t| t.len() >= 10 && t.contains("/20"))
    });
}

/// O Lazarus deixa units prontas na pasta do pacote, e elas não seguem o que muda aqui.
#[test]
fn old_compiled_units_do_not_hide_the_code() {
    use pascraft::controller::pascraft_lazarus::lazarus_dir;
    let dir = temp_dir("lib velha");
    let root = dir.join("Meu");
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::NewProject(root.join("Meu"), ProjectKind::Package));
    window.settle();
    compiles(&mut window);
    let lib = root.join("lib").join("x86_64-win64");
    fs::create_dir_all(&lib).unwrap();
    let built = root.join("teste").join("lib").join("x86_64-win64");
    for unit in ["MeuControls", "MeuReg"] {
        for extension in ["ppu", "o"] {
            fs::copy(built.join(unit).with_extension(extension), lib.join(unit).with_extension(extension)).unwrap();
        }
    }
    use pascraft::model::pascraft_packages::PackageFinder;
    let paths = || {
        let packages = [("Meu".to_owned(), Some(root.join("Meu.lpk")))];
        PackageFinder::new(&lazarus_dir(), None).resolve(&packages).unit_paths
    };
    let ready = |paths: &[std::path::PathBuf]| paths.iter().any(|p| p.ends_with("x86_64-win64") && p.starts_with(&root));
    fs::write(lib.join("depois.txt"), "").unwrap();
    assert!(ready(&paths()) && !paths().contains(&root), "as prontas servem: {:?}", paths());

    // De outro FPC
    let ppu = lib.join("MeuControls.ppu");
    let good = fs::read(&ppu).unwrap();
    let mut other = good.clone();
    other[6] ^= 1;
    fs::write(&ppu, other).unwrap();
    assert!(!ready(&paths()) && paths().contains(&root), "{:?}", paths());
    fs::write(&ppu, good).unwrap();
    assert!(ready(&paths()));

    // Mais velhas que o código
    std::thread::sleep(Duration::from_millis(50));
    let source = root.join("MeuControls.pas");
    fs::write(&source, read(&source)).unwrap();
    assert!(!ready(&paths()));
    compiles(&mut window);
}
