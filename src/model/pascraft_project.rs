//! Model: projetos do Lazarus (.lpi).

use std::path::{Path, PathBuf};

use roxmltree::{Document, Node};

use super::pascraft_folders::expand_lazarus;
use super::pascraft_build_modes::{Platform, mode_in_use, modes, view};
use super::pascraft_extension as extension;
use super::pascraft_icon::default_icon;
use super::pascraft_resource::{self, update};
use super::pascraft_settings::Settings;
use super::pascraft_files;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Project {
    pub file: PathBuf,
    pub platform: Platform,
    /// O modo em uso, como Debug, e todos os que o projeto tem.
    pub mode: String,
    pub modes: Vec<String>,
    /// O .lpr.
    pub main: PathBuf,
    /// Arquivos do projeto, com o .lpr primeiro.
    pub units: Vec<PathBuf>,
    /// Nome e, se o projeto disser, o .lpk.
    pub packages: Vec<(String, Option<PathBuf>)>,
    pub executable: PathBuf,
    pub unit_output: PathBuf,
    pub unit_paths: Vec<PathBuf>,
    pub include_paths: Vec<PathBuf>,
    /// As de `unit_paths` que vêm das opções da IDE, e não do projeto.
    pub library: Vec<PathBuf>,
    /// Janela, sem console.
    pub graphical: bool,
    pub manifest: bool,
    /// Opções do FPC que o projeto pede.
    pub options: Vec<String>,
}

pub fn parse_xml(text: &str) -> Result<Document<'_>, String> {
    Document::parse(text.trim_start_matches('\u{feff}')).map_err(|e| format!("XML inválido: {e}"))
}

fn child<'a>(node: Node<'a, 'a>, path: &[&str]) -> Option<Node<'a, 'a>> {
    path.iter().try_fold(node, |node, tag| node.children().find(|c| c.has_tag_name(*tag)))
}

/// Os itens de uma lista: `<Item>`, `<Unit>` ou, nos arquivos antigos, `<Item1>`, `<Unit0>`.
pub fn items<'a>(xml: &'a Document<'a>, path: &[&str]) -> Vec<Node<'a, 'a>> {
    child(xml.root_element(), path)
        .map(|list| list.children().filter(Node::is_element).collect())
        .unwrap_or_default()
}

pub fn attribute(item: Node, tag: &str) -> Option<String> {
    let node = item.children().find(|c| c.has_tag_name(tag))?;
    node.attribute("Value").map(str::to_owned)
}

/// O que as variáveis do Lazarus valem.
#[derive(Clone, Copy)]
pub struct Macros<'a> {
    pub lazarus: &'a Path,
    pub platform: Platform,
    pub mode: &'a str,
}

/// Como `expand_macros`, para as pastas do que o projeto gera.
pub fn expand_output(text: &str, build: &Macros, output: &str) -> Option<String> {
    let os = if text.contains("$(TargetCPU)") { build.platform.os() } else { build.platform.folder() };
    expand_macros(&text.replace("$(TargetOS)", os), build, output)
}

/// Troca as variáveis do Lazarus. None se sobrar alguma que a IDE não conhece.
pub fn expand_macros(text: &str, build: &Macros, output: &str) -> Option<String> {
    let text = text
        .replace("$(TargetCPU)", build.platform.cpu())
        .replace("$(TargetOS)", build.platform.os())
        .replace("$(SrcOS)", if build.platform.is_linux() { "unix" } else { "win" })
        .replace("$(LCLWidgetType)", if build.platform.is_linux() { "gtk2" } else { "win32" })
        .replace("$(BuildMode)", build.mode)
        .replace("$(ProjOutDir)", output)
        .replace("$(ProjPath)", "");
    let text = expand_lazarus(&text, build.lazarus);
    (!text.contains("$(")).then_some(text)
}

pub fn split_paths(list: &str, folder: &Path, build: &Macros, output: &str) -> Vec<PathBuf> {
    list.split(';')
        .filter(|p| !p.trim().is_empty())
        .filter_map(|p| expand_macros(p.trim(), build, output))
        .map(|p| folder.join(p))
        .collect()
}

impl Project {
    /// Usa o LMX, e não a LCL.
    pub fn is_lmx(&self) -> bool {
        let uses = |name: &str| self.packages.iter().any(|(p, _)| p.eq_ignore_ascii_case(name));
        uses(LMX) && !uses("LCL")
    }

    pub fn load(file: &Path, lazarus: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
        Self::parse(&text, file, lazarus)
    }

    /// Com as opções deste modo, se ele existir.
    pub fn load_mode(file: &Path, lazarus: &Path, mode: Option<&str>) -> Result<Self, String> {
        let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
        Self::parse_mode(&text, file, lazarus, mode)
    }

