//! Controller: instala e remove pacotes de componentes.
//!
//! Instalar compila um processo de design novo com o pacote e o experimenta. A lista só muda se
//! ele abrir: um pacote com defeito não estraga o designer que já funciona.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use serde::Deserialize;

use super::pascraft_designer::Wake;
use super::pascraft_host::probe;
use super::pascraft_host_build::build_host;
use super::pascraft_lazarus::lazarus_dir;
use crate::model::pascraft_packages::{
    PackageFinder, PackageInfo, PackageRef, database_package, own_package, own_packages, package_info,
};

/// Vêm com o Lazarus e aparecem em muitos projetos: já começam instalados.
const DEFAULTS: &[&str] = &[
    "SynEditDsgn",
    "LazControlDsgn",
    "DateTimeCtrlsDsgn",
    "RunTimeTypeInfoControls",
    "laz.virtualtreeview_package",
    "TAChartLazarusPkg",
    "SQLDBLaz",
    "DBFLaz",
    "SDFLaz",
    "MemDSLaz",
    "Printer4Lazarus",
    "TurboPowerIPro",
];
const LAZARUS: &str = "$(LazarusDir)";
/// A pasta `componentes` da IDE, que muda de lugar com ela.
const OWN: &str = "$(PasCraftComponentes)";

/// O que fica no arquivo. Até a versão 0.1 era só a lista, sem os pacotes que já vêm instalados.
#[derive(Deserialize)]
#[serde(untagged)]
enum Saved {
    Now {
        packages: Vec<String>,
        /// A lista já é de uma versão que traz o pacote de banco. Sem ele nela, foi removido.
        #[serde(default)]
        database: bool,
    },
    Old(Vec<String>),
}

pub struct PasCraftPackageManager {
    /// Onde a lista fica guardada.
    file: PathBuf,
    installed: Vec<PackageInfo>,
    available: Option<Vec<PackageInfo>>,
    working: Option<(PackageInfo, Receiver<Result<String, String>>)>,
    /// Resultado da última operação.
    pub result: Option<Result<String, String>>,
    wake: Wake,
}

impl PasCraftPackageManager {
    /// `config`: a pasta de configuração do PasCraft.
    pub fn new(config: &Path, wake: Wake) -> Self {
        let file = config.join("packages.json");
        let installed = installed_in(&file, &lazarus_dir());
        Self { file, installed, available: None, working: None, result: None, wake }
    }

    pub fn installed(&self) -> &[PackageInfo] {
        &self.installed
    }

    pub fn is_installed(&self, name: &str) -> bool {
        self.installed.iter().any(|p| p.name.eq_ignore_ascii_case(name))
    }

    /// O pacote que está sendo instalado.
    pub fn working(&self) -> Option<&str> {
        self.working.as_ref().map(|(package, _)| package.name.as_str())
    }

    /// A pasta do Lazarus mudou: os pacotes que vêm com ele agora são os da pasta nova.
    pub fn lazarus_changed(&mut self) {
        self.available = None;
        self.installed = installed_in(&self.file, &lazarus_dir());
    }

    /// Os pacotes que o Lazarus conhece. Lidos na primeira vez.
    pub fn available(&mut self) -> &[PackageInfo] {
        self.available
            .get_or_insert_with(|| PackageFinder::for_user(&lazarus_dir()).installable())
    }

    pub fn refs(&self) -> Vec<PackageRef> {
        self.installed.iter().map(|p| (p.name.clone(), Some(p.file.clone()))).collect()
    }

    /// `known`: as classes que a paleta já tem.
    pub fn install(&mut self, file: &Path, known: HashSet<String>) {
        if self.working.is_some() {
            return;
        }
        self.result = None;
        let package = match package_info(file) {
            Ok(package) => package,
            Err(error) => {
                self.result = Some(Err(error));
                return;
            }
        };
        // De novo: o código dele pode ter mudado
        let known = if self.is_installed(&package.name) { HashSet::new() } else { known };
        let mut packages = self.refs();
        packages.retain(|(name, _)| !name.eq_ignore_ascii_case(&package.name));
        packages.push((package.name.clone(), Some(package.file.clone())));
        let (sender, receiver) = mpsc::channel();
        let (wake, name) = (self.wake.clone(), package.name.clone());
        thread::spawn(move || {
            let _ = sender.send(try_packages(&packages, &name, &known));
            wake();
        });
        self.working = Some((package, receiver));
    }

    /// Tirar um pacote sempre é possível, mesmo se outro estiver com defeito.
    pub fn uninstall(&mut self, name: &str) -> bool {
        if self.working.is_some() || !self.is_installed(name) {
            return false;
        }
        self.installed.retain(|p| !p.name.eq_ignore_ascii_case(name));
        self.result = Some(self.save().map(|()| format!("{name} foi removido.")));
        true
    }

