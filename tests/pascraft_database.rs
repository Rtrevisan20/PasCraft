//! Compila e roda os testes em Pascal dos componentes de banco de dados (componentes/banco/testes).

mod common;

use std::path::{Path, PathBuf};
use std::process;
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui;
use pascraft::controller::pascraft_client_libraries::copy_beside;
use pascraft::model::pascraft_layout::{Desk, Panel};
use pascraft::controller::pascraft_designer::Action;
use pascraft::controller::pascraft_host_build::{find_fpc, fpc_command};
use pascraft::controller::pascraft_lazarus::lazarus_dir;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_messages::Severity;

/// Compila um dos programas de teste, roda e devolve a saída, que não pode ter falhas.
fn run(program: &str, folder: &str) -> (String, u32) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("componentes/banco");
    let out = temp_dir(folder);
    std::fs::create_dir_all(&out).unwrap();
    let bin = find_fpc(&lazarus_dir()).unwrap();
    let lazarus = lazarus_dir();
    let lcl = [
        "lcl/units/x86_64-win64/win32",
        "lcl/units/x86_64-win64",
        "components/lazutils/lib/x86_64-win64",
        "components/freetype/lib/x86_64-win64",
        "packager/units/x86_64-win64",
    ];
    let compiled = fpc_command(&bin)
        .unwrap()
        .args(["-O1", "-gl", "-vew"])
        .args(lcl.map(|folder| format!("-Fu{}", lazarus.join(folder).display())))
        .arg(format!("-Fu{}", source.display()))
        .arg(format!("-FE{}", out.display()))
        .arg(source.join("testes").join(program).with_extension("lpr"))
        .output()
        .unwrap();
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stdout));

    let exe = out.join(program).with_extension("exe");
    let run = process::Command::new(exe).args(["--all", "--format=plain"]).output().unwrap();
    let text = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(run.status.success(), "{text}");
    // O código de saída não basta: sem nenhum teste registrado ele também seria 0
    let count = |label: &str| {
        let line = text.lines().find(|l| l.starts_with(label)).unwrap_or_else(|| panic!("{text}"));
        line.rsplit(' ').next().unwrap().parse::<u32>().unwrap()
    };
    assert_eq!(count("Number of errors:"), 0, "{text}");
    assert_eq!(count("Number of failures:"), 0, "{text}");
    let total = count("Number of run tests:");
    let _ = std::fs::remove_dir_all(out);
    (text, total)
}

#[test]
fn the_database_components_pass_their_own_tests() {
    let (text, total) = run("TesteBanco", "banco");
    assert!(total >= 36, "{text}");
}

/// Precisa de servidores rodando: componentes/banco/testes/TesteServidores.lpr diz como indicá-los.
#[test]
fn the_database_components_work_on_real_servers() {
    let servers = ["PASCRAFT_PG", "PASCRAFT_FB", "PASCRAFT_MY"];
    let given = servers.iter().filter(|name| std::env::var_os(name).is_some()).count() as u32;
    if given == 0 {
        eprintln!("nenhum servidor indicado em {servers:?}: não testado");
        return;
    }
    let (text, total) = run("TesteServidores", "servidores");
    assert!(total >= given * 20, "{text}");
}

/// A consulta em uma grade de verdade, em um programa com janela.
#[test]
fn the_query_works_in_a_grid() {
    let (text, total) = run("TesteGrade", "grade");
    assert!(total >= 6, "{text}");
}

/// Se algum texto na tela contém este.
fn shows(window: &mut Window, text: &str) -> bool {
    fn has(shape: &egui::Shape, text: &str) -> bool {
        match shape {
            egui::Shape::Text(t) => t.galley.text().contains(text),
            egui::Shape::Vec(list) => list.iter().any(|s| has(s, text)),
            _ => false,
        }
    }
    window.frame_output(vec![]).shapes.iter().any(|s| has(&s.shape, text))
}