    /// Um programa de console sem .lpi.
    pub fn for_program(main: &Path) -> Self {
        let folder = main.parent().unwrap_or(Path::new(""));
        Self {
            file: main.to_owned(),
            main: main.to_owned(),
            units: vec![main.to_owned()],
            executable: main.with_extension("exe"),
            unit_output: folder.join("lib").join("x86_64-win64"),
            options: ["-MObjFPC", "-Scghi", "-O1", "-gw3", "-gl"].map(str::to_owned).to_vec(),
            ..Default::default()
        }
    }

    /// Junta as pastas que valem para todos os projetos.
    pub fn with_library(mut self, library: &[PathBuf]) -> Self {
        let new = library.iter().filter(|p| !self.unit_paths.contains(p) && p.is_dir());
        self.library = new.cloned().collect();
        self.unit_paths.extend_from_slice(&self.library);
        // No Delphi a mesma lista serve para os .inc
        self.include_paths.extend_from_slice(&self.library);
        self
    }

    /// Junta os pacotes que o projeto ainda não pede.
    pub fn with_packages(mut self, packages: Vec<(String, Option<PathBuf>)>) -> Self {
        for package in packages {
            if !self.packages.iter().any(|(name, _)| name.eq_ignore_ascii_case(&package.0)) {
                self.packages.push(package);
            }
        }
        self
    }

    pub fn folder(&self) -> &Path {
        self.file.parent().unwrap_or(Path::new(""))
    }

    pub fn name(&self) -> String {
        self.file.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }

    pub(super) fn parse(text: &str, file: &Path, lazarus: &Path) -> Result<Self, String> {
        Self::parse_mode(text, file, lazarus, None)
    }

    fn parse_mode(text: &str, file: &Path, lazarus: &Path, mode: Option<&str>) -> Result<Self, String> {
        let mode = mode_in_use(text, mode);
        let modes = modes(text).0;
        let text = &view(text, &mode);
        let platform = Platform::read(text);
        let lazarus = &Macros { lazarus, platform, mode: &mode };
        let xml = parse_xml(text)?;
        let root = xml.root_element();
        let folder = file.parent().unwrap_or(Path::new(""));
        let options = child(root, &["CompilerOptions"]);
        let value = |path: &[&str]| -> Option<String> {
            child(options?, path)?.attribute("Value").map(str::to_owned)
        };
        let flag = |path: &[&str]| value(path).is_some_and(|v| v.eq_ignore_ascii_case("true"));

        let mut units: Vec<PathBuf> = items(&xml, &["ProjectOptions", "Units"])
            .into_iter()
            .filter(|u| {
                attribute(*u, "IsPartOfProject").is_some_and(|v| v.eq_ignore_ascii_case("true"))
            })
            .filter_map(|u| attribute(u, "Filename"))
            .map(|f| folder.join(f))
            .collect();
        let is_main = |p: &PathBuf| {
            p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lpr") || e.eq_ignore_ascii_case("dpr"))
        };
        let main = units.iter().position(is_main).unwrap_or(0);
        if units.is_empty() {
            return Err("o projeto não tem um programa principal".into());
        }
        let main = units.remove(main);
        units.insert(0, main.clone());

        let packages = items(&xml, &["ProjectOptions", "RequiredPackages"])
            .into_iter()
            .filter_map(|item| {
                let file = attribute(item, "DefaultFilename").map(|f| folder.join(f));
                Some((attribute(item, "PackageName")?, file))
            })
            .collect();

        let output = value(&["SearchPaths", "UnitOutputDirectory"])
            .and_then(|v| expand_output(&v, lazarus, ""))
            .unwrap_or_default();
        let paths = |tag: &str| {
            value(&["SearchPaths", tag])
                .map(|v| split_paths(&v, folder, lazarus, &output))
                .unwrap_or_default()
        };

        let target = value(&["Target", "Filename"])
            .and_then(|v| expand_output(&v, lazarus, &output))
            .filter(|v| !v.is_empty())
            .map_or_else(|| main.with_extension(""), |v| folder.join(v.replace('/', "\\")));
        let has_exe = target.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        let on_linux = platform.is_linux();
        let target = if has_exe && on_linux { target.with_extension("") } else { target };
        let mut executable = target.into_os_string();
        if !has_exe && !on_linux {
            executable.push(".exe");
        }

        let syntax = value(&["Parsing", "SyntaxOptions", "SyntaxMode"]);
        let mut flags = vec![format!("-M{}", syntax.as_deref().unwrap_or("ObjFPC"))];
        flags.push("-Scghi".into());
        let level = value(&["CodeGeneration", "Optimizations", "OptimizationLevel"]);
        // Sem otimizar é -O-: o FPC recusa -O0
        flags.push(match level.as_deref().unwrap_or("1") {
            "0" => "-O-".into(),
            level => format!("-O{level}"),
        });
        let checks = child(root, &["CompilerOptions", "CodeGeneration", "Checks"]);
        for (name, option) in [
            ("IOChecks", "-Ci"),
            ("RangeChecks", "-Cr"),
            ("OverflowChecks", "-Co"),
            ("StackChecks", "-Ct"),
        ] {
            let on = checks.and_then(|c| c.children().find(|n| n.has_tag_name(name)));
            if on.and_then(|n| n.attribute("Value")).is_some_and(|v| v.eq_ignore_ascii_case("true")) {
                flags.push(option.into());
            }
        }
        let debug = value(&["Linking", "Debugging", "GenerateDebugInfo"]);
        if !debug.is_some_and(|v| v.eq_ignore_ascii_case("false")) {
            flags.extend(["-gw3".into(), "-gl".into()]);
        }
        if flag(&["CodeGeneration", "SmartLinkUnit"]) {
            flags.push("-CX".into());
        }
        if flag(&["Linking", "LinkSmart"]) {
            flags.push("-XX".into());
        }
        // As mensagens que o projeto esconde: <IgnoredMessages idx5024="True"/>
        let ignored = child(root, &["CompilerOptions", "Other", "CompilerMessages", "IgnoredMessages"]);
        for item in ignored.iter().flat_map(|node| node.attributes()) {
            let number = item.name().strip_prefix("idx").and_then(|n| n.parse::<u32>().ok());
            if let Some(number) = number.filter(|_| item.value().eq_ignore_ascii_case("true")) {
                flags.push(format!("-vm{number}"));
            }
        }
        let custom = value(&["Other", "CustomOptions"]).unwrap_or_default();
        flags.extend(custom.split_whitespace().filter(|o| !o.contains("$(")).map(str::to_owned));

        let manifest = child(root, &["ProjectOptions", "General", "UseXPManifest"]);
        let strip = flag(&["Linking", "Debugging", "StripSymbols"]);
        flags.extend(strip.then(|| "-Xs".to_owned()));
        Ok(Self {
            platform,
            modes,
            library: Vec::new(),
            file: file.to_owned(),
            unit_paths: paths("OtherUnitFiles"),
            include_paths: paths("IncludeFiles"),
            unit_output: folder.join(output.replace('/', "\\")),
            graphical: flag(&["Linking", "Options", "Win32", "GraphicApplication"]),
            manifest: manifest
                .and_then(|n| n.attribute("Value"))
                .is_some_and(|v| v.eq_ignore_ascii_case("true")),
            main,
            units,
            packages,
            executable: executable.into(),
            options: flags,
            mode,
        })
    }
}

