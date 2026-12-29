//! Model: mudanças na lista de arquivos de um .lpi, sem mexer no resto do texto.
//! Todas devolvem None se o arquivo não tem a forma esperada.

use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use roxmltree::Node;

use super::pascraft_project::{attribute, items, parse_xml};

/// Uma unit na lista do projeto.
#[derive(Debug, Clone, PartialEq)]
pub struct ListedUnit {
    /// Como fica no .lpi: relativo à pasta do projeto.
    pub file: String,
    pub unit: String,
    /// O nome do formulário e o tipo dele: Form, DataModule ou Frame.
    pub form: Option<(String, &'static str)>,
}

const UNITS: [&str; 2] = ["ProjectOptions", "Units"];

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

fn newline(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// Resolve os ".." sem ir ao disco e ignora maiúsculas, como o Windows.
pub fn path_key(path: &Path) -> String {
    let mut result = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if result.file_name().is_some() => {
                result.pop();
            }
            part => result.push(part),
        }
    }
    result.to_string_lossy().to_lowercase()
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    path_key(a) == path_key(b)
}

fn is_file(item: Node, folder: &Path, path: &Path) -> bool {
    attribute(item, "Filename").is_some_and(|f| same_path(&folder.join(f), path))
}

/// O caminho a partir da pasta do projeto, com a barra que o .lpi usa. Em outro disco, inteiro.
pub fn relative(text: &str, folder: &Path, path: &Path) -> String {
    let (from, to): (Vec<_>, Vec<_>) = (folder.components().collect(), path.components().collect());
    let same = |(a, b): &(&Component, &Component)| {
        a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase()
    };
    let common = from.iter().zip(&to).take_while(same).count();
    if common == 0 {
        return path.display().to_string();
    }
    let up = from[common..].iter().map(|_| "..".to_owned());
    let down = to[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned());
    let parts: Vec<String> = up.chain(down).collect();
    parts.join(if text.contains("<PathDelim Value=\"\\\"/>") { "\\" } else { "/" })
}

/// O trecho com as linhas inteiras, se só houver espaços em volta.
fn lines_of(text: &str, range: Range<usize>) -> Range<usize> {
    let start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
    let end = text[range.end..].find('\n').map_or(text.len(), |at| range.end + at + 1);
    let alone =
        text[start..range.start].trim().is_empty() && text[range.end..end].trim().is_empty();
    if alone { start..end } else { range }
}

/// Os arquivos antigos numeram os itens, <Units Count="1"><Unit0>, e os novos não.
fn renumber(text: String) -> Option<String> {
    let mut changes: Vec<(Range<usize>, String)> = Vec::new();
    {
        let xml = parse_xml(&text).ok()?;
        let list = items(&xml, &UNITS);
        let units = xml.descendants().find(|n| n.has_tag_name("Units"))?;
        if units.attribute("Count").is_none() {
            return Some(text.clone());
        }
        let count = units.attribute_node("Count")?.range_value();
        changes.push((count, list.len().to_string()));
        for (index, item) in list.iter().enumerate() {
            let (range, old) = (item.range(), item.tag_name().name());
            let name = format!("Unit{index}");
            changes.push((range.start + 1..range.start + 1 + old.len(), name.clone()));
            if let Some(end) = text[range.clone()].rfind("</") {
                let at = range.start + end + 2;
                changes.push((at..at + old.len(), name));
            }
        }
    }
    changes.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut text = text;
    for (range, new) in changes {
        text.replace_range(range, &new);
    }
    Some(text)
}

pub fn add_unit(text: &str, new: &ListedUnit) -> Option<String> {
    let line = newline(text);
    let at = {
        let xml = parse_xml(text).ok()?;
        let list = items(&xml, &UNITS);
        // Um projeto sempre tem ao menos o programa
        list.last()?.range().end
    };
    let mut lines = vec![
        "      <Unit>".to_owned(),
        format!("        <Filename Value=\"{}\"/>", escape(&new.file)),
        "        <IsPartOfProject Value=\"True\"/>".to_owned(),
    ];
    if let Some((form, base)) = &new.form {
        lines.push(format!("        <ComponentName Value=\"{form}\"/>"));
        lines.push("        <HasResources Value=\"True\"/>".to_owned());
        lines.push(format!("        <ResourceBaseClass Value=\"{base}\"/>"));
    }
    lines.push(format!("        <UnitName Value=\"{}\"/>", new.unit));
    lines.push("      </Unit>".to_owned());
    let item: String = lines.iter().map(|l| format!("{line}{l}")).collect();
    renumber(format!("{}{item}{}", &text[..at], &text[at..]))
}

