//! Plugins de verdade, compilados com o FPC e rodando em processos próprios.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{Window, temp_dir};
use pascraft::controller::pascraft_plugin_manager::PluginState;
use pascraft::controller::pascraft_workspace::Command;
use pascraft::model::pascraft_text::Pos;

fn wait(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let start = Instant::now();
    window.frame(vec![]);
    while !done(window) {
        let workspace = &window.view.workspace;
        let code = workspace.document().map(|d| d.buffer.text()).unwrap_or_default();
        let status = &workspace.status;
        let on_time = start.elapsed() < Duration::from_secs(20);
        assert!(on_time, "{what}: não aconteceu\n{status}\n{code}");
        std::thread::sleep(Duration::from_millis(10));
        window.frame(vec![]);
    }
}

fn state(window: &Window) -> &PluginState {
    &window.view.workspace.plugins.plugins[0].state
}

fn stopped(window: &Window) -> Option<&str> {
    match state(window) {
        PluginState::Stopped(reason) => Some(reason),
        _ => None,
    }
}

fn plugin(folder: &Path, body: &str) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    let source = format!("program teste;\n{{$mode objfpc}}{{$H+}}\nuses SysUtils, fpjson, PasCraftPlugin;\n{body}\n");
    std::fs::write(folder.join("teste.lpr"), source).unwrap();
    let file = folder.join("plugin.json");
    std::fs::write(&file, r#"{"name": "Teste", "program": "teste.lpr"}"#).unwrap();
    file
}

fn menu(window: &mut Window, index: usize) {
    let plugin = &window.view.workspace.plugins.plugins[0];
    let command =
        Command::PluginMenu { plugin: plugin.file.clone(), id: plugin.menu[index].id.clone() };
    window.run(command);
}

fn open(dir: &Path, text: &str) -> Window {
    let file = dir.join("texto.pas");
    std::fs::write(&file, text).unwrap();
    let mut window = Window::with_config(&dir.join("config"));
    window.run(Command::Open(file));
    window.settle();
    window
}

fn buffer(window: &mut Window) -> &mut pascraft::model::pascraft_text::TextBuffer {
    &mut window.view.workspace.documents[0].buffer
}

#[test]
fn the_example_edits_the_code() {
    let dir = temp_dir("plugin");
    let mut window = open(&dir, "é := 1;\nbanana := 2;\nação := 3;\nfim\n");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"plugins\organizar\plugin.json");
    window.run(Command::InstallPlugin(example.clone()));
    wait(&mut window, "abrir", |w| w.view.workspace.plugins.plugins[0].menu.len() == 2);

    buffer(&mut window).select(Pos::new(0, 0), Pos::new(3, 0));
    menu(&mut window, 1);
    let aligned = "é      := 1;\nbanana := 2;\nação   := 3;\nfim\n";
    wait(&mut window, "alinhar", |w| w.code() == aligned);
    menu(&mut window, 0);
    wait(&mut window, "ordenar", |w| w.code().starts_with("ação   := 3;\nbanana := 2;\n"));
    assert!(window.code().ends_with(";\nfim\n"), "{}", window.code());
    buffer(&mut window).undo();
    assert_eq!(window.code(), aligned, "um passo de desfazer");

    // O que a pessoa escreve antes da resposta não se perde
    buffer(&mut window).select(Pos::new(0, 0), Pos::new(3, 0));
    // Sem nenhum quadro no meio: a resposta só pode ser lida depois da mudança
    let command = Command::PluginMenu { plugin: example.clone(), id: "0".into() };
    window.view.workspace.run(command);
    buffer(&mut window).insert("novo");
    wait(&mut window, "recusar", |w| w.view.workspace.status.contains("mudou"));
    assert_eq!(window.code(), "novofim\n");

    // A lista fica guardada
    let mut other = Window::with_config(&dir.join("config"));
    wait(&mut other, "abrir de novo", |w| w.view.workspace.plugins.plugins[0].menu.len() == 2);
    drop(other);
    let folder = std::fs::read_dir(example.parent().unwrap()).unwrap().count();
    assert_eq!(folder, 2, "compilar não escreve na pasta do plugin");
    window.run(Command::RemovePlugin(example));
    assert!(window.view.workspace.plugins.plugins.is_empty());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_plugin_drives_the_ide_and_hears_from_it() {
    let dir = temp_dir("plugin eventos");
    let body = "procedure Event(const AEvent: String; AData: TJSONObject);\nbegin\n\
                if AEvent = 'built' then AddMessage('compilou: ' + AData.AsJSON, 'warning');\n\
                if AEvent = 'saved' then AddMessage('salvou');\nend;\n\
                procedure Go(const AContext: TPasCraftContext);\nbegin\n\
                ReplaceText(StringReplace(AContext.Text, 'X', 'Y', [rfReplaceAll]));\n\
                CompileProject;\nend;\n\
                begin\nOnEvent := @Event;\nAddCommand('Vai', @Go);\nRunPlugin;\nend.";
    let file = plugin(&dir.join("p"), body);

    let mut window = open(&dir, "program texto;\nbegin\n  WriteLn('X');\nend.\n");
    window.run(Command::InstallPlugin(file));
    wait(&mut window, "abrir", |w| w.view.workspace.plugins.plugins[0].menu.len() == 1);
    menu(&mut window, 0);
    let said = |w: &Window, text: &str| {
        w.view.workspace.messages.iter().any(|m| m.text.contains(text))
    };
    wait(&mut window, "compilar", |w| said(w, "compilou: {") && said(w, "true"));
    assert!(window.code().contains("'Y'"));
    assert!(dir.join("texto.exe").is_file());
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_bad_plugin_does_not_hurt_the_ide() {
    let dir = temp_dir("plugin defeito");
    let mut window = open(&dir, "abc\n");
    let folder = dir.join("p");
    let file = plugin(&folder, "begin\nNaoExiste;\nend.");
    window.run(Command::InstallPlugin(file.clone()));
    wait(&mut window, "não compilar", |w| stopped(w).is_some_and(|r| r.contains("NaoExiste")));

    let retry = |window: &mut Window, body: &str| {
        plugin(&folder, body);
        window.run(Command::RestartPlugin(file.clone()));
    };
    retry(&mut window, "begin\nWriteLn('isto não é json');\nFlush(Output);\nSleep(60000);\nend.");
    wait(&mut window, "recusar", |w| stopped(w).is_some_and(|r| r.contains("não entende")));
    retry(&mut window, "begin\nHalt(3);\nend.");
    wait(&mut window, "fechar", |w| stopped(w).is_some_and(|r| r.contains("fechou")));

    // Sem parar de falar: a janela continua respondendo
    retry(&mut window, "begin\nwhile True do AddMessage('x');\nend.");
    wait(&mut window, "falar", |w| w.view.workspace.messages.len() > 500);
    let start = Instant::now();
    for _ in 0..50 {
        window.frame(vec![]);
    }
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
    let start = window.code_at(0, 0);
    window.click(start);
    window.type_text("novo");
    assert_eq!(window.code(), "novoabc\n");
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
