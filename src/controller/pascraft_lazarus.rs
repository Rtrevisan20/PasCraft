//! Controller: acha a instalação do Lazarus, de onde vêm o compilador e a LCL.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::RwLock;

use super::pascraft_host_build::{CREATE_NO_WINDOW, find_fpc};
use crate::model::pascraft_build_modes::Platform;
use crate::model::pascraft_folders::{bundled_source, lcl};
use crate::model::pascraft_packages::TARGET;

const USUAL: &str = r"C:\lazarus";

/// A pasta em uso. None até alguém precisar dela.
static FOLDER: RwLock<Option<PathBuf>> = RwLock::new(None);

/// A pasta do Lazarus. Sem uma instalação, a pasta usual, para as mensagens de erro.
pub fn lazarus_dir() -> PathBuf {
    if let Some(folder) = FOLDER.read().ok().and_then(|f| f.clone()) {
        return folder;
    }
    find_lazarus()
}

/// Passa a usar o que vem com a IDE. Compilada do código, sem ele, serve um Lazarus instalado. A
/// variável é para os testes.
pub fn find_lazarus() -> PathBuf {
    let variable = || std::env::var_os("PASCRAFT_LAZARUS").map(PathBuf::from);
    let folder = variable()
        .or_else(bundled)
        .or_else(detect)
        .unwrap_or_else(|| USUAL.into());
    if let Ok(mut current) = FOLDER.write() {
        *current = Some(folder.clone());
    }
    folder
}

/// O Lazarus que vem com o PasCraft, com o compilador e a LCL em pastas separadas.
fn bundled() -> Option<PathBuf> {
    let folder = bundled_source(std::env::current_exe().ok()?.parent()?);
    check_lazarus(&folder).is_ok().then_some(folder)
}

/// O programa que compila para ela. O fpc.exe só sabe escolher pelo processador, e o Linux de 64 bits
/// tem um próprio, que faz as contas de 80 bits.
pub fn compiler_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Win32 | Platform::Win64 => "fpc.exe",
        Platform::Linux32 => "ppcross386.exe",
        Platform::Linux64 => "ppcrossx64.exe",
    }
}

/// Diz por que esta pasta não compila para esta plataforma.
pub fn can_build(lazarus: &Path, platform: Platform) -> Result<(), String> {
    if platform == Platform::Win64 {
        return Ok(());
    }
    if platform.is_linux() {
        let ready = find_fpc(lazarus).is_ok_and(|bin| {
            let root = bin.join("..").join("..");
            let unit = root.join("units").join(platform.target()).join("rtl").join("system.ppu");
            bin.join(compiler_name(platform)).is_file() && unit.is_file()
        });
        return match ready {
            true => Ok(()),
            false => Err(format!(
                "O Free Pascal de {} não traz o compilador para Linux. O que vem com o PasCraft traz.",
                lazarus.display()
            )),
        };
    }
    let compiler = find_fpc(lazarus).is_ok_and(|bin| bin.join("ppcross386.exe").is_file());
    let lcl = lcl(lazarus).join("units").join(platform.target()).join("forms.ppu");
    match compiler && lcl.is_file() {
        true => Ok(()),
        false => Err(format!(
            "O Lazarus de {} não traz o compilador de 32 bits. O que vem com o PasCraft traz.",
            lazarus.display()
        )),
    }
}

/// Diz o que falta para esta pasta servir.
pub fn check_lazarus(folder: &Path) -> Result<(), String> {
    if !lcl(folder).is_dir() {
        return Err(format!("O Lazarus não está em {}.", folder.display()));
    }
    let lcl = lcl(folder).join("units").join(TARGET).join("forms.ppu");
    if find_fpc(folder).is_err() || !lcl.is_file() {
        return Err(format!("O Lazarus de {} não é o de 64 bits para Windows.", folder.display()));
    }
    Ok(())
}

fn detect() -> Option<PathBuf> {
    let good = |folder: &PathBuf| check_lazarus(folder).is_ok();
    let usual = Some(PathBuf::from(USUAL)).filter(good);
    usual.or_else(|| from_options().filter(good)).or_else(|| from_registry().filter(good))
}

/// O próprio Lazarus guarda onde está, depois de aberto uma vez.
fn from_options() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let text = std::fs::read_to_string(base.join("lazarus/environmentoptions.xml")).ok()?;
    folder_in_options(&text)
}

fn folder_in_options(xml: &str) -> Option<PathBuf> {
    let document = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}')).ok()?;
    let node = document.descendants().find(|n| n.has_tag_name("LazarusDirectory"))?;
    node.attribute("Value").filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// O instalador anota a pasta no registro do Windows.
fn from_registry() -> Option<PathBuf> {
    ["HKCU", "HKLM"].iter().find_map(|root| {
        let key = format!(r"{root}\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\lazarus_is1");
        let output = Command::new("reg")
            .args(["query", &key, "/v", "InstallLocation"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        folder_in_registry(&String::from_utf8_lossy(&output.stdout))
    })
}

fn folder_in_registry(output: &str) -> Option<PathBuf> {
    let value = output.lines().find_map(|line| line.split_once("REG_SZ"))?.1.trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_where_lazarus_is() {
        let xml = r#"<?xml version="1.0"?><CONFIG><EnvironmentOptions>
            <LazarusDirectory Value="D:\Programas\lazarus\"/></EnvironmentOptions></CONFIG>"#;
        assert_eq!(folder_in_options(xml), Some(r"D:\Programas\lazarus\".into()));
        assert_eq!(folder_in_options("<CONFIG/>"), None);
        assert_eq!(folder_in_options("isto não é xml"), None);
        let output = "\r\nHKEY_LOCAL_MACHINE\\X\r\n    InstallLocation    REG_SZ    D:\\Meu Lazarus\\\r\n\r\n";
        assert_eq!(folder_in_registry(output), Some(r"D:\Meu Lazarus\".into()));
        assert_eq!(folder_in_registry("ERRO: não encontrado"), None);
    }

    #[test]
    fn explains_what_is_wrong() {
        let dir = std::env::temp_dir().join(format!("pascraft-lazarus-{}", std::process::id()));
        assert!(check_lazarus(&dir).unwrap_err().contains("não está em"));
        std::fs::create_dir_all(dir.join("lcl")).unwrap();
        assert!(check_lazarus(&dir).unwrap_err().contains("64 bits"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