/// Acrescenta pacotes à lista do .lpi, sem mexer no resto. None se não há o que mudar ou se o
/// arquivo não tem a forma esperada.
pub fn add_packages(text: &str, packages: &[(String, Option<PathBuf>)]) -> Option<String> {
    let old = Project::parse(text, Path::new("p.lpi"), Path::new("")).ok()?.packages;
    let missing: Vec<_> = packages
        .iter()
        .filter(|(name, _)| !old.iter().any(|(o, _)| o.eq_ignore_ascii_case(name)))
        .collect();
    if missing.is_empty() {
        return None;
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let escape = |text: &str| {
        text.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
    };
    let start = text.find("<RequiredPackages");
    let section = start.and_then(|start| {
        let end = start + text[start..].find("</RequiredPackages>")?;
        Some((start, end))
    });
    // Os arquivos antigos numeram os itens: <RequiredPackages Count="1"><Item1>
    let counted = section.is_some_and(|(start, end)| text[start..end].contains("Count=\""));
    let mut items = String::new();
    for (index, (name, file)) in missing.iter().enumerate() {
        let tag = match counted {
            true => format!("Item{}", old.len() + index + 1),
            false => "Item".to_owned(),
        };
        items.push_str(&format!("      <{tag}>{newline}"));
        if let Some(file) = file {
            let file = escape(&file.to_string_lossy());
            items.push_str(&format!("        <DefaultFilename Value=\"{file}\"/>{newline}"));
        }
        let name = escape(name);
        items.push_str(&format!("        <PackageName Value=\"{name}\"/>{newline}"));
        items.push_str(&format!("      </{tag}>{newline}"));
    }
    let result = match section {
        Some((start, end)) => {
            let at = text[..end].rfind('\n').map_or(end, |line| line + 1);
            let at = if text[at..end].trim().is_empty() { at } else { end };
            let mut head = text[start..at].to_owned();
            if counted {
                let (from, to) = (old.len(), old.len() + missing.len());
                head = head.replacen(&format!("Count=\"{from}\""), &format!("Count=\"{to}\""), 1);
            }
            format!("{}{head}{items}{}", &text[..start], &text[at..])
        }
        None => {
            let at = text.find("<Units")?;
            let at = text[..at].rfind('\n').map_or(at, |line| line + 1);
            format!(
                "{}    <RequiredPackages>{newline}{items}    </RequiredPackages>{newline}{}",
                &text[..at],
                &text[at..]
            )
        }
    };
    // Só vale se o resultado for lido como esperado
    let new = Project::parse(&result, Path::new("p.lpi"), Path::new("")).ok()?.packages;
    (new.len() == old.len() + missing.len()).then_some(result)
}

/// Tira pacotes da lista do .lpi, sem mexer no resto. None se não há o que tirar ou se o arquivo não
/// tem a forma esperada.
pub fn remove_packages(text: &str, names: &[String]) -> Option<String> {
    let read = |text: &str| Some(Project::parse(text, Path::new("p.lpi"), Path::new("")).ok()?.packages);
    let escape = |name: &String| {
        let name = name.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
        format!("<packagename value=\"{}\"", name.to_lowercase())
    };
    let names: Vec<String> = names.iter().map(escape).collect();
    let old = read(text)?;
    let start = text.find("<RequiredPackages")?;
    let end = start + text[start..].find("</RequiredPackages>")?;
    let (mut section, mut kept, mut block) = (String::new(), 0, None);
    for line in text[start..end].split_inclusive('\n') {
        let bare = line.trim();
        if bare.starts_with("<Item") {
            block = Some(String::new());
        }
        let Some(item) = &mut block else {
            section.push_str(line);
            continue;
        };
        item.push_str(line);
        if !bare.starts_with("</Item") {
            continue;
        }
        let item = block.take()?;
        if names.iter().any(|name| item.to_lowercase().contains(name)) {
            continue;
        }
        // Os arquivos antigos numeram os itens
        kept += 1;
        let tag = bare.trim_start_matches("</").trim_end_matches('>');
        match tag {
            "Item" => section.push_str(&item),
            _ => section.push_str(&item.replace(&format!("{tag}>"), &format!("Item{kept}>"))),
        }
    }
    let section = section.replacen(&format!("Count=\"{}\"", old.len()), &format!("Count=\"{kept}\""), 1);
    let result = format!("{}{section}{}", &text[..start], &text[end..]);
    // Só vale se o resultado for lido como esperado
    let new = read(&result)?;
    (new.len() == kept && kept < old.len()).then_some(result)
}

/// O que um projeto novo é.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum ProjectKind {
    /// Um programa com janelas, da LCL.
    #[default]
    Window,
    /// Um programa com janelas, só do LMX.
    Lmx,
    Console,
    /// Componentes para a paleta, com um programa que os experimenta.
    Package,
    /// Um programa que acrescenta comandos à IDE.
    Plugin,
}