/// Tira o arquivo da lista. Um que não está nela deixa o texto como era.
pub fn remove_unit(text: &str, folder: &Path, path: &Path) -> Option<String> {
    let range = {
        let xml = parse_xml(text).ok()?;
        let found = items(&xml, &UNITS).into_iter().find(|u| is_file(*u, folder, path));
        found.map(|u| lines_of(text, u.range()))
    };
    match range {
        Some(range) => renumber(format!("{}{}", &text[..range.start], &text[range.end..])),
        None => Some(text.to_owned()),
    }
}

/// Troca o nome do formulário desta unit.
pub fn set_form_name(text: &str, folder: &Path, path: &Path, form: &str) -> Option<String> {
    let xml = parse_xml(text).ok()?;
    let unit = items(&xml, &UNITS).into_iter().find(|u| is_file(*u, folder, path));
    let name = unit.and_then(|u| u.children().find(|n| n.has_tag_name("ComponentName")));
    let mut result = text.to_owned();
    if let Some(value) = name.and_then(|n| n.attribute_node("Value")) {
        result.replace_range(value.range_value(), form);
    }
    Some(result)
}

/// Troca o nome do arquivo e da unit, na mesma pasta.
pub fn rename_unit_file(
    text: &str,
    folder: &Path,
    path: &Path,
    file: &str,
    unit: &str,
) -> Option<String> {
    let xml = parse_xml(text).ok()?;
    let mut result = text.to_owned();
    let Some(item) = items(&xml, &UNITS).into_iter().find(|u| is_file(*u, folder, path)) else {
        return Some(result);
    };
    let value = |tag: &str| {
        let node = item.children().find(|n| n.has_tag_name(tag))?;
        node.attribute_node("Value").map(|a| a.range_value())
    };
    let name = value("Filename")?;
    let start = text[name.clone()].rfind(['/', '\\']).map_or(name.start, |at| name.start + at + 1);
    let mut changes = vec![(start..name.end, escape(file))];
    changes.extend(value("UnitName").map(|range| (range, unit.to_owned())));
    changes.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, new) in changes {
        result.replace_range(range, &new);
    }
    Some(result)
}

/// O que está escrito em uma das listas de pastas: "OtherUnitFiles" ou "IncludeFiles".
pub fn search_paths(text: &str, tag: &str) -> String {
    let value = |xml: &roxmltree::Document| {
        let mut node = xml.root_element();
        for name in ["CompilerOptions", "SearchPaths", tag] {
            node = node.children().find(|n| n.has_tag_name(name))?;
        }
        node.attribute("Value").map(str::to_owned)
    };
    parse_xml(text).ok().and_then(|xml| value(&xml)).unwrap_or_default()
}

/// Acrescenta uma pasta às que o compilador procura.
pub fn add_unit_path(text: &str, dir: &str) -> Option<String> {
    let old = search_paths(text, "OtherUnitFiles");
    let new = if old.is_empty() { dir.to_owned() } else { format!("{old};{dir}") };
    set_search_paths(text, "OtherUnitFiles", &new)
}

