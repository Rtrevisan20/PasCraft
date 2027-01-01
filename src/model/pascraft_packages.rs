//! Model: encontra os pacotes do Lazarus que um projeto usa. Só lê.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use super::pascraft_build_modes::Platform;
use super::pascraft_folders::{belongs, bundled_source, expand_lazarus, lcl};
use super::pascraft_project::{LMX, Macros, attribute, expand_macros, items, parse_xml, split_paths};

pub const TARGET: &str = "x86_64-win64";

/// Nome e, se não for um dos que o Lazarus conhece, o .lpk.
pub type PackageRef = (String, Option<PathBuf>);

/// Pacotes que o designer já tem, ou que só servem à janela do Lazarus.
const BUILT_IN: &[&str] = &["buildintf", "fcl", "freetypelaz", "ideintf", "lazutils", "lcl", "lclbase"];

/// O pacote de banco de dados que vem com a IDE.
pub const DATABASE: &str = "CraftDAC";

/// Onde procurar os pacotes da IDE: ao lado dela e, ao desenvolvê-la, no repositório.
fn own_folders() -> Vec<PathBuf> {
    let name = "componentes";
    let source = cfg!(debug_assertions).then(|| Path::new(env!("CARGO_MANIFEST_DIR")).join(name));
    let exe = std::env::current_exe().unwrap_or_default();
    [exe.parent().map(|ide| bundled_source(ide).join(name)), repository(&exe).map(|f| f.join(name)), source]
        .into_iter()
        .flatten()
        .collect()
}

/// O repositório da IDE compilada em `target/release`. O caminho dele não fica no executável, que
/// também vai para o instalador.
fn repository(exe: &Path) -> Option<PathBuf> {
    let target = exe.parent()?.parent()?;
    let root = target.parent()?;
    let ours = target.file_name()? == "target" && root.join("src/model/pascraft_packages.rs").is_file();
    ours.then(|| root.to_owned())
}

/// Os pacotes da própria IDE: em `source/componentes` ou, no repositório, em `componentes`.
pub fn own_packages() -> Option<PathBuf> {
    own_folders().into_iter().find(|f| f.join("CraftDAC").is_dir())
}

/// O pacote do CraftDAC, os componentes de banco de dados.
pub fn database_package(own: &Path) -> PathBuf {
    own.join("CraftDAC").join(format!("{DATABASE}.lpk"))
}

/// Um pacote que pode ser instalado.
#[derive(Debug, Clone, PartialEq)]
pub struct PackageInfo {
    pub name: String,
    pub file: PathBuf,
    pub description: String,
    pub author: String,
}

#[derive(Debug, Default)]
pub struct PackageUse {
    pub unit_paths: Vec<PathBuf>,
    pub include_paths: Vec<PathBuf>,
    /// Pacote e unit que registra componentes.
    pub register: Vec<(String, String)>,
    /// Unit, em minúsculas, e o pacote onde ela está.
    pub owners: HashMap<String, PackageRef>,
    /// Pastas com o código dos pacotes.
    pub sources: Vec<PathBuf>,
    pub options: Vec<String>,
    pub warnings: Vec<String>,
    pub uses_lcl: bool,
    /// Algum pacote usa a interface da IDE do Lazarus.
    pub uses_ide: bool,
}

pub struct PackageFinder {
    lazarus: PathBuf,
    platform: Platform,
    /// Nome em minúsculas e caminho do .lpk.
    links: HashMap<String, PathBuf>,
}

/// Um pacote da própria IDE, pelo nome: `componentes/Nome/Nome.lpk`.
pub fn own_package(name: &str) -> Option<PathBuf> {
    let file = own_packages()?.join(name).join(format!("{name}.lpk"));
    file.is_file().then_some(file)
}

/// Os pacotes da IDE sem componentes. Não há o que instalar: todo projeto os tem, e basta o `uses`.
const LIBRARIES: [&str; 2] = ["CraftArgon2", "CraftLog"];

pub fn libraries() -> Vec<PackageRef> {
    LIBRARIES.iter().filter_map(|name| Some(((*name).to_owned(), Some(own_package(name)?)))).collect()
}

/// A biblioteca da IDE que tem esta unit: `CraftArgon2.Api` é do CraftArgon2.
pub fn library_of(unit: &str) -> Option<PackageRef> {
    let start = unit.split('.').next()?;
    let name = LIBRARIES.iter().find(|name| name.eq_ignore_ascii_case(start))?;
    Some(((*name).to_owned(), Some(own_package(name)?)))
}