impl ProjectKind {
    fn has_form(self) -> bool {
        matches!(self, Self::Window | Self::Lmx)
    }
}

/// Os arquivos de um projeto novo, na ordem em que são mostrados.
pub fn project_files(name: &str, kind: ProjectKind) -> Vec<(String, Vec<u8>)> {
    let text = |text: String| text.replace("\r\n", "\n").replace('\n', "\r\n").into_bytes();
    match kind {
        ProjectKind::Window | ProjectKind::Lmx | ProjectKind::Console => program_files(name, kind),
        ProjectKind::Plugin => {
            // A biblioteca faz parte do projeto: dá para abrir e ver o que ela oferece
            let library = listed_unit("PasCraftPlugin.pas", "PasCraftPlugin");
            let lpi = project_xml(name, ProjectKind::Console)
                .replacen("    </Units>", &format!("{library}    </Units>"), 1);
            vec![
                (format!("{name}.lpi"), text(lpi)),
                (format!("{name}.lpr"), text(extension::plugin_source(name))),
                ("plugin.json".into(), text(extension::plugin_manifest(name))),
                ("PasCraftPlugin.pas".into(), text(extension::PLUGIN_LIBRARY.into())),
            ]
        }
        ProjectKind::Package => {
            let (controls, register) = (extension::control_unit(name), extension::register_unit(name));
            let mut files = vec![
                (format!("{name}.lpk"), text(extension::package_xml(name))),
                (format!("{controls}.pas"), text(extension::control_source(name))),
                (format!("{register}.pas"), text(extension::register_source(name))),
            ];
            let units = [&controls, &register].map(|u| listed_unit(&format!("../{u}.pas"), u)).concat();
            let package = format!(
                "      <Item>\n        <DefaultFilename Value=\"../{name}.lpk\"/>\n        \
                 <PackageName Value=\"{name}\"/>\n      </Item>\n    </RequiredPackages>"
            );
            for (file, data) in program_files(&test_name(name), ProjectKind::Window) {
                let plain = || String::from_utf8_lossy(&data).replace("\r\n", "\n");
                let data = match file.rsplit_once('.').map_or("", |(_, e)| e) {
                    "lpi" => text(
                        plain()
                            .replacen("    </RequiredPackages>", &package, 1)
                            .replacen("    </Units>", &format!("{units}    </Units>"), 1),
                    ),
                    "lpr" => text(plain().replacen(
                        "Forms, Unit1;",
                        &format!("Forms, Unit1, {controls}, {register};"),
                        1,
                    )),
                    "pas" => text(extension::test_form_source(name)),
                    "lfm" => text(plain().replacen("\nend", "\n  OnCreate = FormCreate\nend", 1)),
                    _ => data,
                };
                files.push((format!("{}/{file}", extension::TEST_FOLDER), data));
            }
            files
        }
    }
}