/// Troca uma das listas de pastas.
pub fn set_search_paths(text: &str, tag: &str, value: &str) -> Option<String> {
    if search_paths(text, tag) == value {
        return Some(text.to_owned());
    }
    let line = newline(text);
    let xml = parse_xml(text).ok()?;
    let find = |node: Node<'_, '_>, tag: &str| node.children().find(|n| n.has_tag_name(tag)).map(|n| n.id());
    let node = |id| xml.get_node(id);
    // Onde termina a etiqueta de abertura. None se ela já se fecha: <SearchPaths/>
    let inside = |node: Node| {
        let range = node.range();
        let first = node.first_child()?;
        (first.range().start > range.start).then_some(first.range().start)
    };
    let options = node(find(xml.root_element(), "CompilerOptions")?)?;
    let item = format!("<{tag} Value=\"{}\"/>", escape(value));
    let mut result = text.to_owned();
    let Some(paths) = find(options, "SearchPaths").and_then(node) else {
        let block = format!("{line}    <SearchPaths>{line}      {item}{line}    </SearchPaths>");
        result.insert_str(inside(options)?, &block);
        return Some(result);
    };
    let old = find(paths, tag).and_then(node).and_then(|n| n.attribute_node("Value"));
    match (old, inside(paths)) {
        (Some(old), _) => result.replace_range(old.range_value(), &escape(value)),
        (None, Some(at)) => result.insert_str(at, &format!("{line}      {item}")),
        (None, None) => {
            let block = format!("<SearchPaths>{line}      {item}{line}    </SearchPaths>");
            result.replace_range(paths.range(), &block);
        }
    }
    Some(result)
}

/// Esta pasta e as de dentro que têm código em Pascal.
pub fn source_folders(folder: &Path) -> Vec<PathBuf> {
    const SKIP: [&str; 5] = ["lib", "backup", "__history", "__recovery", "node_modules"];
    let (mut found, mut pending) = (Vec::new(), vec![(folder.to_owned(), 0)]);
    while let Some((folder, depth)) = pending.pop() {
        let mut code = false;
        for path in std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()) {
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            if path.is_dir() {
                if depth < 8 && !name.starts_with('.') && !SKIP.contains(&name.as_str()) {
                    pending.push((path, depth + 1));
                }
            } else {
                code |= [".pas", ".pp", ".inc"].iter().any(|e| name.ends_with(e));
            }
        }
        if code {
            found.push(folder);
        }
    }
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::pascraft_project::Project;

    const OLD: &str = r#"<CONFIG>
  <ProjectOptions>
    <PathDelim Value="\"/>
    <Units Count="3">
      <Unit0>
        <Filename Value="p.lpr"/>
        <IsPartOfProject Value="True"/>
      </Unit0>
      <Unit1>
        <Filename Value="unit1.pas"/>
        <IsPartOfProject Value="True"/>
        <ComponentName Value="Form1"/>
      </Unit1>
      <Unit2>
        <Filename Value="..\comum\util.pas"/>
        <IsPartOfProject Value="True"/>
      </Unit2>
    </Units>
  </ProjectOptions>
  <CompilerOptions>
    <Version Value="11"/>
  </CompilerOptions>
