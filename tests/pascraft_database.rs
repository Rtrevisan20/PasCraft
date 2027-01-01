//! Compila e roda os testes em Pascal dos componentes de banco de dados (componentes/CraftDAC/testes).

mod common;

use std::path::{Path, PathBuf};
use std::process;
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use eframe::egui::{self, Event, Key, Modifiers};
use pascraft::controller::pascraft_client_libraries::copy_beside;
use pascraft::model::pascraft_layout::{Desk, Panel};
use pascraft::controller::pascraft_designer::Action;
use pascraft::controller::pascraft_host_build::{find_fpc, fpc_command};
use pascraft::controller::pascraft_lazarus::lazarus_dir;
use pascraft::model::pascraft_folders::expand_lazarus;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_fields::{DATA, LOOKUP, NewField, TYPES};
use pascraft::model::pascraft_messages::Severity;

/// Compila um dos programas de teste, roda e devolve a saída, que não pode ter falhas.
fn run(program: &str, folder: &str) -> (String, u32) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("componentes/CraftDAC");
    let out = temp_dir(folder);
    std::fs::create_dir_all(&out).unwrap();
    let bin = find_fpc(&lazarus_dir()).unwrap();
    let lazarus = lazarus_dir();
    let lcl = [
        "$(LazarusDir)/lcl/units/x86_64-win64/win32",
        "$(LazarusDir)/lcl/units/x86_64-win64",
        "$(LazarusDir)/components/lazutils/lib/x86_64-win64",
        "$(LazarusDir)/components/freetype/lib/x86_64-win64",
        "$(LazarusDir)/packager/units/x86_64-win64",
    ];
    let compiled = fpc_command(&bin, "fpc.exe")
        .unwrap()
        .args(["-O1", "-gl", "-vew"])
        .args(lcl.map(|folder| format!("-Fu{}", expand_lazarus(folder, &lazarus))))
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

/// Precisa de servidores rodando: componentes/CraftDAC/testes/TesteServidores.lpr diz como indicá-los.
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
    assert!(total >= 7, "{text}");
}

#[test]
fn the_monitor_passes_its_own_tests() {
    let (text, total) = run("TesteMonitor", "monitor");
    assert!(total >= 8, "{text}");
}

#[test]
fn the_script_passes_its_own_tests() {
    let (text, total) = run("TesteScript", "script");
    assert!(total >= 17, "{text}");
}

#[test]
fn the_table_passes_its_own_tests() {
    let (text, total) = run("TesteTabela", "tabela");
    assert!(total >= 12, "{text}");
}

#[test]
fn the_memory_table_passes_its_own_tests() {
    let (text, total) = run("TesteMemoria", "memória");
    assert!(total >= 19, "{text}");
}