fn test_name(package: &str) -> String {
    format!("Teste{package}")
}

/// O arquivo que a IDE abre depois de criar `file`.
pub fn project_to_open(file: &Path, kind: ProjectKind) -> PathBuf {
    if kind != ProjectKind::Package {
        return file.with_extension("lpi");
    }
    let name = test_name(&file.file_stem().unwrap_or_default().to_string_lossy());
    file.with_file_name(extension::TEST_FOLDER).join(name).with_added_extension("lpi")
}

fn listed_unit(file: &str, unit: &str) -> String {
    format!(
        "      <Unit>\n        <Filename Value=\"{file}\"/>\n        <IsPartOfProject Value=\"True\"/>\n        \
         <UnitName Value=\"{unit}\"/>\n      </Unit>\n"
    )
}

fn program_files(name: &str, kind: ProjectKind) -> Vec<(String, Vec<u8>)> {
    let lpi = project_xml(name, kind);
    let resource = {
        let settings = Settings::read(&lpi);
        pascraft_resource::write(&update(Vec::new(), &settings, &lpi, Some(default_icon())))
    };
    let text = |text: String| text.replace('\n', "\r\n").into_bytes();
    let mut files = vec![
        (format!("{name}.lpi"), text(lpi)),
        (format!("{name}.lpr"), text(program_source(name, kind))),
        (format!("{name}.ico"), default_icon().to_vec()),
        (format!("{name}.res"), resource),
    ];
    if kind.has_form() {
        let unit = new_form_unit("Unit1", "Form1");
        let unit = if kind == ProjectKind::Lmx { lmx_unit(&unit) } else { unit };
        files.push(("unit1.pas".into(), text(unit)));
        files.push(("unit1.lfm".into(), text(new_form_lfm("Form1"))));
    }
    files
}

/// Por que não dá para criar este projeto.
pub fn check_new_project(file: &Path, kind: ProjectKind) -> Result<(), String> {
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    if name.is_empty() {
        return Err("Dê um nome ao projeto.".into());
    }
    if !pascraft_files::is_free_name(&name) {
        return Err(format!("\"{name}\" não serve como nome de programa em Pascal."));
    }
    if kind.has_form() && name.eq_ignore_ascii_case("unit1") {
        return Err("Unit1 já é o nome do primeiro formulário. Escolha outro.".into());
    }
    if kind == ProjectKind::Plugin && name.eq_ignore_ascii_case("PasCraftPlugin") {
        return Err("PasCraftPlugin já é o nome da biblioteca dos plugins. Escolha outro.".into());
    }
    let folder = file.parent().unwrap_or(Path::new(""));
    if !folder.is_absolute() {
        return Err("Escolha a pasta onde o projeto vai ficar.".into());
    }
    let mut names = match kind {
        ProjectKind::Window | ProjectKind::Lmx | ProjectKind::Console => {
            ["lpi", "lpr", "ico", "res"].map(|e| file.with_extension(e)).to_vec()
        }
        ProjectKind::Plugin => {
            let own = ["lpi", "lpr"].map(|e| file.with_extension(e));
            let fixed = ["plugin.json", "PasCraftPlugin.pas"].map(|n| folder.join(n));
            own.into_iter().chain(fixed).collect()
        }
        ProjectKind::Package => {
            let units = [extension::control_unit(&name), extension::register_unit(&name)];
            let units = units.map(|u| folder.join(u).with_added_extension("pas"));
            let own = [file.with_extension("lpk"), folder.join(extension::TEST_FOLDER)];
            own.into_iter().chain(units).collect()
        }
    };
    if kind.has_form() {
        names.extend(["unit1.pas", "unit1.lfm"].map(|n| folder.join(n)));
    }
    match names.iter().find(|path| path.exists()) {
        Some(path) => Err(format!("{} já existe. Escolha outro nome ou outra pasta.", path.display())),
        None => Ok(()),
    }
}

/// Cria um projeto, e a pasta dele. Recusa se algum arquivo já existir.
pub fn create_project(file: &Path, kind: ProjectKind) -> Result<(), String> {
    check_new_project(file, kind)?;
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let folder = file.parent().unwrap_or(Path::new(""));
    let failed = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(folder).map_err(|e| failed(folder, e))?;
    for (name, data) in project_files(&name, kind) {
        let path = folder.join(name);
        let parent = path.parent().unwrap_or(folder);
        std::fs::create_dir_all(parent).map_err(|e| failed(parent, e))?;
        std::fs::write(&path, data).map_err(|e| failed(&path, e))?;
    }
    Ok(())
}

