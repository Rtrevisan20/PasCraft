//! Controller: instala e remove pacotes de componentes.
//!
//! Instalar compila um processo de design novo com o pacote e o experimenta. A lista só muda se
//! ele abrir: um pacote com defeito não estraga o designer que já funciona.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use super::pascraft_designer::Wake;
use super::pascraft_host::probe;
use super::pascraft_host_build::{build_host, lazarus_dir};
use crate::model::pascraft_packages::{PackageFinder, PackageInfo, PackageRef, package_info};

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
        let paths: Vec<PathBuf> = std::fs::read(&file)
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        // Um pacote apagado do disco deixa de estar instalado
        let installed = paths.iter().filter_map(|p| package_info(p).ok()).collect();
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
            Ok(package) if self.is_installed(&package.name) => {
                self.result = Some(Err(format!("{} já está instalado.", package.name)));
                return;
            }
            Ok(package) => package,
            Err(error) => {
                self.result = Some(Err(error));
                return;
            }
        };
        let mut packages = self.refs();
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
            self.installed.push(package);
            if let Err(error) = self.save() {
                self.result = Some(Err(error));
            }
        }
        installed
    }

    fn save(&self) -> Result<(), String> {
        let paths: Vec<&PathBuf> = self.installed.iter().map(|p| &p.file).collect();
        let text = serde_json::to_string_pretty(&paths).map_err(|e| e.to_string())?;
        let folder = self.file.parent().unwrap_or(Path::new(""));
        std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&self.file, text))
            .map_err(|e| format!("Não foi possível guardar a lista de pacotes: {e}"))
    }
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