    /// Verdadeiro se a lista mudou e o designer precisa abrir de novo.
    pub fn poll(&mut self) -> bool {
        let Some((_, receiver)) = &self.working else { return false };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("A instalação foi interrompida.".into()),
        };
        let Some((package, _)) = self.working.take() else { return false };
        let installed = result.is_ok();
        self.result = Some(result);
        if installed {
            self.installed.retain(|p| !p.name.eq_ignore_ascii_case(&package.name));
            self.installed.push(package);
            if let Err(error) = self.save() {
                self.result = Some(Err(error));
            }
        }
        installed
    }

    fn save(&self) -> Result<(), String> {
        let lazarus = lazarus_dir();
        let own = own_packages();
        let folders = [(LAZARUS, Some(&lazarus)), (OWN, own.as_ref())];
        let path = |p: &PackageInfo| {
            let inside = |(name, folder): &(&str, Option<&PathBuf>)| {
                let inside = p.file.strip_prefix(folder.as_ref()?).ok()?;
                Some(format!("{name}/{}", inside.display()))
            };
            folders.iter().find_map(inside).unwrap_or_else(|| p.file.display().to_string())
        };
        let paths: Vec<String> = self.installed.iter().map(path).collect();
        let text = serde_json::to_string_pretty(&serde_json::json!({ "packages": paths, "database": true }))
            .map_err(|e| e.to_string())?;
        let folder = self.file.parent().unwrap_or(Path::new(""));
        std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&self.file, text))
            .map_err(|e| format!("Não foi possível guardar a lista de pacotes: {e}"))
    }
}

/// Os pacotes da lista guardada ou, sem ela, os que já começam instalados.
fn installed_in(file: &Path, lazarus: &Path) -> Vec<PackageInfo> {
    let saved = std::fs::read(file).ok().and_then(|text| serde_json::from_slice(&text).ok());
    let (paths, defaults, database) = match saved {
        Some(Saved::Now { packages, database }) => (packages, false, !database),
        Some(Saved::Old(packages)) => (packages, true, true),
        None => (Vec::new(), true, true),
    };
    let own = own_packages();
    let real = |path: &String| {
        // O nome do CraftDAC antes de ele ter um
        let path = match &own {
            Some(own) if path.ends_with("PasCraftDatabase.lpk") => return database_package(own),
            _ => path.replace(LAZARUS, &lazarus.to_string_lossy()),
        };
        let path = PathBuf::from(match &own {
            Some(own) => path.replace(OWN, &own.to_string_lossy()),
            None => path,
        });
        // Um pacote da IDE que mudou de pasta
        let moved = || own_package(&path.file_stem()?.to_string_lossy());
        if path.is_file() { path } else { moved().unwrap_or(path) }
    };
    let mut files: Vec<PathBuf> = Vec::new();
    if defaults {
        let finder = PackageFinder::new(lazarus, None);
        files.extend(DEFAULTS.iter().filter_map(|name| finder.compiled(name)));
    }
    files.extend(paths.iter().map(real));
    if database {
        files.extend(own.as_deref().map(database_package));
    }
    let mut installed: Vec<PackageInfo> = Vec::new();
    // Um pacote apagado do disco deixa de estar instalado
    for package in files.iter().filter_map(|p| package_info(p).ok()) {
        if !installed.iter().any(|p| p.name.eq_ignore_ascii_case(&package.name)) {
            installed.push(package);
        }
    }
    installed
}

fn try_packages(
    packages: &[PackageRef],
    name: &str,
    known: &HashSet<String>,
) -> Result<String, String> {
    let exe = build_host(&lazarus_dir(), packages)?;
    let (palette, errors) = probe(&exe)?;
    let new: Vec<&str> =
        palette.iter().filter(|i| !known.contains(&i.class)).map(|i| i.class.as_str()).collect();
    if new.is_empty() {
        let errors = errors.join("\n");
        return Err(format!("{name} não traz componentes para a paleta.\n{errors}").trim().into());
    }
    let mut list = new[..new.len().min(6)].join(", ");
    if new.len() > 6 {
        list.push_str("...");
    }
    let word = if new.len() == 1 { "componente" } else { "componentes" };
    Ok(format!("{name} instalado: {} {word} ({list}).", new.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Quem já usava a IDE continua com os componentes de banco depois que eles viraram o CraftDAC.
    #[test]
    fn the_old_database_package_becomes_craftdac() {
        let file = std::env::temp_dir().join(format!("pascraft-pacotes-{}.json", std::process::id()));
        std::fs::write(&file, format!(r#"{{"packages": ["{OWN}\\\\banco\\\\PasCraftDatabase.lpk"], "database": true}}"#)).unwrap();
        let installed = installed_in(&file, Path::new("C:/nada"));
        std::fs::remove_file(&file).unwrap();
        let names: Vec<_> = installed.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["CraftDAC"]);
    }
}