/// Um formulário do projeto de que outro pode herdar.
#[derive(Debug, Clone, PartialEq)]
pub struct FormOrigin {
    pub class: String,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewForm {
    pub name: String,
    /// None: herda de TForm.
    pub origin: Option<FormOrigin>,
    /// O programa o cria ao iniciar.
    pub auto_create: bool,
    /// Um data module, que só guarda componentes que não aparecem na tela.
    pub module: bool,
}

impl NewForm {
    /// Como o .lpi chama este tipo.
    pub fn base(&self) -> &'static str {
        if self.module { "DataModule" } else { "Form" }
    }
}

/// Uma unit a criar no projeto, com ou sem formulário.
#[derive(Debug, Clone, PartialEq)]
pub struct NewUnit {
    pub unit: String,
    pub form: Option<NewForm>,
}

/// Um formulário ou módulo de dados do projeto.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectForm {
    pub class: String,
    pub name: String,
    pub unit: String,
    /// Um módulo de dados não pode ser o formulário principal.
    pub module: bool,
    /// A unit tem a variável dele.
    pub declared: bool,
}

impl NewUnit {
    /// O nome do arquivo, sem a pasta. Um nome com pontos fica como foi escrito, para dar para ler.
    pub fn file_name(&self, extension: &str) -> String {
        match self.unit.contains('.') {
            true => format!("{}.{extension}", self.unit),
            false => format!("{}.{extension}", self.unit.to_lowercase()),
        }
    }

    pub fn source(&self) -> String {
        let Some(form) = &self.form else {
            return format!(
                "unit {};\n\n{{$mode objfpc}}{{$H+}}\n\ninterface\n\nuses\n  Classes, SysUtils;\n\n\
                 implementation\n\nend.\n",
                self.unit
            );
        };
        let source = new_form_unit(&self.unit, &form.name);
        if form.module {
            return source
                .replacen(", Forms, Controls, Graphics, Dialogs", "", 1)
                .replacen("class(TForm)", "class(TDataModule)", 1);
        }
        match &form.origin {
            Some(origin) => source
                .replacen("Dialogs;", &format!("Dialogs, {};", origin.unit), 1)
                .replacen("class(TForm)", &format!("class({})", origin.class), 1),
            None => source,
        }
    }

    pub fn lfm(&self) -> Option<String> {
        let form = self.form.as_ref()?;
        let name = &form.name;
        if form.module {
            return Some(format!(
                "object {name}: T{name}\n  Height = 320\n  HorizontalOffset = 300\n  \
                 VerticalOffset = 200\n  Width = 480\nend\n"
            ));
        }
        Some(match form.origin {
            Some(_) => format!("inherited {name}: T{name}\n  Caption = '{name}'\nend\n"),
            None => new_form_lfm(name),
        })
    }
}

pub fn new_form_lfm(form: &str) -> String {
    format!(
        "object {form}: T{form}\n  Left = 300\n  Height = 320\n  Top = 200\n  Width = 480\n  \
         Caption = '{form}'\nend\n"
    )
}

pub fn new_form_unit(unit: &str, form: &str) -> String {
    format!(
        "unit {unit};\n\n{{$mode objfpc}}{{$H+}}\n\ninterface\n\nuses\n  Classes, SysUtils, Forms, \
         Controls, Graphics, Dialogs;\n\ntype\n  T{form} = class(TForm)\n  private\n\n  public\n\n  \
         end;\n\nvar\n  {form}: T{form};\n\nimplementation\n\n{{$R *.lfm}}\n\nend.\n"
    )
}

/// A unit de um formulário da LCL, como ela é em um projeto só do LMX.
pub fn lmx_unit(source: &str) -> String {
    source
        .replacen("Forms, Controls, Graphics, Dialogs", "LMX.Forms, LMX.Controls, LMX.Graphics", 1)
        .replacen("class(TForm)", &format!("class({LMX_FORM})"), 1)
}

fn program_source(name: &str, kind: ProjectKind) -> String {
    if kind == ProjectKind::Lmx {
        return format!(
            "program {name};\n\n{{$mode objfpc}}{{$H+}}\n\nuses\n  LMX.Forms, Unit1;\n\n{{$R *.res}}\n\nbegin\n  \
             Application.Initialize;\n  Application.CreateForm(TForm1, Form1);\n  Application.Run;\nend.\n"
        );
    }
    if kind == ProjectKind::Console {
        return format!(
            "program {name};\n\n{{$mode objfpc}}{{$H+}}\n\nuses\n  {{$IFDEF UNIX}}\n  cthreads,\n  \
             {{$ENDIF}}\n  Classes, SysUtils;\n\n{{$R *.res}}\n\nbegin\n  WriteLn('Meu primeiro programa.');\nend.\n"
        );
    }
    format!(
        "program {name};\n\n{{$mode objfpc}}{{$H+}}\n\nuses\n  {{$IFDEF UNIX}}\n  cthreads,\n  \
         {{$ENDIF}}\n  Interfaces, // widgetset da LCL\n  Forms, Unit1;\n\n{{$R *.res}}\n\nbegin\n  \
         RequireDerivedFormResource := True;\n  Application.Initialize;\n  \
         Application.CreateForm(TForm1, Form1);\n  Application.Run;\nend.\n"
    )
}

