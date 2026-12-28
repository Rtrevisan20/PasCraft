//! Model: encontra os pacotes do Lazarus que um projeto usa. Só lê.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::pascraft_project::{attribute, expand_macros, items, parse_xml, split_paths};

pub const TARGET: &str = "x86_64-win64";

#[derive(Debug, Default)]
pub struct PackageUse {
    pub unit_paths: Vec<PathBuf>,
    /// Pastas com o código dos pacotes.
    pub sources: Vec<PathBuf>,
    pub options: Vec<String>,
    pub warnings: Vec<String>,
    pub uses_lcl: bool,
}

pub struct PackageFinder {
    lazarus: PathBuf,
    /// Nome em minúsculas e caminho do .lpk.
    links: HashMap<String, PathBuf>,
}

impl PackageFinder {
    /// `config`: a pasta de configuração do Lazarus, com os pacotes que a pessoa abriu.
    pub fn new(lazarus: &Path, config: Option<&Path>) -> Self {
        let mut links = HashMap::new();
        let global = lazarus.join("packager").join("globallinks");
        for entry in std::fs::read_dir(global).into_iter().flatten().flatten() {
            let file = entry.path();
            let name = file.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            // nome-versão.lpl
            let Some((name, _)) = name.rsplit_once('-') else { continue };
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let path = text.trim().replace("$(LazarusDir)", &lazarus.to_string_lossy());
            links.insert(name.to_owned(), path.into());
        }
        let user = config.map(|c| c.join("packagefiles.xml"));
        if let Some(text) = user.and_then(|f| std::fs::read_to_string(f).ok())
            && let Ok(xml) = parse_xml(&text)
        {
            for item in items(&xml, &["UserPkgLinks"]) {
                let (name, file) = (attribute(item, "Name"), attribute(item, "Filename"));
                if let (Some(name), Some(file)) = (name, file) {
                    let file = file.replace("$(LazarusDir)", &lazarus.to_string_lossy());
                    if Path::new(&file).is_file() {
                        links.insert(name.to_lowercase(), file.into());
                    }
                }
            }
        }
        Self { lazarus: lazarus.to_owned(), links }
    }

    /// Junta os caminhos dos pacotes e do que eles usam.
    pub fn resolve(&self, packages: &[(String, Option<PathBuf>)]) -> PackageUse {
        let mut result = PackageUse::default();
        let mut seen = HashSet::new();
        let mut queue: Vec<_> = packages.iter().rev().cloned().collect();
        while let Some((name, preferred)) = queue.pop() {
            let key = name.to_lowercase();
            if !seen.insert(key.clone()) {
                continue;
            }
            result.uses_lcl |= key == "lcl";
            let file = preferred.filter(|f| f.is_file()).or_else(|| self.links.get(&key).cloned());
            let Some(file) = file else {
                // O que um pacote do Lazarus pede e não está nos links vem com o FPC
                let direct = packages.iter().any(|(p, _)| *p == name);
                if direct && !key.starts_with("fcl") {
                    result.warnings.push(format!("Pacote não encontrado: {name}"));
                }
                continue;
            };
            if let Err(error) = self.read(&name, &file, &mut result, &mut queue) {
                result.warnings.push(format!("Pacote {name}: {error}"));
            }
        }
        result
    }

    fn read(
        &self,
        name: &str,
        file: &Path,
        result: &mut PackageUse,
        queue: &mut Vec<(String, Option<PathBuf>)>,
    ) -> Result<(), String> {
        let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
        let xml = parse_xml(&text)?;
        let folder = file.parent().unwrap_or(Path::new(""));
        let value = |tag: &str| {
            xml.descendants()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.attribute("Value"))
                .map(str::to_owned)
        };
        let output = value("UnitOutputDirectory").unwrap_or_default();
        let output = folder.join(expand_macros(&output, &self.lazarus, "").unwrap_or_default());

        let usage = xml.descendants().find(|n| n.has_tag_name("UsageOptions"));
        let usage = |tag: &str| {
            usage
                .and_then(|u| u.children().find(|n| n.has_tag_name(tag)))
                .and_then(|n| n.attribute("Value"))
                .unwrap_or_default()
                .replace("$(PkgOutDir)", &output.to_string_lossy())
                .replace("$(PkgDir)", &folder.to_string_lossy())
        };
        let mut paths = split_paths(&usage("UnitPath"), folder, &self.lazarus, "");
        if !paths.contains(&output) {
            paths.push(output.clone());
        }
        for path in paths {
            if path.is_dir() && !result.unit_paths.contains(&path) {
                result.unit_paths.push(path);
            }
        }
        if !output.is_dir() && !name.to_lowercase().starts_with("fcl") {
            result.warnings.push(format!(
                "O pacote {name} ainda não foi compilado. Compile-o uma vez no Lazarus."
            ));
        }
        let mut sources = vec![folder.to_owned()];
        for tag in ["OtherUnitFiles", "IncludeFiles"] {
            sources.extend(split_paths(&value(tag).unwrap_or_default(), folder, &self.lazarus, ""));
        }
        for item in items(&xml, &["Package", "Files"]) {
            if let Some(file) = attribute(item, "Filename") {
                sources.push(folder.join(file).parent().unwrap_or(folder).to_owned());
            }
        }
        for source in sources {
            if !result.sources.contains(&source) {
                result.sources.push(source);
            }
        }
        for option in usage("CustomOptions").split_whitespace() {
            if !option.contains("$(") {
                result.options.push(option.to_owned());
            }
        }
        for item in items(&xml, &["Package", "RequiredPkgs"]) {
            if let Some(name) = attribute(item, "PackageName") {
                queue.push((name, None));
            }
        }
        Ok(())
    }
}
