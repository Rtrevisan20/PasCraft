//! Os menus e as opções do projeto: ícone, versão, compilador e pastas.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command as Process;

use common::{Window, temp_dir};
use pascraft::model::pascraft_project::ProjectKind;
use pascraft::controller::pascraft_workspace::{Command, IconChange};
use pascraft::model::pascraft_messages::Severity;

fn click(window: &mut Window, text: &str) {
    let place = window.find_text(text).unwrap_or_else(|| panic!("não achei {text}"));
    window.click(place);
}

fn menu(window: &mut Window, menu: &str, item: &str) {
    click(window, menu);
    click(window, item);
}

fn compile(window: &mut Window) {
    window.run(Command::Compile);
    window.settle();
    let messages = &window.view.workspace.messages;
    assert!(!messages.iter().any(|m| m.severity == Severity::Error), "{messages:?}");
}

/// O que o Windows lê do programa pronto.
fn version(exe: &Path) -> String {
    let script = "$v = (Get-Item -LiteralPath $env:ALVO).VersionInfo; [Console]::OutputEncoding = \
                  [Text.Encoding]::UTF8; \"$($v.FileVersionRaw)|$($v.FileVersion)|$($v.ProductVersion)|\
                  $($v.ProductName)|$($v.CompanyName)\"; Add-Type -AssemblyName System.Drawing; \
                  $i = [Drawing.Icon]::ExtractAssociatedIcon($env:ALVO).ToBitmap(); \
                  $i.GetPixel($i.Width / 2, $i.Height / 2).Name";
    let output = Process::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .env("ALVO", exe)
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

#[test]
fn the_program_gets_the_icon_and_the_version() {
    let dir = temp_dir("opções do projeto");
    let mut window = Window::new_project(&dir);
    // Uma imagem toda verde
    let mut bmp = b"BM".to_vec();
    let size = 256u32 * 256 * 3;
    for n in [54 + size, 0, 54, 40, 256, 256, 1 | 24 << 16, 0, size, 0, 0, 0, 0] {
        bmp.extend(n.to_le_bytes());
    }
    bmp.extend([0u8, 200, 0].repeat(256 * 256));
    fs::write(dir.join("figura.bmp"), bmp).unwrap();

    menu(&mut window, "Projeto", "Opções do projeto...");
    assert!(window.find_text("Nome do programa").is_some());
    let draft = window.view.project_options.draft.as_mut().unwrap();
    draft.settings.title = "Loja d'Água".into();
    draft.settings.has_icon = true;
    draft.icon = IconChange::From(dir.join("figura.bmp"));
    draft.folders.fill(".".into());
    draft.exe_name = "loja".into();
    draft.settings.use_version = true;
    draft.settings.auto_build = true;
    draft.settings.version = [2, 1, 0, 6];
    draft.settings.texts[0] = "Loja & Cia".into();
    draft.settings.texts[3] = "Ação Ltda".into();
    draft.settings.checks[1] = true;
    draft.settings.dpi = "True/PM_V2".into();
    draft.units.push("comum".into());
    window.settle();
    for page in ["Versão", "Compilador", "Pastas", "Aplicativo"] {
        click(&mut window, page);
    }
    click(&mut window, "Salvar opções");
    assert_eq!(window.view.workspace.status, "Opções do projeto salvas.");
    assert!(window.view.project_options.draft.is_none());
    let program = fs::read_to_string(dir.join("demo.lpr")).unwrap();
    assert!(program.contains("Application.Title:='Loja d''Água';"), "{program}");

    compile(&mut window);
    let exe = dir.join("loja.exe");
    assert_eq!(version(&exe), "2.1.0.7|2.1.0.7|2.1.0.7|Loja & Cia|Ação Ltda\nff00c800\n");
    compile(&mut window);
    assert!(version(&exe).starts_with("2.1.0.8|"), "cada Compilar é um número novo");
    let manifest = fs::read(&exe).unwrap();
    let has = |text: &[u8]| manifest.windows(text.len()).any(|w| w == text);
    assert!(has(b"PerMonitorV2") && has(b"Common-Controls"));
    starts(&exe);

    // Um .ico com todos os quadros em PNG
    let settings = window.view.workspace.settings().unwrap();
    let icon = IconChange::From("imagens/icone/pascraft.ico".into());
    window.run(Command::SetProject(Box::new(settings), icon));
    compile(&mut window);
    starts(&exe);

    // Tirar a versão e o ícone
    let mut settings = window.view.workspace.settings().unwrap();
    assert_eq!((settings.version[3], settings.unit_paths.as_str()), (9, "comum"));
    (settings.has_icon, settings.use_version) = (false, false);
    window.run(Command::SetProject(Box::new(settings), IconChange::Keep));
    compile(&mut window);
    assert!(!version(&exe).contains("Loja") && !version(&exe).contains("ff00c800"));
}

#[test]
fn closing_the_project_goes_back_to_the_start() {
    let dir = temp_dir("fecha o projeto");
    let mut window = Window::with_config(&dir.join("config"));
    window.settle();
    assert!(window.find_text("Boas-vindas").is_some());
    window.run(Command::NewProject(dir.join("demo.lpi"), ProjectKind::Window));
    window.settle();
    assert!(window.find_text("Boas-vindas").is_none(), "abrir um projeto fecha a aba");

    menu(&mut window, "Exibir", "Página de boas-vindas");
    assert!(window.find_text("Boas-vindas").is_some(), "pelo menu ela volta");
    let unit = window.find_text("unit1.pas").unwrap();
    window.click(unit);

    menu(&mut window, "Exibir", "Código");
    assert!(!window.document().show_form);
    window.type_text("x");
    menu(&mut window, "Editar", "Desfazer");
    assert!(!window.view.workspace.any_modified());
    menu(&mut window, "Editar", "Procurar...");
    assert!(window.view.find.open);
    menu(&mut window, "Exibir", "Histórico do arquivo");
    let empty = "Ainda não há versões deste arquivo.\nCada vez que você salvar, uma fica guardada aqui.";
    assert!(window.find_text(empty).is_some());
    menu(&mut window, "Ferramentas", "Opções da IDE...");
    assert!(window.view.options.open);
    window.view.options.open = false;
    window.settle();

    menu(&mut window, "Arquivo", "Fechar projeto");
    let workspace = &window.view.workspace;
    assert!(workspace.project.is_none() && workspace.documents.is_empty());
    assert!(window.find_text("Boas-vindas").is_some());
    window.run(Command::Open(dir.join("demo.lpi")));
    window.settle();
    assert!(window.find_text("Boas-vindas").is_none());
}

/// Um ícone que a LCL não lê só aparece ao executar: o programa fecha na hora.
fn starts(exe: &Path) {
    let mut program = Process::new(exe).spawn().unwrap();
    std::thread::sleep(std::time::Duration::from_secs(2));
    let ended = program.try_wait().unwrap();
    let _ = program.kill();
    let _ = program.wait();
    assert!(ended.is_none(), "{ended:?}");
}

/// Alguns pontos do ícone, para comparar um programa com outro.
fn icon_of(file: &Path) -> String {
    let script = "Add-Type -AssemblyName System.Drawing; \
                  $i = [Drawing.Icon]::ExtractAssociatedIcon($env:ALVO).ToBitmap(); \
                  (0..15 | % { $i.GetPixel($_ * 2, 15).Name }) -join ' '";
    let output = Process::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .env("ALVO", file)
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

#[test]
fn creates_a_console_project_from_the_window() {
    let dir = temp_dir("novo projeto");
    let mut window = Window::new_project(&dir.join("antes"));
    compile(&mut window);
    starts(&dir.join("antes").join(r"win64\Debug\demo.exe"));
    window.view.workspace.options.options.projects = Some(dir.clone());
    let default = icon_of(Path::new("imagens/icone/pascraft.ico"));

    window.view.new_project.open(&window.view.workspace);
    window.settle();
    let draft = window.view.new_project.draft.as_mut().unwrap();
    assert_eq!((draft.name.as_str(), Path::new(&draft.folder)), ("project1", dir.as_path()));
    // Um nome que já existe não deixa criar
    draft.name = "antes".into();
    fs::write(dir.join("antes").join("antes.lpr"), "").unwrap();
    window.settle();
    click(&mut window, "Criar projeto");
    assert!(window.view.new_project.draft.is_some());

    window.view.new_project.draft.as_mut().unwrap().name = "ola".into();
    click(&mut window, "Programa de console");
    click(&mut window, "Criar projeto");
    window.settle();
    assert!(window.view.new_project.draft.is_none(), "{}", window.view.workspace.status);
    assert_eq!(window.document().name(), "ola.lpr");
    let project = window.view.workspace.project.as_ref().unwrap();
    assert!(!project.graphical && project.packages.is_empty());
    assert!(!dir.join("ola").join("unit1.pas").exists());

    compile(&mut window);
    let exe = dir.join("ola").join(r"win64\Debug\ola.exe");
    let output = Process::new(&exe).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout), "Meu primeiro programa.\r\n");
    assert_eq!(icon_of(&exe), default, "o ícone do PasCraft é o padrão");

    // Um projeto sem ícone: as opções mostram o padrão, e ele entra ao salvar
    let mut settings = window.view.workspace.settings().unwrap();
    settings.has_icon = false;
    window.run(Command::SetProject(Box::new(settings), IconChange::Keep));
    fs::remove_file(dir.join("ola").join("ola.ico")).unwrap();
    compile(&mut window);
    assert_ne!(icon_of(&exe), default);
    menu(&mut window, "Projeto", "Opções do projeto...");
    assert_eq!(window.view.project_options.draft.as_ref().unwrap().icon, IconChange::Default);
    click(&mut window, "Salvar opções");
    compile(&mut window);
    assert_eq!(icon_of(&exe), default);
    drop(window);
    fs::remove_dir_all(dir).unwrap();
}