/// Espera a pergunta ao banco terminar.
fn answered(window: &mut Window) {
    let start = Instant::now();
    while window.find_text("Interromper").is_some() {
        assert!(start.elapsed() < Duration::from_secs(50), "o banco não respondeu");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn press(window: &mut Window, text: &str) {
    let pos = window.find_text(text).unwrap_or_else(|| panic!("{text} não está na tela"));
    window.click(pos);
}

/// Um banco SQLite com a tabela cliente e um registro.
fn database_with_a_table() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/dados/cliente.db")
}

/// Um projeto com o formulário na tela e o pacote de banco, que entra sozinho em uma lista de
/// antes de ele existir.
fn project(name: &str) -> (Window, PathBuf) {
    let dir = temp_dir(name);
    std::fs::create_dir_all(&dir).unwrap();
    drop(Window::new_project(&dir));
    let mut window = Window::with_list(&dir.join("config"), Some(r#"{"packages": []}"#));
    window.run(Command::Open(dir.join("demo.lpi")));
    window.run(Command::ShowForm(true));
    assert_eq!(window.designer().load_error, None);
    for class in ["TPcConnection", "TPcQuery"] {
        let item = window.designer().palette.iter().find(|i| i.class == class);
        assert!(item.is_some_and(|i| !i.visual && i.page == "PasCraft Banco"), "{class}");
    }
    (window, dir)
}

#[test]
fn edits_the_connection_and_the_query_in_the_ide() {
    let (mut window, dir) = project("banco na ide");
    window.add("TPcConnection", 40.0, 40.0);
    press(&mut window, "Conexão...");
    press(&mut window, "dados.db, ao lado do programa");
    window.type_text("ação.db");
    press(&mut window, "Testar");
    answered(&mut window);
    assert!(shows(&mut window, "O arquivo do banco não existe"));
    // Um arquivo vazio é um banco SQLite sem tabelas
    std::fs::write(dir.join("ação.db"), "").unwrap();
    press(&mut window, "Testar");
    answered(&mut window);
    assert!(shows(&mut window, "Conectou em"));
    press(&mut window, "O programa cria o arquivo se ele não existir");
    press(&mut window, "OK");
    let lfm = window.lfm();
    assert!(lfm.contains("DatabaseName = ") && lfm.contains("SQLite.CreateIfMissing = True"), "{lfm}");
    window.run(Command::Design(Action::Undo));
    assert!(!window.lfm().contains("DatabaseName"), "a janela é um passo só de desfazer");
    window.run(Command::Design(Action::Redo));

    window.add("TPcQuery", 120.0, 40.0);
    // Sem conexão, o SQL ainda pode ser escrito
    press(&mut window, "Editar SQL...");
    assert!(shows(&mut window, "Escolha a conexão em Connection"));
    press(&mut window, "Cancelar");
    window.set("Connection", "PcConnection1");
    press(&mut window, "Editar SQL...");
    window.frame(vec![]);
    let id = egui::Id::unique("sql editor");
    window.ctx.memory_mut(|m| m.request_focus(id));
    window.type_text("select :a as um, 'água' as dois, null as tres");
    press(&mut window, "Executar SQL");
    answered(&mut window);
    assert!(shows(&mut window, "Preencha os parâmetros"));
    press(&mut window, "null");
    window.type_text("42");
    press(&mut window, "Executar SQL");
    answered(&mut window);
    for text in ["um", "42", "água", "null", "1 registro,"] {
        assert!(shows(&mut window, text), "{text}");
    }
    press(&mut window, "OK");
    assert!(window.lfm().contains("select :a as um"), "{}", window.lfm());
    // Active fica no formulário, e a consulta abre com o programa
    window.set("Active", "True");
    assert!(window.lfm().contains("Active = True"), "{}", window.lfm());
    window.set("Active", "False");
    assert!(!window.lfm().contains("Active = "), "{}", window.lfm());

    // Clicar em uma tabela põe o nome no editor, e dá para continuar digitando
    std::fs::copy(database_with_a_table(), dir.join("ação.db")).unwrap();
    press(&mut window, "Editar SQL...");
    let start = Instant::now();
    while window.find_text("cliente").is_none() {
        assert!(start.elapsed() < Duration::from_secs(50), "as tabelas não apareceram");
        std::thread::sleep(Duration::from_millis(20));
    }
    window.ctx.memory_mut(|m| m.request_focus(id));
    window.key_with(egui::Key::A, egui::Modifiers::COMMAND);
    window.type_text("delete from ");
    press(&mut window, "cliente");
    window.type_text(" where id = 1");
    press(&mut window, "Executar SQL");
    answered(&mut window);
    assert!(shows(&mut window, "1 registro mudaria"));
    // O teste desfez: na segunda vez ainda há o que apagar
    press(&mut window, "Executar SQL");
    answered(&mut window);
    assert!(shows(&mut window, "1 registro mudaria"));
    press(&mut window, "Cancelar");

    // Com a consulta apontando para o DataSource, ele só a aceita depois de limpar o contrário
    window.add("TDataSource", 200.0, 40.0);
    let choose = |window: &mut Window, name: &str, prop: &str, value: &str| {
        window.run(Command::Design(Action::SetProperty {
            name: name.into(),
            prop: prop.into(),
            value: value.into(),
            gesture: 0,
        }));
    };
    let prop = |window: &Window, name: &str| window.designer().design.props.iter().any(|p| p.name == name);
    window.run(Command::Design(Action::Select("PcQuery1".into())));
    window.settle();
    assert!(prop(&window, "MasterSource") && prop(&window, "SQL") && prop(&window, "AfterScroll"));
    for name in ["DataSource", "Database", "Transaction"] {
        assert!(!prop(&window, name), "{name}");
    }
    choose(&mut window, "PcQuery1", "MasterSource", "DataSource1");
    assert!(window.lfm().contains("MasterSource = DataSource1"), "{}", window.lfm());
    choose(&mut window, "DataSource1", "DataSet", "PcQuery1");
    assert!(!window.lfm().contains("DataSet = PcQuery1"), "{}", window.lfm());
    let message = window.designer().message.clone();
    assert!(message.contains("PcQuery1 já usa DataSource1 em MasterSource"), "{message}");
    choose(&mut window, "PcQuery1", "MasterSource", "");
    assert!(!window.lfm().contains("MasterSource"), "{}", window.lfm());
    choose(&mut window, "DataSource1", "DataSet", "PcQuery1");
    assert!(window.lfm().contains("DataSet = PcQuery1"), "{}", window.lfm());
    // E o contrário também é explicado
    choose(&mut window, "PcQuery1", "MasterSource", "DataSource1");
    let message = window.designer().message.clone();
    assert!(message.contains("DataSource1 já usa PcQuery1 em DataSet"), "{message}");

    // O duplo clique abre a janela de cada um, mesmo com outro selecionado e sem o Inspetor
    for hidden in [false, true] {
        window.view.workspace.options.options.layout_of(Desk::Edit).hide(Panel::Inspector, hidden);
        for (x, title) in [(50.0, "Testar"), (130.0, "Executar SQL")] {
            window.settle();
            assert!(!shows(&mut window, title), "{title}");
            let pos = window.at(x, 50.0);
            window.double_click(pos);
            assert!(shows(&mut window, title), "{title}, Inspetor escondido: {hidden}");
            press(&mut window, "Cancelar");
        }
    }
    window.view.workspace.options.options.layout_of(Desk::Edit).hide(Panel::Inspector, false);
    assert!(!window.code().contains("procedure"), "o duplo clique não cria evento");

    // O projeto passa a usar o pacote e compila, sem avisos do código dele
    window.run(Command::Compile);
    let messages: Vec<_> = window
        .view
        .workspace
        .messages
        .iter()
        .filter(|m| matches!(m.severity, Severity::Error | Severity::Warning))
        .map(|m| m.text.clone())
        .collect();
    assert!(messages.is_empty(), "{messages:#?}");

    // As DLLs do banco usado vão para o lado do programa, sem trocar as que já estão lá
    let project = window.view.workspace.project.clone().unwrap();
    let clients = dir.join("clientes");
    for (bank, file) in [("postgresql", "libpq.dll"), ("postgresql", "leia.txt"), ("firebird", "fbclient.dll")] {
        std::fs::create_dir_all(clients.join(bank)).unwrap();
        std::fs::write(clients.join(bank).join(file), bank).unwrap();
    }
    assert!(copy_beside(&project, &clients).is_empty(), "este projeto usa o SQLite");
    std::fs::write(dir.join("unit1.lfm"), "Database = dkPostgreSQL").unwrap();
    assert_eq!(copy_beside(&project, &clients).len(), 1);
    let beside = project.executable.with_file_name("libpq.dll");
    assert!(beside.is_file());
    assert!(!beside.with_file_name("fbclient.dll").exists() && !beside.with_file_name("leia.txt").exists());
    std::fs::write(&beside, "da pessoa").unwrap();
    assert!(copy_beside(&project, &clients).is_empty());
    assert_eq!(std::fs::read_to_string(&beside).unwrap(), "da pessoa");
    // Remover o pacote vale também depois de abrir a IDE de novo
    window.run(Command::UninstallPackage("PasCraftDatabase".into()));
    drop(window);
    let window = Window::with_list(&dir.join("config"), None);
    assert!(!window.view.workspace.packages.is_installed("PasCraftDatabase"));
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Depois de apagar os componentes, as units deles podem sair, e o pacote não enche a tela de avisos.
#[test]
fn units_left_by_deleted_components_can_go() {
    let (mut window, dir) = project("sem uso");
    window.add("TPcConnection", 40.0, 40.0);
    window.add("TPcQuery", 120.0, 40.0);
    window.add("TDataSource", 200.0, 40.0);
    for name in ["DataSource1", "PcQuery1", "PcConnection1"] {
        window.run(Command::Design(Action::Delete(name.into())));
    }
    window.run(Command::ShowForm(false));
    assert!(window.code().contains("PasCraftDB"), "{}", window.code());
    // Apagados antes de salvar: o projeto ainda precisa do pacote para achar a unit
    window.run(Command::Build);
    let hints: Vec<_> = window.view.workspace.messages.iter().filter(|m| m.severity != Severity::Info).collect();
    assert!(hints.iter().all(|m| m.text.contains("not used in Unit1")), "{hints:#?}");
    window.view.workspace.refresh_units(true);
    let start = Instant::now();
    while window.document().unused.len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(50), "{:?}", window.document().unused);
        std::thread::sleep(Duration::from_millis(20));
        window.frame(vec![]);
    }
    assert_eq!(window.document().unused, ["PasCraftDB", "DB"]);
    window.run(Command::RemoveUnused(None));
    assert!(window.code().contains("Graphics, Dialogs;"), "{}", window.code());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// A senha funciona no Inspetor, mas não aparece.
#[test]
fn the_inspector_hides_the_password() {
    let (mut window, dir) = project("senha");
    window.add("TPcConnection", 40.0, 40.0);
    press(&mut window, "Filtrar");
    window.type_text("password");
    window.set("SavePassword", "True");
    window.set("Password", "segredo");
    assert!(shows(&mut window, "•••••••") && !shows(&mut window, "segredo"));
    // Digitar por cima também não mostra, e o valor certo vai para o formulário
    press(&mut window, "•••••••");
    window.key_with(egui::Key::A, egui::Modifiers::COMMAND);
    window.type_text("outra");
    assert!(shows(&mut window, "•••••") && !shows(&mut window, "outra"));
    window.key(egui::Key::Enter);
    window.settle();
    assert!(window.lfm().contains("Password = 'outra'"), "{}", window.lfm());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O formulário abre o banco antes de o código informar a senha: a IDE avisa antes de executar.
#[test]
fn warns_when_the_form_opens_without_the_password() {
    let (mut window, dir) = project("falta a senha");
    window.add("TPcConnection", 40.0, 40.0);
    window.set("Database", "dkPostgreSQL");
    window.set("HostName", "servidor");
    window.add("TPcQuery", 120.0, 40.0);
    window.set("Connection", "PcConnection1");
    let warning = "PcQuery1 abre com o formulário";
    assert!(!shows(&mut window, warning));
    window.set("Active", "True");
    assert!(shows(&mut window, warning));
    window.set("Active", "False");
    assert!(!shows(&mut window, warning));
    window.set("Active", "True");
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    let found = messages.iter().find(|m| m.text.contains(warning)).expect("a compilação não avisou");
    assert_eq!(found.severity, Severity::Warning);
    let file = std::fs::read_to_string(found.file.as_ref().unwrap()).unwrap();
    assert!(file.lines().nth(found.line - 1).unwrap().contains("PcQuery1: TPcQuery"));
    // Só avisa: o servidor pode não pedir senha
    assert!(messages.iter().all(|m| m.severity != Severity::Error), "{messages:#?}");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
