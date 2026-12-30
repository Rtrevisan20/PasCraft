//! Model: das units conhecidas, as que têm o nome que o compilador não achou.

use std::path::Path;

use super::pascraft_messages::Message;
use super::pascraft_unit_index::UnitIndex;
use super::pascraft_unit_sync::code_tokens;
use super::pascraft_uses::{Section, section_at, used};

/// Mais do que isto não ajuda a escolher: para ver todas há a janela de procurar unit.
const LIMIT: usize = 3;

/// O que resolve um erro.
#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    pub message: Message,
    /// O nome que falta, ou o campo sem componente.
    pub name: String,
    pub remedy: Remedy,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Remedy {
    /// Uma destas units no `uses` da parte onde o nome foi usado. As mais prováveis primeiro, e
    /// nunca vazia.
    Units { units: Vec<String>, section: Section },
    /// Este componente do formulário passa a ter o nome do campo.
    Component(String),
}

/// O que o FPC escreve: `Error: Identifier not found "TStringList"`.
pub fn missing_in(text: &str) -> Option<&str> {
    let (name, _) = text.split_once("Identifier not found \"")?.1.split_once('"')?;
    Some(name)
}

/// O que fazer com os erros deste arquivo. O código pode ter mudado de linha depois deles.
pub fn fixes(source: &str, path: &Path, messages: &[&Message], index: &UnitIndex) -> Vec<Fix> {
    let list = code_tokens(source);
    let starts: Vec<usize> = std::iter::once(0).chain(source.match_indices('\n').map(|(at, _)| at + 1)).collect();
    let line_of = |at: usize| starts.partition_point(|start| *start <= at);
    let in_uses = used(source);
    let fix = |message: &&Message| {
        let name = missing_in(&message.text)?;
        let same = (0..list.len()).filter(|at| list[*at].text.trim_start_matches('&').eq_ignore_ascii_case(name));
        let at = same.min_by_key(|at| {
            let start = list[*at].range.start;
            let line = line_of(start);
            let column = start - starts[line - 1] + 1;
            (line.abs_diff(message.line), column.abs_diff(message.column))
        })?;
        // Depois de um ponto, o nome teria de estar no que vem antes. Nos dois de "1..N", não
        let dot = |at: Option<usize>| at.is_some_and(|at| list[at].text == ".");
        if dot(at.checked_sub(1)) && !dot(at.checked_sub(2)) {
            return None;
        }
        let section = section_at(source, list[at].range.start);
        let here = |unit: &str| {
            let old = in_uses.iter().find(|(name, _)| name.eq_ignore_ascii_case(unit));
            old.is_some_and(|(_, old)| *old == Section::Interface || *old == section)
        };
        let mut units: Vec<String> = Vec::new();
        for found in index.exact(name) {
            let unit = found.unit;
            // As duas entram em todo programa sem estar no "uses"
            let always = ["system", "objpas"].iter().any(|u| unit.eq_ignore_ascii_case(u));
            if found.path != path && !always && !here(&unit) && !units.contains(&unit) {
                units.push(unit);
            }
        }
        units.truncate(LIMIT);
        let (message, name) = ((*message).clone(), name.to_owned());
        (!units.is_empty()).then_some(Fix { message, name, remedy: Remedy::Units { units, section } })
    };
    messages.iter().filter_map(fix).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::pascraft_messages::Severity;
    use crate::model::pascraft_unit_index::{Origin, tests as index};

    fn error(line: usize, column: usize, name: &str) -> Message {
        let text = format!("Error: Identifier not found \"{name}\"");
        Message { line, column, ..Message::new(Severity::Error, text) }
    }

    fn check(source: &str, message: Message) -> Option<(Section, String)> {
        let index = index::index(&[
            (index::unit("Classes", &[], &["TTStringList", "RFaz"]), Origin::Fpc),
            (index::unit("Outra", &["classes"], &["TTStringListar", "TTLista"]), Origin::Fpc),
            (index::unit("Nova", &["classes"], &["TTLista"]), Origin::Project),
            (index::unit("Mais", &[], &["TTLista"]), Origin::Library),
            (index::unit("Outro", &[], &["TTLista"]), Origin::Library),
            (index::unit("Math", &[], &["RMax"]), Origin::Fpc),
            (index::unit("Windows", &["classes"], &["RMax"]), Origin::Fpc),
            (index::unit("Usa", &["windows"], &[]), Origin::Fpc),
            (index::unit("System", &[], &["RSys"]), Origin::Fpc),
            (index::unit("U", &[], &["TTMeu"]), Origin::Project),
        ]);
        let found = fixes(source, Path::new("C:/fontes/U.pas"), &[&message], &index).pop()?;
        let Remedy::Units { units, section } = found.remedy else { return None };
        Some((section, units.join(",")))
    }

    #[test]
    fn reads_the_compiler() {
        assert_eq!(missing_in("Error: Identifier not found \"TStringList\""), Some("TStringList"));
        assert_eq!(missing_in("Error: Illegal qualifier"), None);
    }

    #[test]
    fn offers_the_units_that_have_the_name() {
        use Section::*;
        let some = |section, units: &str| Some((section, units.to_owned()));
        let code = "unit U;\ninterface\nvar A: tstringlist;\nimplementation\nuses Math;\nvar B: TStringList; C: TLista;\n\
                    begin\n  Sys; Classes.Nada; Max(1); Math.Faz; Classes.Faz; for A := 1..Faz\nend.";
        assert_eq!(check(code, error(3, 8, "tstringlist")), some(Interface, "Classes"));
        assert_eq!(check(code, error(6, 8, "TStringList")), some(Implementation, "Classes"));
        // A do projeto antes, e só as mais prováveis
        assert_eq!(check(code, error(6, 24, "TLista")).map(|f| f.1), Some("Nova,Mais,Outra".into()));
        // O próprio nome da unit
        assert_eq!(check(code, error(8, 8, "Classes")), some(Implementation, "Classes"));
        // Já está no uses, está sempre no programa, vem depois de um ponto, ou ninguém tem
        assert_eq!(check(&code.replace("uses Math", "uses Math, Windows"), error(8, 22, "Max")), None);
        assert_eq!(check(code, error(8, 3, "Sys")), None);
        assert_eq!(check(code, error(8, 35, "Faz")), None);
        assert_eq!(check(code, error(8, 16, "Nada")), None);
        assert_eq!(check(code, error(3, 1, "TMeu")), None);
        assert_eq!(check(code, error(8, 65, "Faz")), some(Implementation, "Classes"));
        // O uses da implementation não vale na interface
        let early = "unit U;\ninterface\nconst A = Max(1, 2);\nimplementation\nuses Math;\nend.";
        assert_eq!(check(early, error(3, 11, "Max")), some(Interface, "Math,Windows"));
        // O código andou depois do erro
        assert_eq!(check(&code.replace("var B", "\nvar B"), error(6, 8, "TStringList")), some(Implementation, "Classes"));
    }
}