/// As DLLs que vêm na pasta de um pacote, e os textos de licença delas (`nome.LICENSE.txt`).
/// O programa só as acha ao lado dele.
pub fn copy_libraries(packages: &PackageUse, target: &Path) -> Result<usize, String> {
    let mut count = 0;
    for folder in &packages.sources {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !name.ends_with(".dll") && !name.ends_with(".license.txt") {
                continue;
            }
            let (from, to) = (entry.path(), target.join(entry.file_name()));
            count += usize::from(name.ends_with(".dll"));
            // Igual à que já está lá: o programa pode estar aberto, com ela em uso
            let seen = |path: &Path| std::fs::metadata(path).and_then(|m| Ok((m.len(), m.modified()?))).ok();
            if seen(&to).is_some_and(|to| Some(to) == seen(&from)) {
                continue;
            }
            std::fs::copy(&from, &to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
    }
    Ok(count)
}

impl PackageFinder {
    /// Com os pacotes que a pessoa abriu no Lazarus.
    pub fn for_user(lazarus: &Path) -> Self {
        let config = std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("lazarus"));
        let mut finder = Self::new(lazarus, config.as_deref());
        // O LMX vem com a IDE, e não com o Lazarus
        if let Some(file) = own_package(LMX) {
            finder.links.entry(LMX.to_lowercase()).or_insert(file);
        }
        // O projeto guarda o caminho do pacote de banco, e a IDE pode ter mudado de pasta
        let database = own_packages().as_deref().map(database_package);
        if let Some(file) = database.filter(|f| f.is_file()) {
            finder.links.entry(DATABASE.to_lowercase()).or_insert(file);
        }
        finder
    }

    /// Com as units prontas deste Windows. Sem isto, as do de 64 bits, que é o da IDE.
    pub fn for_platform(self, platform: Platform) -> Self {
        Self { platform, ..self }
    }

    pub fn knows(&self, name: &str) -> bool {
        self.links.contains_key(&name.to_lowercase())
    }

    /// O .lpk de um pacote do Lazarus, se ele já estiver compilado.
    pub fn compiled(&self, name: &str) -> Option<PathBuf> {
        let file = self.links.get(&name.to_lowercase())?;
        let used = self.resolve(&[(name.to_owned(), None)]);
        let units = used.register.iter().filter(|(package, _)| package.eq_ignore_ascii_case(name));
        let ready = |unit: &str| {
            used.unit_paths.iter().any(|p| p.join(format!("{}.ppu", unit.to_lowercase())).is_file())
        };
        units.into_iter().all(|(_, unit)| ready(unit)).then(|| file.clone())
    }

    /// Os que têm algo para instalar, em ordem alfabética.
    pub fn installable(&self) -> Vec<PackageInfo> {
        let mut list: Vec<_> = self.links.values().filter_map(|f| package_info(f).ok()).collect();
        list.sort_by_key(|p| p.name.to_lowercase());
        list.dedup_by_key(|p| p.name.to_lowercase());
        list
    }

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
            let path = expand_lazarus(text.trim(), lazarus);
            links.insert(name.to_owned(), path.into());
        }
        let user = config.map(|c| c.join("packagefiles.xml"));
        if let Some(text) = user.and_then(|f| std::fs::read_to_string(f).ok())
            && let Ok(xml) = parse_xml(&text)
        {
            for item in items(&xml, &["UserPkgLinks"]) {
                let (name, file) = (attribute(item, "Name"), attribute(item, "Filename"));
                if let (Some(name), Some(file)) = (name, file) {
                    let file = expand_lazarus(&file, lazarus);
                    if Path::new(&file).is_file() {
                        links.insert(name.to_lowercase(), file.into());
                    }
                }
            }
        }
        Self { lazarus: lazarus.to_owned(), platform: Platform::Win64, links }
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
            result.uses_ide |= key == "ideintf";
            let file = preferred.filter(|f| f.is_file()).or_else(|| self.links.get(&key).cloned());
            // O projeto guarda o caminho, e o pacote da IDE pode ter mudado de pasta
            let file = file.or_else(|| own_package(&name));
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
        let macros = Macros { lazarus: &self.lazarus, platform: self.platform, mode: "Default" };
        let folder = file.parent().unwrap_or(Path::new(""));
        let value = |tag: &str| {
            xml.descendants()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.attribute("Value"))
                .map(str::to_owned)
        };
        let output = value("UnitOutputDirectory").unwrap_or_default();
        let output = folder.join(expand_macros(&output, &macros, "").unwrap_or_default());

        let usage = xml.descendants().find(|n| n.has_tag_name("UsageOptions"));
        let usage = |tag: &str| {
            usage
                .and_then(|u| u.children().find(|n| n.has_tag_name(tag)))
                .and_then(|n| n.attribute("Value"))
                .unwrap_or_default()
                .replace("$(PkgOutDir)", &output.to_string_lossy())
                .replace("$(PkgDir)", &folder.to_string_lossy())
        };
        let mut paths = split_paths(&usage("UnitPath"), folder, &macros, "");
        if !paths.contains(&output) {
            paths.push(output.clone());
        }
        for path in paths {
            if path.is_dir() && !result.unit_paths.contains(&path) {
                result.unit_paths.push(path);
            }
        }
        let files = items(&xml, &["Package", "Files"]);
        for item in &files {
            let Some(unit) = attribute(*item, "UnitName") else { continue };
            // O caminho só vai junto quando o Lazarus não acharia o pacote sozinho
            let path = (!self.knows(name)).then(|| file.to_owned());
            result.owners.insert(unit.to_lowercase(), (name.to_owned(), path));
            let registers = attribute(*item, "HasRegisterProc").is_some_and(|v| is_true(&v));
            if registers && !BUILT_IN.contains(&name.to_lowercase().as_str()) {
                result.register.push((name.to_owned(), unit));
            }
        }
        let mut sources = vec![folder.to_owned()];
        for tag in ["OtherUnitFiles", "IncludeFiles"] {
            sources.extend(split_paths(&value(tag).unwrap_or_default(), folder, &macros, ""));
        }
        let mut units = Vec::new();
        for item in files {
            if let Some(file) = attribute(item, "Filename") {
                units.push(PathBuf::from(&file));
                sources.push(folder.join(file).parent().unwrap_or(folder).to_owned());
            }
        }
        // Sem units prontas, o FPC compila o código do pacote junto com o de quem o usa
        let compiled = std::fs::read_dir(&output).into_iter().flatten().flatten();
        let compiled = compiled.into_iter().any(|e| {
            e.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("ppu"))
        });
        // O do Lazarus vem pronto. O de outro lugar pode ter mudado, ou ser de outro FPC
        let stale = !belongs(file, &self.lazarus) && self.is_stale(folder, &output, &units);
        let compiled = compiled && !stale;
        if stale {
            result.unit_paths.retain(|path| *path != output);
        }
        for source in sources {
            if !compiled && source.is_dir() {
                for list in [&mut result.unit_paths, &mut result.include_paths] {
                    if !list.contains(&source) {
                        list.push(source.clone());
                    }
                }
            }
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
                let file = attribute(item, "DefaultFilename");
                let file = file.and_then(|f| expand_macros(&f, &macros, ""));
                queue.push((name, file.map(|f| folder.join(f))));
            }
        }
        Ok(())
    }

    /// As units prontas de um pacote não servem, e há o código delas para compilar.
    fn is_stale(&self, folder: &Path, output: &Path, units: &[PathBuf]) -> bool {
        let time = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
        // O começo de um .ppu traz o formato e a versão do FPC
        let version = |path: &Path| {
            let mut start = [0; 8];
            std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut start)).ok().map(|()| start)
        };
        let forms = lcl(&self.lazarus).join("units").join(self.platform.target()).join("forms.ppu");
        let current = version(&forms);
        units.iter().any(|unit| {
            let source = folder.join(unit);
            if !source.extension().is_some_and(|e| e.eq_ignore_ascii_case("pas") || e.eq_ignore_ascii_case("pp")) {
                return false;
            }
            let ready = output.join(unit.file_name().unwrap_or_default()).with_extension("ppu");
            // Sem o código, só resta usar o que está pronto
            let (Some(written), Some(built)) = (time(&source), time(&ready)) else { return false };
            written > built || current.is_some() && version(&ready) != current
        })
    }
}

