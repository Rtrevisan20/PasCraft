//! Model: o grupo de projetos, no formato .lpg do Lazarus, para abrir nos dois.

use std::path::{Path, PathBuf};

use roxmltree::Node;

use super::pascraft_lpi::escape;
use super::pascraft_project::{items, parse_xml};
use super::pascraft_project_list::{path_key, relative, same_path};

const EMPTY: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<CONFIG>\n  <ProjectGroup FileVersion=\"2\">\n    \
                     <Targets>\n    </Targets>\n  </ProjectGroup>\n</CONFIG>\n";
const TARGETS: [&str; 2] = ["ProjectGroup", "Targets"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Group {
    /// None: ainda não foi salvo.
    pub file: Option<PathBuf>,
    /// Os .lpi, na ordem da lista.
    pub projects: Vec<PathBuf>,
}

fn target(item: Node, folder: &Path) -> Option<PathBuf> {
    let name = item.attribute("FileName").filter(|name| !name.is_empty())?;
    // Sem os "..", para o mesmo projeto ter sempre o mesmo caminho
    std::path::absolute(folder.join(name.replace('/', "\\"))).ok()
}

fn is_project(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lpi"))
}

impl Group {
    pub fn contains(&self, project: &Path) -> bool {
        self.projects.iter().any(|p| same_path(p, project))
    }

    pub fn name(&self) -> String {
        let name = self.file.as_ref().and_then(|f| f.file_stem());
        name.map_or("Grupo não salvo".into(), |name| name.to_string_lossy().into_owned())
    }

    /// Tem vários projetos, e fechá-lo perderia a lista.
    pub fn is_unsaved(&self) -> bool {
        self.file.is_none() && self.projects.len() > 1
    }

    /// O grupo, e o projeto que estava ativo no Lazarus.
    pub fn read(file: &Path) -> Result<(Self, Option<PathBuf>), String> {
        let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
        Self::parse(&text, file)
    }

    fn parse(text: &str, file: &Path) -> Result<(Self, Option<PathBuf>), String> {
        let xml = parse_xml(text)?;
        if !xml.root_element().children().any(|n| n.has_tag_name("ProjectGroup")) {
            return Err("não é um grupo de projetos".into());
        }
        let folder = file.parent().unwrap_or(Path::new(""));
        let mut group = Self { file: Some(file.to_owned()), projects: Vec::new() };
        let mut active = None;
        for item in items(&xml, &TARGETS) {
            let Some(path) = target(item, folder).filter(|p| is_project(p)) else { continue };
            if item.attribute("Active").is_some_and(|a| a.eq_ignore_ascii_case("true")) {
                active = Some(path.clone());
            }
            if !group.contains(&path) {
                group.projects.push(path);
            }
        }
        Ok((group, active))
    }

    /// O texto do arquivo com estes projetos. O que o Lazarus guardou de cada um continua lá, e
    /// também os pacotes e os grupos de dentro, que aqui não aparecem.
    pub fn write(&self, old: Option<&str>, file: &Path) -> Result<String, String> {
        let old = old.unwrap_or(EMPTY);
        let xml = parse_xml(old)?;
        let folder = file.parent().unwrap_or(Path::new(""));
        let list = xml.descendants().find(|n| n.has_tag_name("Targets")).ok_or("não é um grupo de projetos")?;
        let known: Vec<(Option<PathBuf>, &str)> = items(&xml, &TARGETS)
            .into_iter()
            .map(|item| (target(item, folder), &old[item.range()]))
            .collect();
        let others = known.iter().filter(|(path, _)| !path.as_deref().is_some_and(is_project));
        let mut lines: Vec<String> = Vec::new();
        for project in &self.projects {
            let old = known.iter().find(|(path, _)| path.as_ref().is_some_and(|p| path_key(p) == path_key(project)));
            lines.push(old.map_or_else(
                || format!("<Target FileName=\"{}\"/>", escape(&relative("", folder, project))),
                |(_, text)| (*text).to_owned(),
            ));
        }
        lines.extend(others.map(|(_, text)| (*text).to_owned()));
        // A forma antiga numera os itens
        let numbered = list.attribute("Count").is_some()
            || known.iter().any(|(_, text)| text.starts_with("<Target1") || text.starts_with("<Target0"));
        let end = if old.contains("\r\n") { "\r\n" } else { "\n" };
        let mut body = String::new();
        for (index, line) in lines.iter().enumerate() {
            let line = if numbered { number(line, index + 1) } else { line.clone() };
            body += &format!("{end}      {line}");
        }
        let count = if numbered { format!(" Count=\"{}\"", lines.len()) } else { String::new() };
        let range = list.range();
        Ok(format!("{}<Targets{count}>{body}{end}    </Targets>{}", &old[..range.start], &old[range.end..]))
    }
}

/// `<Target>` ou `<Target3>` com este número.
fn number(item: &str, index: usize) -> String {
    let after = item.trim_start_matches("<Target").trim_start_matches(|c: char| c.is_ascii_digit());
    let after = match after.rfind("</Target") {
        Some(at) => format!("{}</Target{index}>", &after[..at]),
        None => after.to_owned(),
    };
    format!("<Target{index}{after}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_lazarus_wrote() {
        let file = Path::new("C:\\a\\Todos.lpg");
        let text = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<CONFIG>\n  <ProjectGroup FileVersion=\"2\">\n    \
                    <Targets>\n      <Target FileName=\"um/um.lpi\">\n        <BuildModes>\n          \
                    <Mode Name=\"Debug\" Compile=\"True\"/>\n        </BuildModes>\n      </Target>\n      \
                    <Target FileName=\"x.lpk\"/>\n      <Target FileName=\"../dois.lpi\" Active=\"True\"/>\n    \
                    </Targets>\n  </ProjectGroup>\n</CONFIG>\n";
        let (mut group, active) = Group::parse(text, file).unwrap();
        assert_eq!(group.projects, [PathBuf::from("C:\\a\\um\\um.lpi"), "C:\\dois.lpi".into()]);
        assert_eq!(active, Some("C:\\dois.lpi".into()));
        assert_eq!(group.name(), "Todos");

        group.projects.remove(1);
        group.projects.push("C:\\a\\três & 4\\t.lpi".into());
        let new = group.write(Some(text), file).unwrap();
        assert!(new.contains("Compile=\"True\"") && new.contains("x.lpk") && !new.contains("dois"), "{new}");
        assert!(new.contains("<Target FileName=\"três &amp; 4/t.lpi\"/>"), "{new}");
        assert_eq!(Group::parse(&new, file).unwrap().0, group);
        assert_eq!(group.write(Some(&new), file).unwrap().matches("<Target ").count(), 3);
    }

    #[test]
    fn writes_a_new_one_and_the_old_form() {
        let file = Path::new("C:\\a\\g.lpg");
        let group = Group { file: Some(file.into()), projects: vec!["C:\\a\\b.lpi".into(), "D:\\c.lpi".into()] };
        let text = group.write(None, file).unwrap();
        assert_eq!(Group::parse(&text, file).unwrap(), (group.clone(), None));
        let old = "<CONFIG><ProjectGroup FileVersion=\"1\"><Targets Count=\"2\"><Target1 FileName=\"z.lpi\"/>\
                   <Target2 FileName=\"b.lpi\"><A/></Target2></Targets></ProjectGroup></CONFIG>";
        let new = group.write(Some(old), file).unwrap();
        assert!(new.contains("<Targets Count=\"2\">") && new.contains("<Target1 FileName=\"b.lpi\"><A/></Target1>"), "{new}");
        assert_eq!(Group::parse(&new, file).unwrap().0, group);
        assert!(Group::parse("<CONFIG/>", file).is_err());
    }
}
