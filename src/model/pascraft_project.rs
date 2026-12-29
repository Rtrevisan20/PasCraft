//! Model: projetos do Lazarus (.lpi).

use std::path::{Path, PathBuf};

use roxmltree::{Document, Node};

use super::pascraft_files;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Project {
    pub file: PathBuf,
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

/// Troca as variáveis do Lazarus. None se sobrar alguma que a IDE não conhece.
pub fn expand_macros(text: &str, lazarus: &Path, output: &str) -> Option<String> {
    let text = text
        .replace("$(TargetCPU)", "x86_64")
        .replace("$(TargetOS)", "win64")
        .replace("$(SrcOS)", "win")
        .replace("$(LCLWidgetType)", "win32")
        .replace("$(BuildMode)", "Default")
        .replace("$(ProjOutDir)", output)
        .replace("$(ProjPath)", "")
        .replace("$(LazarusDir)", &lazarus.to_string_lossy());
    (!text.contains("$(")).then_some(text)
}

pub fn split_paths(list: &str, folder: &Path, lazarus: &Path, output: &str) -> Vec<PathBuf> {
    list.split(';')
        .filter(|p| !p.trim().is_empty())
        .filter_map(|p| expand_macros(p.trim(), lazarus, output))
        .map(|p| folder.join(p))
        .collect()
}

impl Project {
    pub fn load(file: &Path, lazarus: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
        Self::parse(&text, file, lazarus)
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

    pub fn folder(&self) -> &Path {
        self.file.parent().unwrap_or(Path::new(""))
    }

    pub fn name(&self) -> String {
        self.file.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }

    fn parse(text: &str, file: &Path, lazarus: &Path) -> Result<Self, String> {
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
            .and_then(|v| expand_macros(&v, lazarus, ""))
            .unwrap_or_default();
        let paths = |tag: &str| {
            value(&["SearchPaths", tag])
                .map(|v| split_paths(&v, folder, lazarus, &output))
                .unwrap_or_default()
        };

        let target = value(&["Target", "Filename"])
            .and_then(|v| expand_macros(&v, lazarus, &output))
            .filter(|v| !v.is_empty())
            .map_or_else(|| main.with_extension(""), |v| folder.join(v));
        let has_exe = target.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        let mut executable = target.into_os_string();
        if !has_exe {
            executable.push(".exe");
        }

        let mode = value(&["Parsing", "SyntaxOptions", "SyntaxMode"]);
        let mut flags = vec![format!("-M{}", mode.as_deref().unwrap_or("ObjFPC"))];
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
        Ok(Self {
            file: file.to_owned(),
            unit_paths: paths("OtherUnitFiles"),
            include_paths: paths("IncludeFiles"),
            unit_output: folder.join(&output),
            graphical: flag(&["Linking", "Options", "Win32", "GraphicApplication"]),
            manifest: manifest
                .and_then(|n| n.attribute("Value"))
                .is_some_and(|v| v.eq_ignore_ascii_case("true")),
            main,
            units,
            packages,
            executable: executable.into(),
            options: flags,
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

/// Um .res vazio ou com o manifesto que liga os controles modernos do Windows.
pub fn project_resource(with_manifest: bool) -> Vec<u8> {
    let manifest = include_bytes!("../../host/PasCraftHost.manifest");
    let mut res = Vec::new();
    let mut entry = |data: &[u8], kind: u16, name: u16, flags: u16| {
        res.extend((data.len() as u32).to_le_bytes());
        res.extend(32u32.to_le_bytes());
        for id in [0xFFFF, kind, 0xFFFF, name] {
            res.extend(id.to_le_bytes());
        }
        res.extend(0u32.to_le_bytes());
        res.extend(flags.to_le_bytes());
        res.extend([0; 10]); // idioma, versão e características
        res.extend(data);
        res.resize(res.len().next_multiple_of(4), 0);
    };
    entry(&[], 0, 0, 0); // todo .res de 32 bits começa com uma entrada vazia
    if with_manifest {
        entry(manifest, 24, 1, 0x1030);
    }
    res
}

/// Cria um projeto com um formulário vazio. Recusa se algum arquivo já existir.
pub fn create_project(file: &Path) -> Result<(), String> {
    let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    if !pascraft_files::is_pascal_identifier(&name) {
        return Err(format!("\"{name}\" não serve como nome de programa em Pascal."));
    }
    if name.eq_ignore_ascii_case("unit1") {
        return Err("Unit1 já é o nome do primeiro formulário. Escolha outro.".into());
    }
    let folder = file.parent().unwrap_or(Path::new(""));
    let files = [
        (file.with_extension("lpi"), project_xml(&name)),
        (file.with_extension("lpr"), program_source(&name)),
        (folder.join("unit1.pas"), new_form_unit("Unit1", "Form1")),
        (folder.join("unit1.lfm"), new_form_lfm("Form1")),
    ];
    let res = file.with_extension("res");
    if let Some(existing) =
        files.iter().map(|(path, _)| path).chain([&res]).find(|path| path.exists())
    {
        return Err(format!("{} já existe. Escolha uma pasta vazia.", existing.display()));
    }
    let failed = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    for (path, text) in &files {
        std::fs::write(path, text.replace('\n', "\r\n")).map_err(|e| failed(path, e))?;
    }
    std::fs::write(&res, project_resource(true)).map_err(|e| failed(&res, e))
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
}

/// Uma unit a criar no projeto, com ou sem formulário.
#[derive(Debug, Clone, PartialEq)]
pub struct NewUnit {
    pub unit: String,
    pub form: Option<NewForm>,
}

impl NewUnit {
    pub fn source(&self) -> String {
        let Some(form) = &self.form else {
            return format!(
                "unit {};\n\n{{$mode objfpc}}{{$H+}}\n\ninterface\n\nuses\n  Classes, SysUtils;\n\n\
                 implementation\n\nend.\n",
                self.unit
            );
        };
        let source = new_form_unit(&self.unit, &form.name);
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
        Some(match form.origin {
            Some(_) => format!("inherited {name}: T{name}\n  Caption = '{name}'\nend\n"),
            None => new_form_lfm(name),
        })
    }
}

/// Acrescenta a unit à lista do .lpi, sem mexer no resto. None se o arquivo não tem a forma
/// esperada.
pub fn add_unit(text: &str, file: &str, new: &NewUnit) -> Option<String> {
    let parse = |text: &str| Project::parse(text, Path::new("p.lpi"), Path::new("")).ok();
    let old = parse(text)?.units.len();
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let start = text.find("<Units")?;
    let end = start + text[start..].find("</Units>")?;
    let section = &text[start..end];
    // Os arquivos antigos numeram os itens: <Units Count="1"><Unit0>
    let count: Option<usize> = section
        .strip_prefix("<Units Count=\"")
        .and_then(|rest| rest.split('"').next()?.parse().ok());
    let tag = count.map_or("Unit".to_owned(), |count| format!("Unit{count}"));
    let mut lines = vec![
        format!("      <{tag}>"),
        format!("        <Filename Value=\"{file}\"/>"),
        "        <IsPartOfProject Value=\"True\"/>".to_owned(),
    ];
    if let Some(form) = &new.form {
        lines.push(format!("        <ComponentName Value=\"{}\"/>", form.name));
        lines.push("        <HasResources Value=\"True\"/>".to_owned());
        lines.push("        <ResourceBaseClass Value=\"Form\"/>".to_owned());
    }
    lines.push(format!("        <UnitName Value=\"{}\"/>", new.unit));
    lines.push(format!("      </{tag}>"));
    let item: String = lines.iter().map(|line| format!("{line}{newline}")).collect();
    let at = text[..end].rfind('\n').map_or(end, |line| line + 1);
    let at = if text[at..end].trim().is_empty() { at } else { end };
    let mut head = text[start..at].to_owned();
    if let Some(count) = count {
        let (from, to) = (format!("Count=\"{count}\""), format!("Count=\"{}\"", count + 1));
        head = head.replacen(&from, &to, 1);
    }
    let result = format!("{}{head}{item}{}", &text[..start], &text[at..]);
    // Só vale se o resultado for lido como esperado
    (parse(&result)?.units.len() == old + 1).then_some(result)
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

fn program_source(name: &str) -> String {
    format!(
        "program {name};\n\n{{$mode objfpc}}{{$H+}}\n\nuses\n  {{$IFDEF UNIX}}\n  cthreads,\n  \
         {{$ENDIF}}\n  Interfaces, // widgetset da LCL\n  Forms, Unit1;\n\n{{$R *.res}}\n\nbegin\n  \
         RequireDerivedFormResource := True;\n  Application.Initialize;\n  \
         Application.CreateForm(TForm1, Form1);\n  Application.Run;\nend.\n"
    )
}

fn project_xml(name: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<CONFIG>
  <ProjectOptions>
    <Version Value="12"/>
    <General>
      <SessionStorage Value="InProjectDir"/>
      <Title Value="{name}"/>
      <ResourceType Value="res"/>
      <UseXPManifest Value="True"/>
    </General>
    <BuildModes>
      <Item Name="Default" Default="True"/>
    </BuildModes>
    <PublishOptions>
      <Version Value="2"/>
    </PublishOptions>
    <RunParams>
      <FormatVersion Value="2"/>
    </RunParams>
    <RequiredPackages>
      <Item>
        <PackageName Value="LCL"/>
      </Item>
    </RequiredPackages>
    <Units>
      <Unit>
        <Filename Value="{name}.lpr"/>
        <IsPartOfProject Value="True"/>
      </Unit>
      <Unit>
        <Filename Value="unit1.pas"/>
        <IsPartOfProject Value="True"/>
        <ComponentName Value="Form1"/>
        <HasResources Value="True"/>
        <ResourceBaseClass Value="Form"/>
        <UnitName Value="Unit1"/>
      </Unit>
    </Units>
  </ProjectOptions>
  <CompilerOptions>
    <Version Value="11"/>
    <Target>
      <Filename Value="{name}"/>
    </Target>
    <SearchPaths>
      <IncludeFiles Value="$(ProjOutDir)"/>
      <UnitOutputDirectory Value="lib/$(TargetCPU)-$(TargetOS)"/>
    </SearchPaths>
    <Linking>
      <Options>
        <Win32>
          <GraphicApplication Value="True"/>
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
        let text = project_xml("demo").replacen("  <CompilerOptions>", other, 1);
        let options = Project::parse(&text, Path::new("p.lpi"), Path::new("")).unwrap().options;
        let hidden: Vec<_> = options.iter().filter(|o| o.starts_with("-vm")).collect();
        assert_eq!(hidden, ["-vm5024", "-vm4046"]);
    }

    #[test]
    fn adds_a_unit_to_the_project_file() {
        let form = NewForm { name: "Form2".into(), origin: None, auto_create: true };
        let new = NewUnit { unit: "Unit2".into(), form: Some(form) };
        let modern = project_xml("demo");
        let result = add_unit(&modern, "unit2.pas", &new).unwrap();
        assert!(result.contains("<ComponentName Value=\"Form2\"/>"));
        let units = Project::parse(&result, Path::new("p.lpi"), Path::new("")).unwrap().units;
        assert_eq!(units.last().unwrap(), Path::new("unit2.pas"));
        assert_eq!(units.len(), 3);

        let old = "<CONFIG><ProjectOptions>\r\n    <Units Count=\"1\">\r\n      <Unit0>\r\n        \
                   <Filename Value=\"a.lpr\"/>\r\n        <IsPartOfProject Value=\"True\"/>\r\n      \
                   </Unit0>\r\n    </Units>\r\n</ProjectOptions></CONFIG>";
        let result = add_unit(old, "unit2.pas", &new).unwrap();
        assert!(result.contains("Count=\"2\"") && result.contains("      <Unit1>\r\n"), "{result}");
        assert!(add_unit("<CONFIG/>", "unit2.pas", &new).is_none());
    }

    #[test]
    fn reads_its_own_project() {
        let file = Path::new(r"C:\x\demo.lpi");
        let p = Project::parse(&project_xml("demo"), file, Path::new(r"C:\lazarus")).unwrap();
        assert_eq!(p.main, Path::new(r"C:\x\demo.lpr"));
        assert_eq!(p.units.len(), 2);
        assert_eq!(p.executable, Path::new(r"C:\x\demo.exe"));
        assert_eq!(p.unit_output, Path::new(r"C:\x\lib/x86_64-win64"));
        assert!(p.graphical && p.manifest);
        assert_eq!(p.packages, [("LCL".to_owned(), None)]);
        assert_eq!(p.options, ["-MObjFPC", "-Scghi", "-O1", "-gw3", "-gl"]);
    }

    #[test]
    fn turns_optimization_off() {
        let level = r#"<CodeGeneration><Optimizations><OptimizationLevel Value="0"/></Optimizations></CodeGeneration>"#;
        let old = "</CompilerOptions>";
        let xml = project_xml("demo").replacen(old, &format!("{level}{old}"), 1);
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
        let modern = project_xml("demo");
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
    }

    #[test]
    fn unknown_macros_are_dropped() {
        let lazarus = Path::new(r"C:\lazarus");
        let list = split_paths("a;$(Nada)/b;$(LazarusDir)/c", Path::new("p"), lazarus, "");
        assert_eq!(list, [Path::new("p/a"), Path::new(r"C:\lazarus/c")]);
    }
}