</CONFIG>
"#;

    fn folder() -> PathBuf {
        PathBuf::from(r"C:\dev\app")
    }

    fn read(text: &str) -> Project {
        Project::parse(text, &folder().join("p.lpi"), Path::new("")).unwrap()
    }

    #[test]
    fn removes_and_adds_in_a_numbered_list() {
        let text = remove_unit(OLD, &folder(), Path::new(r"C:\dev\app\UNIT1.pas")).unwrap();
        assert!(text.contains("Count=\"2\"") && !text.contains("Unit2"), "{text}");
        assert!(text.contains("</Unit0>\n      <Unit1>\n        <Filename Value=\"..\\comum"), "{text}");
        assert_eq!(read(&text).units.len(), 2);
        assert_eq!(remove_unit(OLD, &folder(), Path::new("outra.pas")).unwrap(), OLD);

        let new = ListedUnit { file: "a&b.pas".into(), unit: "b".into(), form: Some(("F".into(), "Frame")) };
        let text = add_unit(&text, &new).unwrap();
        assert!(text.contains("Count=\"3\"") && text.contains("<Unit2>\n        <Filename Value=\"a&amp;b"));
        assert_eq!(read(&text).units[2], folder().join("a&b.pas"));
        let text = remove_unit(&text, &folder(), Path::new(r"C:\dev\comum\util.pas")).unwrap();
        assert_eq!(read(&text).units.len(), 2);
        assert!(add_unit("<CONFIG/>", &new).is_none());
    }

    #[test]
    fn works_in_a_plain_list_with_windows_lines() {
        let plain = OLD.replace(" Count=\"3\"", "").replace("Unit0>", "Unit>").replace("Unit1>", "Unit>");
        let plain = plain.replace("Unit2>", "Unit>").replace('\n', "\r\n");
        let text = remove_unit(&plain, &folder(), Path::new(r"C:\dev\app\unit1.pas")).unwrap();
        assert!(!text.replace("\r\n", "").contains(['\r', '\n']) && !text.contains("Count"));
        let new = ListedUnit { file: "c.pas".into(), unit: "c".into(), form: None };
        let text = add_unit(&text, &new).unwrap();
        assert!(!text.replace("\r\n", "").contains(['\r', '\n']), "{text}");
        assert_eq!(read(&text).units.len(), 3);
    }

    #[test]
    fn changes_the_form_name() {
        let unit = folder().join("unit1.pas");
        let text = set_form_name(OLD, &folder(), &unit, "FormMain").unwrap();
        assert_eq!(text, OLD.replace("Form1", "FormMain"));
        assert_eq!(set_form_name(OLD, &folder(), Path::new("x.pas"), "F").unwrap(), OLD);
    }

    #[test]
    fn changes_the_search_paths() {
        assert_eq!(search_paths(OLD, "IncludeFiles"), "");
        let text = set_search_paths(OLD, "IncludeFiles", "a&b;$(ProjOutDir)").unwrap();
        let text = set_search_paths(&text, "OtherUnitFiles", r"modules\horse\src").unwrap();
        assert_eq!(search_paths(&text, "IncludeFiles"), "a&b;$(ProjOutDir)");
        let text = add_unit_path(&text, "x").unwrap();
        assert_eq!(search_paths(&text, "OtherUnitFiles"), r"modules\horse\src;x");
        assert_eq!(read(&text).unit_paths, [folder().join(r"modules\horse\src"), folder().join("x")]);
        let text = set_search_paths(&text, "OtherUnitFiles", "").unwrap();
        assert!(read(&text).unit_paths.is_empty());
    }

    #[test]
    fn renames_the_file_in_its_folder() {
        let util = Path::new(r"C:\dev\comum\util.pas");
        let old = OLD.replace("util.pas\"/>", "util.pas\"/><UnitName Value=\"util\"/>");
        let text = rename_unit_file(&old, &folder(), util, "Tools.pas", "Tools").unwrap();
        assert!(text.contains(r#"Value="..\comum\Tools.pas"/><UnitName Value="Tools"/>"#), "{text}");
        assert_eq!(read(&text).units.len(), 3);
    }

    #[test]
    fn finds_the_way_between_folders() {
        let to = |path: &str| relative(OLD, &folder(), Path::new(path));
        assert_eq!(to(r"C:\Dev\app\sub\a.pas"), r"sub\a.pas");
        assert_eq!(to(r"C:\dev\comum\a.pas"), r"..\comum\a.pas");
        assert_eq!(to(r"D:\x\a.pas"), r"D:\x\a.pas");
        assert_eq!(relative("", &folder(), Path::new(r"C:\dev\b\a.pas")), "../b/a.pas");
    }

    #[test]
    fn adds_a_search_folder_to_any_project_file() {
        let paths = |text: &str| read(text).unit_paths;
        let one = add_unit_path(OLD, r"..\um").unwrap();
        let two = add_unit_path(&one, r"..\dois").unwrap();
        assert_eq!(paths(&two), [folder().join(r"..\um"), folder().join(r"..\dois")]);
        for empty in ["<SearchPaths/>", "<SearchPaths></SearchPaths>", "<SearchPaths>\n      <Libraries Value=\"x\"/>\n    </SearchPaths>"] {
            let text = OLD.replace("<Version Value=\"11\"/>", empty);
            assert_eq!(paths(&add_unit_path(&text, "x").unwrap()), [folder().join("x")], "{empty}");
        }
        assert!(add_unit_path("<CONFIG/>", "x").is_none());
    }
}