/// O pacote do LMX e a classe de que os formulários dele herdam.
pub const LMX: &str = "LMX";
pub const LMX_FORM: &str = "TLMXForm";
/// A página da paleta com o CraftDAC, os componentes de banco.
pub const DATABASE_PAGE: &str = "CraftDAC";

const LCL_PACKAGE: &str = r#"    <RequiredPackages>
      <Item>
        <PackageName Value="LCL"/>
      </Item>
    </RequiredPackages>
"#;

const FORM_UNIT: &str = r#"      <Unit>
        <Filename Value="unit1.pas"/>
        <IsPartOfProject Value="True"/>
        <ComponentName Value="Form1"/>
        <HasResources Value="True"/>
        <ResourceBaseClass Value="Form"/>
        <UnitName Value="Unit1"/>
      </Unit>
"#;

/// Onde saem o programa e as units de um projeto novo: `win64/Debug`, como no Delphi.
pub const EXE_FOLDER: &str = "$(TargetOS)/$(BuildMode)";
pub const UNIT_FOLDER: &str = "$(TargetOS)/$(BuildMode)/units";

fn project_xml(name: &str, kind: ProjectKind) -> String {
    let target = format!("{EXE_FOLDER}/{name}");
    let (graphical, packages) = match kind {
        ProjectKind::Window => ("True", LCL_PACKAGE.to_owned()),
        ProjectKind::Lmx => ("True", LCL_PACKAGE.replace("\"LCL\"", &format!("\"{LMX}\""))),
        _ => ("False", String::new()),
    };
    let form = if kind.has_form() { FORM_UNIT } else { "" };
    let manifest = match kind {
        ProjectKind::Window => "\n      <UseXPManifest Value=\"True\"/>",
        // O LMX desenha na escala de cada tela
        ProjectKind::Lmx => {
            "\n      <UseXPManifest Value=\"True\"/>\n      <XPManifest>\n        \
             <DpiAware Value=\"True/PM_V2\"/>\n      </XPManifest>"
        }
        _ => "",
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<CONFIG>
  <ProjectOptions>
    <Version Value="12"/>
    <General>
      <SessionStorage Value="InProjectDir"/>
      <Title Value="{name}"/>
      <ResourceType Value="res"/>{manifest}
      <Icon Value="0"/>
    </General>
    <BuildModes>
      <Item Name="Debug" Default="True"/>
      <Item Name="Release">
        <CompilerOptions>
          <Version Value="11"/>
          <Target>
            <Filename Value="{target}"/>
          </Target>
          <SearchPaths>
            <IncludeFiles Value="$(ProjOutDir)"/>
            <UnitOutputDirectory Value="{UNIT_FOLDER}"/>
          </SearchPaths>
          <CodeGeneration>
            <SmartLinkUnit Value="True"/>
            <Optimizations>
              <OptimizationLevel Value="3"/>
            </Optimizations>
          </CodeGeneration>
          <Linking>
            <Debugging>
              <GenerateDebugInfo Value="False"/>
              <StripSymbols Value="True"/>
            </Debugging>
            <LinkSmart Value="True"/>
            <Options>
              <Win32>
                <GraphicApplication Value="{graphical}"/>
              </Win32>
            </Options>
          </Linking>
        </CompilerOptions>
      </Item>
    </BuildModes>
    <PublishOptions>
      <Version Value="2"/>
    </PublishOptions>
    <RunParams>
      <FormatVersion Value="2"/>
    </RunParams>
{packages}    <Units>
      <Unit>
        <Filename Value="{name}.lpr"/>
        <IsPartOfProject Value="True"/>
      </Unit>
{form}    </Units>
  </ProjectOptions>
  <CompilerOptions>
    <Version Value="11"/>
    <Target>
      <Filename Value="{target}"/>
    </Target>
    <SearchPaths>
      <IncludeFiles Value="$(ProjOutDir)"/>
      <UnitOutputDirectory Value="{UNIT_FOLDER}"/>
    </SearchPaths>
    <Linking>
      <Options>
        <Win32>
          <GraphicApplication Value="{graphical}"/>
        </Win32>
      </Options>
    </Linking>
  </CompilerOptions>
</CONFIG>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_hidden_messages() {
        let other = "  <CompilerOptions>\n    <Other><CompilerMessages><IgnoredMessages idx5024=\"True\" \
                     idx5028=\"False\" idx4046=\"True\"/></CompilerMessages></Other>";
        let text = project_xml("demo", ProjectKind::Window).replacen("\n  <CompilerOptions>", &format!("\n{other}"), 1);
        let options = Project::parse(&text, Path::new("p.lpi"), Path::new("")).unwrap().options;
        let hidden: Vec<_> = options.iter().filter(|o| o.starts_with("-vm")).collect();
        assert_eq!(hidden, ["-vm5024", "-vm4046"]);
    }

    #[test]
    fn reads_its_own_project() {
        let file = Path::new(r"C:\x\demo.lpi");
        let p = Project::parse(&project_xml("demo", ProjectKind::Window), file, Path::new(r"C:\lazarus")).unwrap();
        assert_eq!(p.main, Path::new(r"C:\x\demo.lpr"));
        assert_eq!(p.units.len(), 2);
        assert_eq!(p.executable, Path::new(r"C:\x\win64\Debug\demo.exe"));
        assert_eq!(p.unit_output, Path::new(r"C:\x\win64\Debug\units"));
        assert!(p.graphical && p.manifest);
        assert_eq!(p.packages, [("LCL".to_owned(), None)]);
        assert_eq!(p.options, ["-MObjFPC", "-Scghi", "-O1", "-gw3", "-gl"]);
        let release = Project::parse_mode(&project_xml("demo", ProjectKind::Window), file, Path::new(""), Some("Release"));
        let release = release.unwrap();
        assert_eq!(release.executable, Path::new(r"C:\x\win64\Release\demo.exe"));
        assert_eq!(release.options, ["-MObjFPC", "-Scghi", "-O3", "-CX", "-XX", "-Xs"]);
        assert!(release.graphical);
    }

    #[test]
    fn turns_optimization_off() {
        let level = r#"<CodeGeneration><Optimizations><OptimizationLevel Value="0"/></Optimizations></CodeGeneration>"#;
        let old = "\n  </CompilerOptions>";
        let xml = project_xml("demo", ProjectKind::Window).replacen(old, &format!("{level}{old}"), 1);
        assert!(xml.contains(level));
        let p = Project::parse(&xml, Path::new("demo.lpi"), Path::new("")).unwrap();
        assert!(p.options.contains(&"-O-".to_owned()), "{:?}", p.options);
    }

    #[test]
    fn adds_packages_to_any_project_file() {
        let new = [("LCL".to_owned(), None), ("A&B".to_owned(), Some(PathBuf::from(r"D:\x.lpk")))];
        let read = |text: &str| {
            Project::parse(text, Path::new(r"C:\p.lpi"), Path::new("")).unwrap().packages
        };
        let modern = project_xml("demo", ProjectKind::Window);
        let result = add_packages(&modern, &new).unwrap();
        assert_eq!(read(&result)[1], ("A&B".to_owned(), Some(PathBuf::from(r"D:\x.lpk"))));
        assert!(add_packages(&result, &new).is_none(), "uma vez só");
        let old = modern
            .replace("<RequiredPackages>", "<RequiredPackages Count=\"1\">")
            .replace("<Item>\n        <Pack", "<Item1>\n        <Pack")
            .replace("</Item>\n    </Req", "</Item1>\n    </Req")
            .replace('\n', "\r\n");
        let result = add_packages(&old, &new).unwrap();
        assert!(result.contains("Count=\"2\"") && result.contains("</Item2>\r\n    </Req"), "{result}");
        assert_eq!(read(&result).len(), 2);
        let (start, end) = (modern.find("    <RequiredP").unwrap(), modern.find("    <Units").unwrap());
        let none = format!("{}{}", &modern[..start], &modern[end..]);
        assert_eq!(read(&add_packages(&none, &new).unwrap()).len(), 2);

        // Tirar é o contrário, nas duas formas
        let gone = |name: &str| vec![name.to_owned()];
        let added = add_packages(&modern, &new).unwrap();
        assert_eq!(remove_packages(&added, &gone("a&b")).unwrap(), modern);
        assert!(remove_packages(&modern, &gone("a&b")).is_none(), "ele não está lá");
        let added = add_packages(&old, &new).unwrap();
        assert_eq!(remove_packages(&added, &gone("A&B")).unwrap(), old);
        let first = remove_packages(&added, &gone("LCL")).unwrap();
        assert!(first.contains("Count=\"1\"") && first.contains("<Item1>") && !first.contains("Item2"), "{first}");
        assert_eq!(read(&first)[0].0, "A&B");
    }

    #[test]
    fn unknown_macros_are_dropped() {
        let lazarus = Path::new(r"C:\lazarus");
        let list = split_paths("a;$(Nada)/b;$(LazarusDir)/c", Path::new("p"), &Macros { lazarus, platform: Platform::Win64, mode: "" }, "");
        assert_eq!(list, [Path::new("p/a"), Path::new(r"C:\lazarus/c")]);
    }
}