/// Os campos são criados no Inspetor, e a grade já mostra as colunas no designer.
#[test]
fn builds_a_memory_table_in_the_ide() {
    let (mut window, dir) = project("tabela na memória");
    window.add("TCDMemTable", 40.0, 40.0);
    window.set("Active", "True");
    assert!(window.designer().message.contains("não tem campos"), "{}", window.designer().message);
    let field = |window: &mut Window, index: usize| {
        window.run(Command::Design(Action::EditItem {
            name: "CDMemTable1".into(),
            prop: "FieldDefs".into(),
            step: "add",
            index,
        }));
        assert_eq!(window.designer().message, "");
    };
    // Um campo novo já nasce pronto, como texto
    field(&mut window, 0);
    assert!(window.lfm().contains("Name = 'Campo1'"), "{}", window.lfm());
    window.set("FieldDefs.0.Name", "Produto");
    window.set("Active", "True");
    assert_eq!(window.designer().message, "");
    // Com a tabela aberta, os campos continuam podendo mudar
    field(&mut window, 1);
    window.set("FieldDefs.1.Name", "Valor");
    window.set("FieldDefs.1.DataType", "ftCurrency");
    assert_eq!(window.designer().message, "");
    window.set("IndexFieldNames", "Valor desc");
    let lfm = window.lfm();
    for text in ["Name = 'Produto'", "DataType = ftCurrency", "Active = True", "IndexFieldNames = 'Valor DESC'"] {
        assert!(lfm.contains(text), "{text}: {lfm}");
    }
    // O tamanho de texto saiu junto com o tipo, e nada interno foi para o formulário
    assert_eq!(lfm.matches("Size = 50").count(), 1, "{lfm}");
    assert!(!lfm.contains("CUSTOM_ORDER") && !lfm.contains("TStringField"), "{lfm}");

    window.add("TDataSource", 90.0, 40.0);
    window.set("DataSet", "CDMemTable1");
    window.add("TDBGrid", 40.0, 100.0);
    window.set("DataSource", "DataSource1");
    assert_eq!(window.designer().message, "");
    let lfm = window.lfm();
    assert!(lfm.contains("DBGrid1: TDBGrid") && lfm.contains("DataSource = DataSource1"), "{lfm}");
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().all(|m| m.severity == Severity::Info), "{messages:#?}");
    assert!(window.code().contains("CraftDAC.MemTable"));

    opens_and_stays(&window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// O programa abre sem mensagem de erro.
fn opens_and_stays(window: &Window) {
    let exe = window.view.workspace.project.as_ref().unwrap().executable.clone();
    let mut program = process::Command::new(&exe).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let ended = program.try_wait().unwrap();
    let _ = program.kill();
    let _ = program.wait();
    assert!(ended.is_none(), "{ended:?}");
}

/// Os itens ligados ao pedido e o valor inicial de um campo, tudo pelo Inspetor.
#[test]
fn links_the_items_to_the_order() {
    let (mut window, dir) = project("pedido com itens");
    for (at, class) in ["TCDMemTable", "TCDMemTable", "TCDQuery", "TDataSource"].into_iter().enumerate() {
        window.add(class, 40.0 + 60.0 * at as f32, 40.0);
    }
    window.set("DataSet", "CDMemTable1");
    let mut add = |table: &str, names: &[&str]| {
        let items = names
            .iter()
            .map(|name| NewField {
                field: name.to_string(),
                component: format!("{table}{name}"),
                data_type: "ftInteger".into(),
                kind: DATA.into(),
                ..Default::default()
            })
            .collect();
        window.run(Command::Design(Action::AddFields { table: table.into(), items }));
        window.settle();
        assert_eq!(window.designer().message, "");
    };
    add("CDMemTable1", &["Id"]);
    add("CDMemTable2", &["Pedido", "Quantidade"]);
    let mut select = |name: &str, values: &[(&str, &str)]| {
        window.run(Command::Design(Action::Select(name.into())));
        window.settle();
        for (prop, value) in values {
            window.set(prop, value);
            assert_eq!(window.designer().message, "", "{prop}");
        }
    };
    let link = [
        ("MasterSource", "DataSource1"),
        ("MasterFields", "Id"),
        ("DetailFields", "Pedido"),
        ("UpdateQuery", "CDQuery1"),
        ("Active", "True"),
    ];
    select("CDMemTable2", &link);
    select("CDMemTable1", &[("UpdateQuery", "CDQuery1"), ("Active", "True")]);
    select("CDMemTable2Quantidade", &[("DefaultExpression", "1")]);
    let lfm = window.lfm();
    for text in [
        "MasterSource = DataSource1",
        "MasterFields = 'Id'",
        "DetailFields = 'Pedido'",
        "UpdateQuery = CDQuery1",
        "DefaultExpression = '1'",
    ] {
        assert!(lfm.contains(text), "{text}: {lfm}");
    }
    assert!(!lfm.contains("Filtered"), "{lfm}");
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().all(|m| m.severity == Severity::Info), "{messages:#?}");
    opens_and_stays(&window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Um campo de cada tipo e um que vem de outra tabela, no designer e no programa.
#[test]
fn creates_every_type_of_field() {
    let (mut window, dir) = project("tipos de campo");
    window.add("TCDMemTable", 40.0, 40.0);
    window.add("TCDMemTable", 140.0, 40.0);
    let field = |table: &str, name: &str, data_type: &str, size: i32| NewField {
        field: name.into(),
        component: format!("{table}{name}"),
        data_type: data_type.into(),
        size,
        kind: DATA.into(),
        ..Default::default()
    };
    let add = |window: &mut Window, table: &str, items: Vec<NewField>| {
        window.run(Command::Design(Action::AddFields { table: table.into(), items }));
        window.settle();
    };
    let items: Vec<_> = TYPES.iter().map(|(t, _, size)| field("CDMemTable1", &t[2..], t, *size)).collect();
    let count = items.len();
    add(&mut window, "CDMemTable1", items);
    assert_eq!(window.designer().message, "");
    add(&mut window, "CDMemTable2", vec![field("CDMemTable2", "Codigo", "ftInteger", 0), field("CDMemTable2", "Nome", "ftString", 30)]);
    // Um erro no segundo não deixa o primeiro pela metade
    add(&mut window, "CDMemTable2", vec![field("CDMemTable2", "Novo", "ftInteger", 0), field("CDMemTable2", "nome", "ftString", 30)]);
    assert!(window.designer().message.contains("já tem um campo"), "{}", window.designer().message);
    assert!(!window.lfm().contains("CDMemTable2Novo"));
    let lookup = NewField {
        kind: LOOKUP.into(),
        keys: "Integer".into(),
        source: "CDMemTable2".into(),
        source_keys: "Codigo".into(),
        result: "Nome".into(),
        ..field("CDMemTable1", "Cidade", "ftString", 30)
    };
    add(&mut window, "CDMemTable1", vec![lookup]);
    for table in ["CDMemTable2", "CDMemTable1"] {
        window.run(Command::Design(Action::Select(table.into())));
        window.settle();
        window.set("Active", "True");
        assert_eq!(window.designer().message, "");
    }
    let lfm = window.lfm();
    assert!(lfm.contains("LookupDataSet = CDMemTable2") && lfm.contains("FieldKind = fkLookup"), "{lfm}");
    let table = window.designer().design.find("CDMemTable1").unwrap();
    assert_eq!(table.fields.as_ref().unwrap().len(), count + 1);

    // Desfazer a troca do nome da tabela devolve os dos campos, no formulário e no código
    let before = (window.lfm(), window.code());
    window.set("Name", "Itens");
    assert!(window.code().contains("ItensCidade: TStringField"), "{}", window.code());
    window.run(Command::Design(Action::Undo));
    window.settle();
    assert_eq!((window.lfm(), window.code()), before);

    // Apagar vários de uma vez, com a tabela aberta
    window.run(Command::Design(Action::Delete("CDMemTable1Blob,CDMemTable1Memo".into())));
    window.settle();
    assert_eq!(window.designer().message, "");
    assert!(!window.code().contains("CDMemTable1Memo") && window.lfm().contains("Active = True"), "{}", window.lfm());

    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().all(|m| m.severity == Severity::Info), "{messages:#?}\n{}", window.code());
    opens_and_stays(&window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// A janela dos campos, com o teclado e o mouse: cada campo é um componente do formulário.
#[test]
fn edits_the_fields_in_their_window() {
    let (mut window, dir) = project("campos");
    window.add("TCDMemTable", 40.0, 40.0);
    let icon = window.at(50.0, 50.0);
    let click = |window: &mut Window, text: &str| {
        let at = window.find_text(text).unwrap_or_else(|| panic!("{text} não está na tela"));
        window.click(at);
        window.settle();
    };
    window.double_click(icon);
    window.settle();
    assert!(window.find_text("Form1.CDMemTable1").is_some());

    // O nome do componente acompanha o do campo, com o da tabela na frente
    click(&mut window, "Novo campo");
    window.type_text("Preço");
    assert!(window.find_text("CDMemTable1Preco").is_some());
    // Um clique fora não fecha nem perde o que foi digitado
    window.click(egui::pos2(5.0, 700.0));
    window.settle();
    assert!(window.find_text("CDMemTable1Preco").is_some());
    click(&mut window, "OK");
    assert!(window.find_text("Escolha o tipo do campo.").is_some());
    let at = window.find_text("Tipo:").unwrap();
    window.click(at + egui::vec2(180.0, 0.0));
    click(&mut window, "Dinheiro (Currency)");
    click(&mut window, "OK");
    assert_eq!(window.designer().message, "");
    assert!(window.find_text("Novo campo de").is_none());
    let lfm = window.lfm();
    assert!(lfm.contains("    object CDMemTable1Preco: TCurrencyField"), "{lfm}");
    assert!(window.code().contains("    CDMemTable1Preco: TCurrencyField;"), "{}", window.code());
    assert_eq!(window.designer().design.selected, "CDMemTable1Preco");

    // Cancelar e Esc fecham sem criar nada
    for escape in [false, true] {
        click(&mut window, "Novo campo");
        assert!(window.find_text("Novo campo de CDMemTable1").is_some());
        if escape {
            window.key(Key::Escape);
            window.settle();
        } else {
            click(&mut window, "Cancelar");
        }
        assert!(window.find_text("Novo campo de CDMemTable1").is_none());
        assert!(window.find_text("Form1.CDMemTable1").is_some());
    }
    assert_eq!(window.lfm(), lfm);

    // Ctrl+N na lista é um campo novo, e não uma unit nova
    window.key_with(Key::N, Modifiers::COMMAND);
    window.settle();
    window.type_text("Nome");
    let at = window.find_text("Tipo:").unwrap();
    window.click(at + egui::vec2(180.0, 0.0));
    click(&mut window, "Texto (String)");
    window.key(Key::Enter);
    window.settle();
    assert!(window.lfm().contains("object CDMemTable1Nome: TStringField"), "{}", window.lfm());

    // Com a tabela aberta, os campos continuam mudando
    window.run(Command::Design(Action::Select("CDMemTable1".into())));
    window.settle();
    window.set("Active", "True");
    assert_eq!(window.designer().message, "");
    window.run(Command::Design(Action::Select("CDMemTable1Nome".into())));
    window.settle();
    window.set("Size", "30");
    window.set("FieldName", "Produto");
    assert_eq!(window.designer().message, "");
    click(&mut window, "↑");
    let lfm = window.lfm();
    assert!(lfm.find("CDMemTable1Nome") < lfm.find("CDMemTable1Preco"), "{lfm}");
    assert!(lfm.contains("Active = True") && lfm.contains("Size = 30"), "{lfm}");
    // Nada em dobro: o que está nos campos não vai também como definição
    assert!(!lfm.contains("FieldDefs = <    \r\n"), "{lfm}");

    // O nome da tabela vai para os campos, no formulário e no código
    window.run(Command::Design(Action::LinkEvent {
        name: "CDMemTable1Preco".into(),
        prop: "OnChange".into(),
        method: String::new(),
    }));
    window.settle();
    window.run(Command::ShowForm(true));
    window.run(Command::Design(Action::Select("CDMemTable1".into())));
    window.settle();
    window.set("Name", "Itens");
    let (lfm, code) = (window.lfm(), window.code());
    for text in ["Itens: TCDMemTable", "ItensPreco: TCurrencyField", "ItensNome: TStringField"] {
        assert!(lfm.contains(text) && code.contains(text), "{text}: {lfm}\n{code}");
    }
    assert!(!lfm.contains("CDMemTable1") && !code.contains("CDMemTable1"), "{lfm}\n{code}");
    assert!(code.contains("TForm1.ItensPrecoChange"), "{code}");
    assert!(window.find_text("Form1.Itens").is_some());

    // Copiar e colar na mesma tabela cria outro, e apagar tira do código
    let text = window.designer().fields_text(&["ItensNome".to_owned()]);
    click(&mut window, "Produto");
    window.frame(vec![Event::Paste(text)]);
    window.settle();
    assert!(window.code().contains("ItensProduto2: TStringField;"), "{}", window.code());
    window.key(Key::Delete);
    window.settle();
    assert_eq!(window.designer().message, "");
    assert!(!window.code().contains("ItensProduto2") && window.code().contains("ItensNome"), "{}", window.code());
    assert!(window.lfm().contains("Active = True"), "{}", window.lfm());

    // O que foi criado no Inspetor também vira campo
    window.run(Command::Design(Action::EditItem {
        name: "Itens".into(),
        prop: "FieldDefs".into(),
        step: "add",
        index: 0,
    }));
    window.settle();
    click(&mut window, "Adicionar todos");
    assert_eq!(window.designer().message, "");
    assert!(window.code().contains("ItensCampo"), "{}", window.code());

    window.add("TCDQuery", 200.0, 40.0);
    window.run(Command::Design(Action::Undo));
    window.settle();
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().all(|m| m.severity == Severity::Info), "{messages:#?}\n{}", window.code());
    opens_and_stays(&window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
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

/// O script usa a janela de SQL, sem o botão de teste: nem todo banco desfaz um CREATE ou um DROP.
#[test]
fn edits_and_compiles_a_script_in_the_ide() {
    let (mut window, dir) = project("banco script");
    window.add("TCDConnection", 10.0, 10.0);
    window.add("TCDScript", 50.0, 10.0);
    window.set("Connection", "CDConnection1");
    press(&mut window, "Editar SQL...");
    assert!(shows(&mut window, "SQL de CDScript1") && shows(&mut window, "Abrir arquivo..."));
    assert!(window.find_text("Executar SQL").is_none());
    let editor = egui::Id::unique("sql editor");
    window.ctx.memory_mut(|m| m.request_focus(editor));
    window.type_text("create table x (a int); insert into x values (1);");
    press(&mut window, "OK");
    let lfm = window.lfm();
    assert!(lfm.contains("CDScript1: TCDScript") && lfm.contains("create table x (a int); insert"), "{lfm}");
    // O que é padrão não vai para o formulário
    assert!(!lfm.contains("UseTransaction"), "{lfm}");
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().all(|m| m.severity == Severity::Info), "{messages:#?}");
    assert!(window.code().contains("CraftDAC.Script"), "{}", window.code());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// A tabela é escolhida em uma lista, e o programa a abre em uma grade.
#[test]
fn chooses_a_table_in_the_ide() {
    let (mut window, dir) = project("banco tabela");
    let file = dir.join("ação.db");
    std::fs::copy(database_with_a_table(), &file).unwrap();
    window.add("TCDConnection", 10.0, 10.0);
    window.set("DatabaseName", &file.to_string_lossy());
    window.add("TCDTable", 50.0, 10.0);
    window.set("Connection", "CDConnection1");
    // O que ele mesmo escreve não aparece no Inspetor
    let names: Vec<_> = window.designer().design.props.iter().map(|p| p.name.clone()).collect();
    assert!(names.iter().any(|n| n == "TableName") && names.iter().any(|n| n == "IndexFieldNames"), "{names:?}");
    assert!(!names.iter().any(|n| n.contains("SQL") || n == "Params" || n == "Transaction"), "{names:?}");
    press(&mut window, "Escolher tabela...");
    let start = Instant::now();
    while window.find_text("cliente").is_none() {
        assert!(start.elapsed() < Duration::from_secs(50), "as tabelas não apareceram");
        std::thread::sleep(Duration::from_millis(20));
    }
    press(&mut window, "cliente");
    press(&mut window, "OK");
    window.set("Active", "True");
    let lfm = window.lfm();
    assert!(lfm.contains("TableName = 'cliente'") && lfm.contains("Active = True"), "{lfm}");
    assert!(!lfm.contains("SQL.Strings") && !lfm.contains("Params"), "{lfm}");
    window.add("TDataSource", 90.0, 10.0);
    window.set("DataSet", "CDTable1");
    window.add("TDBGrid", 40.0, 100.0);
    window.set("DataSource", "DataSource1");
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().all(|m| m.severity == Severity::Info), "{messages:#?}");
    assert!(window.code().contains("CraftDAC.Table"), "{}", window.code());
    opens_and_stays(&window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Os campos de uma consulta vêm do banco, mesmo com parâmetros, e o programa a abre com eles.
#[test]
fn takes_the_fields_of_a_query_from_the_database() {
    let (mut window, dir) = project("banco campos");
    let file = dir.join("ação.db");
    std::fs::copy(database_with_a_table(), &file).unwrap();
    window.add("TCDQuery", 50.0, 10.0);
    press(&mut window, "Campos...");
    assert!(shows(&mut window, "Escolha a conexão em Connection primeiro."));
    window.add("TCDConnection", 10.0, 10.0);
    window.set("DatabaseName", &file.to_string_lossy());
    window.run(Command::Design(Action::Select("CDQuery1".into())));
    window.settle();
    window.set("Connection", "CDConnection1");
    assert!(shows(&mut window, "Escreva o SQL primeiro."));
    let wait = |window: &mut Window, text: &str| {
        let start = Instant::now();
        while !shows(window, text) {
            assert!(start.elapsed() < Duration::from_secs(50), "{text} não apareceu");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    // Um erro do banco aparece, e outro SQL busca de novo
    window.set("SQL", "select * from nada");
    wait(&mut window, "no such table");
    window.set("SQL", "select c.*, 'a:b' as fixo from cliente c where c.nome <> :nome or :nome is null limit :max");
    wait(&mut window, "campos só no banco");
    assert!(!shows(&mut window, "no such table"));
    let lfm = window.lfm();
    assert!(!lfm.contains("object CDQuery1nome") && !lfm.contains("Active"), "{lfm}");
    press(&mut window, "Adicionar todos");
    window.settle();
    assert_eq!(window.designer().message, "");
    let lfm = window.lfm();
    assert!(lfm.contains("object CDQuery1nome: TMemoField") && lfm.contains("object CDQuery1fixo: "), "{lfm}");
    assert!(!shows(&mut window, "campos só no banco"));
    assert!(window.code().contains("CDQuery1nome: TMemoField;"), "{}", window.code());

    // Um campo apagado volta a ser oferecido
    window.run(Command::Design(Action::Delete("CDQuery1fixo".into())));
    window.settle();
    assert!(shows(&mut window, "1 campo só no banco"));
    window.run(Command::Design(Action::Select("CDQuery1".into())));
    window.settle();
    window.set("SQL", "select * from cliente");
    window.set("Active", "True");
    window.add("TDataSource", 90.0, 10.0);
    window.set("DataSet", "CDQuery1");
    window.add("TDBGrid", 40.0, 100.0);
    window.set("DataSource", "DataSource1");
    // Uma tabela tem a mesma janela
    window.add("TCDTable", 10.0, 60.0);
    window.set("Connection", "CDConnection1");
    window.set("TableName", "cliente");
    press(&mut window, "Campos...");
    wait(&mut window, "só no banco");
    press(&mut window, "Adicionar todos");
    window.settle();
    assert!(window.lfm().contains("object CDTable1nome: TMemoField"), "{}", window.lfm());
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(messages.iter().all(|m| m.severity == Severity::Info), "{messages:#?}");
    opens_and_stays(&window);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Passar valores na chamada não enche as mensagens de avisos, e a lista mostra cada forma de chamar.
#[test]
fn values_in_the_call_compile_without_notes() {
    let (mut window, dir) = project("banco valores");
    window.add("TCDConnection", 10.0, 10.0);
    window.add("TCDQuery", 50.0, 10.0);
    window.run(Command::ShowForm(false));
    let code = window.code().replace(
        "end.",
        "procedure Teste;\nbegin\n  Form1.CDConnection1.Execute('delete from x where a = :a', [12.50]);\n  \
         Form1.CDQuery1.Open('select :a, :b', [3, 'x']);\nend;\n\nend.",
    );
    let unit = window.view.workspace.documents.iter_mut().find(|d| d.name() == "unit1.pas").unwrap();
    unit.buffer.select_all();
    unit.buffer.insert(&code);
    window.run(Command::Compile);
    window.settle();
    let notes: Vec<_> = window.view.workspace.messages.iter().filter(|m| m.text.contains("inlined")).collect();
    assert!(notes.is_empty(), "{notes:#?}");
    assert!(shows_compiled(&window), "{:#?}", window.view.workspace.messages);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

fn shows_compiled(window: &Window) -> bool {
    window.view.workspace.messages.iter().any(|m| m.text.starts_with("Compilado em"))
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
    for class in ["TCDConnection", "TCDQuery", "TCDTable", "TCDMemTable", "TCDScript", "TCDMonitor"] {
        let item = window.designer().palette.iter().find(|i| i.class == class);
        assert!(item.is_some_and(|i| !i.visual && i.page == "CraftDAC"), "{class}");
    }
    (window, dir)
}

#[test]
fn edits_the_connection_and_the_query_in_the_ide() {
    let (mut window, dir) = project("banco na ide");
    window.add("TCDConnection", 40.0, 40.0);
    press(&mut window, "Conexão...");
    press(&mut window, "dados.db, ao lado do programa");
    window.type_text("ação.db");
    // Um clique fora não perde o que foi digitado, aqui e no SQL
    window.click(egui::pos2(5.0, 700.0));
    assert!(shows(&mut window, "Conexão de CDConnection1"));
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

    window.add("TCDQuery", 120.0, 40.0);
    // Sem conexão, o SQL ainda pode ser escrito
    press(&mut window, "Editar SQL...");
    assert!(shows(&mut window, "Escolha a conexão em Connection"));
    window.key(Key::Escape);
    assert!(!shows(&mut window, "Escolha a conexão em Connection"));
    window.set("Connection", "CDConnection1");
    press(&mut window, "Editar SQL...");
    window.frame(vec![]);
    let id = egui::Id::unique("sql editor");
    window.ctx.memory_mut(|m| m.request_focus(id));
    window.type_text("select :a as um, 'água' as dois, null as tres");
    window.click(egui::pos2(5.0, 700.0));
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
    window.run(Command::Design(Action::Select("CDQuery1".into())));
    window.settle();
    assert!(prop(&window, "MasterSource") && prop(&window, "SQL") && prop(&window, "AfterScroll"));
    for name in ["DataSource", "Database", "Transaction"] {
        assert!(!prop(&window, name), "{name}");
    }
    choose(&mut window, "CDQuery1", "MasterSource", "DataSource1");
    assert!(window.lfm().contains("MasterSource = DataSource1"), "{}", window.lfm());
    choose(&mut window, "DataSource1", "DataSet", "CDQuery1");
    assert!(!window.lfm().contains("DataSet = CDQuery1"), "{}", window.lfm());
    let message = window.designer().message.clone();
    assert!(message.contains("CDQuery1 já usa DataSource1 em MasterSource"), "{message}");
    choose(&mut window, "CDQuery1", "MasterSource", "");
    assert!(!window.lfm().contains("MasterSource"), "{}", window.lfm());
    choose(&mut window, "DataSource1", "DataSet", "CDQuery1");
    assert!(window.lfm().contains("DataSet = CDQuery1"), "{}", window.lfm());
    // E o contrário também é explicado
    choose(&mut window, "CDQuery1", "MasterSource", "DataSource1");
    let message = window.designer().message.clone();
    assert!(message.contains("DataSource1 já usa CDQuery1 em DataSet"), "{message}");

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
    window.run(Command::UninstallPackage("CraftDAC".into()));
    drop(window);
    let window = Window::with_list(&dir.join("config"), None);
    assert!(!window.view.workspace.packages.is_installed("CraftDAC"));
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// Depois de apagar os componentes, as units deles podem sair, e o pacote não enche a tela de avisos.
#[test]
fn units_left_by_deleted_components_can_go() {
    let (mut window, dir) = project("sem uso");
    window.add("TCDConnection", 40.0, 40.0);
    window.add("TCDQuery", 120.0, 40.0);
    window.add("TCDMemTable", 160.0, 40.0);
    window.add("TDataSource", 200.0, 40.0);
    for name in ["DataSource1", "CDMemTable1", "CDQuery1", "CDConnection1"] {
        window.run(Command::Design(Action::Delete(name.into())));
    }
    window.run(Command::ShowForm(false));
    assert!(window.code().contains("CraftDAC.DB"), "{}", window.code());
    // Apagados antes de salvar: o projeto ainda precisa do pacote para achar a unit
    window.run(Command::Build);
    let hints: Vec<_> = window.view.workspace.messages.iter().filter(|m| m.severity != Severity::Info).collect();
    assert!(hints.iter().all(|m| m.text.contains("not used in Unit1")), "{hints:#?}");
    window.view.workspace.refresh_units(true);
    let start = Instant::now();
    while window.document().unused.len() < 3 {
        assert!(start.elapsed() < Duration::from_secs(50), "{:?}", window.document().unused);
        std::thread::sleep(Duration::from_millis(20));
        window.frame(vec![]);
    }
    assert_eq!(window.document().unused, ["CraftDAC.DB", "CraftDAC.MemTable", "DB"]);
    window.run(Command::RemoveUnused(None));
    assert!(window.code().contains("Graphics, Dialogs;"), "{}", window.code());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

/// A senha funciona no Inspetor, mas não aparece.
#[test]
fn the_inspector_hides_the_password() {
    let (mut window, dir) = project("senha");
    window.add("TCDConnection", 40.0, 40.0);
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
    window.add("TCDConnection", 40.0, 40.0);
    window.set("Database", "dkPostgreSQL");
    window.set("HostName", "servidor");
    window.add("TCDQuery", 120.0, 40.0);
    window.set("Connection", "CDConnection1");
    let warning = "CDQuery1 abre com o formulário";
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
    assert!(file.lines().nth(found.line - 1).unwrap().contains("CDQuery1: TCDQuery"));
    // Só avisa: o servidor pode não pedir senha
    assert!(messages.iter().all(|m| m.severity != Severity::Error), "{messages:#?}");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
