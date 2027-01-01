//! Controller: as DLLs dos bancos de dados guardadas em `%LOCALAPPDATA%\PasCraft\clientes`.
//!
//! Uma pasta por banco: `postgresql`, `firebird` e `mariadb`, com `-32` no fim para as de 32 bits.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::pascraft_host_build::data_dir;
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_project::Project;

/// O valor de TCDConnection.Database e a pasta das DLLs dele.
const DATABASES: [(&str, &str); 3] =
    [("dkPostgreSQL", "postgresql"), ("dkFirebird", "firebird"), ("dkMySQL", "mariadb")];

pub fn folder() -> PathBuf {
    data_dir().join("clientes")
}

/// O PATH com as pastas de 64 bits na frente, para o teste da conexão achar as DLLs.
pub fn search_path() -> OsString {
    let old = std::env::var_os("PATH").unwrap_or_default();
    let ours = DATABASES.iter().map(|(_, name)| folder().join(name)).filter(|f| f.is_dir());
    std::env::join_paths(ours.chain(std::env::split_paths(&old))).unwrap_or(old)
}

/// Os bancos que aparecem no código ou nos formulários do projeto.
fn used(project: &Project) -> Vec<&'static str> {
    let mut found = [false; DATABASES.len()];
    for unit in project.units.iter().chain([&project.main]) {
        for file in [unit.clone(), unit.with_extension("lfm")] {
            let Ok(text) = fs::read(file) else { continue };
            for (found, (kind, _)) in found.iter_mut().zip(DATABASES) {
                *found |= text.windows(kind.len()).any(|w| w.eq_ignore_ascii_case(kind.as_bytes()));
            }
        }
    }
    DATABASES.iter().zip(found).filter(|(_, found)| *found).map(|((_, name), _)| *name).collect()
}

/// Copia para o lado do programa as DLLs dos bancos que ele usa. Uma que já está lá fica como está.
pub fn copy_beside(project: &Project, folder: &Path) -> Vec<Message> {
    let Some(target) = project.executable.parent() else { return Vec::new() };
    if project.platform.is_linux() {
        return Vec::new(); // lá elas vêm dos pacotes do sistema
    }
    if !project.packages.iter().any(|(name, _)| name.eq_ignore_ascii_case("CraftDAC")) {
        return Vec::new();
    }
    let mut messages = Vec::new();
    for name in used(project) {
        let source = match project.platform.is_32() {
            false => folder.join(name),
            true => folder.join(format!("{name}-32")),
        };
        let mut copied = 0;
        for file in fs::read_dir(source).into_iter().flatten().flatten().map(|e| e.path()) {
            let Some(file_name) = file.file_name() else { continue };
            let to = target.join(file_name);
            if !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) || to.exists() {
                continue;
            }
            match fs::copy(&file, &to) {
                Ok(_) => copied += 1,
                Err(error) => {
                    let text = format!("Não copiei {} para o lado do programa: {error}", file.display());
                    messages.push(Message::new(Severity::Warning, &text));
                }
            }
        }
        if copied > 0 {
            let text = format!("Copiei as DLLs de {name} para o lado do programa.");
            messages.push(Message::new(Severity::Info, &text));
        }
    }
    messages
}