fn is_true(value: &str) -> bool {
    value.eq_ignore_ascii_case("true")
}

/// Lê um .lpk. Recusa os que não registram nada: não há o que instalar.
pub fn package_info(file: &Path) -> Result<PackageInfo, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let xml = parse_xml(&text)?;
    let package = xml.root_element().children().find(|n| n.has_tag_name("Package"));
    let package = package.ok_or_else(|| format!("{} não é um pacote.", file.display()))?;
    let value = |tag: &str| attribute(package, tag).unwrap_or_default();
    let registers = items(&xml, &["Package", "Files"])
        .into_iter()
        .any(|item| attribute(item, "HasRegisterProc").is_some_and(|v| is_true(&v)));
    let name = value("Name");
    if !registers || BUILT_IN.contains(&name.to_lowercase().as_str()) {
        return Err(format!("O pacote {name} não registra componentes."));
    }
    Ok(PackageInfo {
        name,
        file: file.to_owned(),
        description: value("Description").split_whitespace().collect::<Vec<_>>().join(" "),
        author: value("Author"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A IDE de `target/release` não tem os `componentes` dela ao lado: usa os do repositório.
    #[test]
    fn finds_the_repository_of_a_release_build() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(repository(&root.join("target/release/pascraft.exe")).as_deref(), Some(root));
        assert_eq!(repository(&root.join("outra/release/pascraft.exe")), None);
        assert_eq!(repository(Path::new(r"C:\Programas\PasCraft\pascraft.exe")), None);
        assert_eq!(repository(Path::new("pascraft.exe")), None);
    }
}
