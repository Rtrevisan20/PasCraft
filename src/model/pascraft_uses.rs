//! Model: põe uma unit no `uses` de um código, sem mexer no resto dele.

use std::ops::Range;

use super::pascraft_highlight::{Kind, Language, State, tokens};
use super::pascraft_unit_sync::{Token, apply, code_tokens, remove_from_program};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Interface,
    Implementation,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::Interface => "interface",
            Self::Implementation => "implementation",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Interface => Self::Implementation,
            Self::Implementation => Self::Interface,
        }
    }
}

/// Uma linha maior que isto continua na próxima.
const LINE: usize = 100;

fn at(tokens: &[Token], word: &str) -> Option<usize> {
    tokens.iter().position(|t| t.is(word))
}

/// Um programa tem um `uses` só; uma unit tem dois.
pub fn has_sections(source: &str) -> bool {
    let tokens = code_tokens(source);
    at(&tokens, "interface").is_some() && at(&tokens, "implementation").is_some()
}

/// A parte da unit onde está esta posição do texto.
pub fn section_at(source: &str, offset: usize) -> Section {
    let tokens = code_tokens(source);
    match at(&tokens, "implementation") {
        Some(start) if tokens[start].range.start <= offset => Section::Implementation,
        _ => Section::Interface,
    }
}

/// O `uses` de uma parte: do primeiro ao ponto e vírgula, pelas posições em `tokens`.
pub(super) fn clause(tokens: &[Token], section: Section) -> Option<Range<usize>> {
    let middle = at(tokens, "implementation").unwrap_or(tokens.len());
    let range = match section {
        Section::Interface => 0..middle,
        Section::Implementation => middle..tokens.len(),
    };
    // Depois da primeira declaração um "uses" seria outra coisa
    let start = range.start + at(&tokens[range], "uses")?;
    let end = start + tokens[start..].iter().position(|t| t.text == ";")?;
    Some(start..end)
}

/// Os nomes de um `uses`. None se falta um nome entre duas vírgulas.
fn names(tokens: &[Token], clause: &Range<usize>) -> Option<Vec<String>> {
    let items = tokens[clause.start + 1..clause.end].split(|t| t.text == ",");
    let name = |item: &[Token]| -> Option<String> {
        let name: String = item.iter().take_while(|t| !t.is("in")).map(|t| t.text).collect();
        (!name.is_empty()).then_some(name)
    };
    items.map(name).collect()
}

/// O que o código já usa, e em que parte.
pub fn used(source: &str) -> Vec<(String, Section)> {
    let tokens = code_tokens(source);
    let list = |section| {
        let names = clause(&tokens, section).and_then(|c| names(&tokens, &c)).unwrap_or_default();
        names.into_iter().map(move |name| (name, section))
    };
    list(Section::Interface).chain(list(Section::Implementation)).collect()
}

/// Os comentários de uma linha só neste trecho.
fn comments(source: &str, range: &Range<usize>) -> Vec<Range<usize>> {
    let (mut state, mut offset, mut result) = (State::Code, 0, Vec::new());
    for line in source.split('\n') {
        let (list, next) = tokens(line, state, Language::Pascal);
        let whole = matches!(state, State::Code) && matches!(next, State::Code);
        for (part, kind) in list {
            let part = offset + part.start..offset + part.end;
            if whole && kind == Kind::Comment && part.start >= range.start && part.end <= range.end {
                result.push(part);
            }
        }
        (state, offset) = (next, offset + line.len() + 1);
    }
    result
}

/// A unit que está comentada no `uses` volta para o lugar dela.
fn uncomment(source: &str, unit: &str, section: Section) -> Option<String> {
    let tokens = code_tokens(source);
    let list = clause(&tokens, section)?;
    let before = names(&tokens, &list)?;
    let range = tokens[list.start].range.start..tokens[list.end].range.end;
    for comment in comments(source, &range) {
        let text = &source[comment.clone()];
        let inside = [("{", "}"), ("(*", "*)"), ("//", "")]
            .iter()
            .find_map(|(open, close)| text.strip_prefix(open)?.trim_end().strip_suffix(close))?;
        let name = inside.trim_matches(|c: char| c == ',' || c.is_whitespace());
        if !name.eq_ignore_ascii_case(unit) {
            continue;
        }
        // A vírgula pode ter ficado dentro do comentário, fora dele, ou faltar
        for text in [inside.trim().to_owned(), format!("{name},"), format!(", {name}")] {
            let result = apply(source, vec![(comment.clone(), text)]);
            let tokens = code_tokens(&result);
            let after = clause(&tokens, section).and_then(|c| names(&tokens, &c));
            if after.is_some_and(|a| {
                a.len() == before.len() + 1
                    && a.iter().filter(|n| !n.eq_ignore_ascii_case(unit)).eq(before.iter())
            }) {
                return Some(result);
            }
        }
    }
    None
}

/// O código com a unit nesta parte. O erro diz por que ele já serve como está.
pub fn add(source: &str, unit: &str, section: Section) -> Result<String, String> {
    let own = super::pascraft_unit_sync::unit_name(source);
    if own.is_some_and(|own| own.eq_ignore_ascii_case(unit)) {
        return Err(format!("{unit} é esta própria unit."));
    }
    let section = if has_sections(source) { section } else { Section::Interface };
    let found = used(source).into_iter().find(|(name, _)| name.eq_ignore_ascii_case(unit));
    let mut source = std::borrow::Cow::Borrowed(source);
    match found {
        // O que está na interface vale também na implementation
        Some((_, Section::Interface)) => return Err(format!("{unit} já está no uses.")),
        Some((_, old)) if old == section => return Err(format!("{unit} já está no uses.")),
        // Nas duas partes não compila: sobe para a interface
        Some(_) => source = remove_from_program(&source, unit, None).into(),
        None => {}
    }
    if let Some(result) = uncomment(&source, unit, section) {
        return Ok(result);
    }
    let tokens = code_tokens(&source);
    if let Some(list) = clause(&tokens, section) {
        let end = tokens[list.end].range.start;
        let last = tokens[..list.end].iter().rposition(|t| t.text == ",");
        let line = |at: usize| source[..at].rfind('\n').map_or(0, |at| at + 1);
        // Quem escreve uma unit por linha continua assim
        let alone = last.is_some_and(|comma| comma > list.start && line(tokens[comma].range.start) != line(tokens[comma + 1].range.start));
        let long = source[line(end)..end].chars().count() + unit.len() + 3 > LINE;
        let text = if alone || long {
            let first = &tokens[list.end - 1].range;
            let line = &source[line(first.start)..];
            let indent: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            let indent = if indent.is_empty() { "  " } else { &indent };
            format!(",\n{indent}{unit}")
        } else {
            format!(", {unit}")
        };
        // Um comentário depois do último nome não pode engolir a vírgula
        let blank = source[..end].trim_end().len();
        let after_comment = source[line(blank)..blank].contains("//");
        let place = if after_comment { tokens[list.end - 1].range.end } else { end };
        return Ok(apply(&source, vec![(place..place, text)]));
    }
    let head = match section {
        Section::Interface if has_sections(&source) => at(&tokens, "interface"),
        Section::Implementation => at(&tokens, "implementation"),
        // "program Nome;", com ou sem parâmetros
        Section::Interface => tokens.iter().position(|t| t.text == ";").filter(|_| {
            tokens.first().is_some_and(|t| t.is("program") || t.is("library"))
        }),
    };
    let place = tokens[head.ok_or("Este arquivo não tem onde pôr um uses.")?].range.end;
    Ok(apply(&source, vec![(place..place, format!("\n\nuses\n  {unit};"))]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Section::*;

    const UNIT: &str = "unit Unit1;\n\ninterface\n\nuses\n  Classes, Forms;\n\nimplementation\n\n{$R *.lfm}\n\nend.\n";

    #[test]
    fn adds_to_each_section() {
        let code = add(UNIT, "SysUtils", Interface).unwrap();
        assert!(code.contains("  Classes, Forms, SysUtils;\n"), "{code}");
        let code = add(UNIT, "Math", Implementation).unwrap();
        assert!(code.contains("implementation\n\nuses\n  Math;\n\n{$R *.lfm}"), "{code}");
        assert!(code.contains("  Classes, Forms;"));
        assert!(add(UNIT, "classes", Implementation).unwrap_err().contains("já está"));
        assert!(add(UNIT, "Unit1", Interface).is_err());
        // Da implementation para a interface, sem repetir
        let up = add(&code, "Math", Interface).unwrap();
        assert_eq!(used(&up), [("Classes", Interface), ("Forms", Interface), ("Math", Interface)].map(|(n, s)| (n.to_owned(), s)));
        assert!(!up.contains("uses\n  ;"), "{up}");
    }

    #[test]
    fn keeps_the_way_the_person_writes() {
        let lines = UNIT.replace("Classes, Forms", "Classes,\n  Forms");
        assert!(add(&lines, "Math", Interface).unwrap().contains("  Forms,\n  Math;"));
        let long = UNIT.replace("Forms", &format!("{}, Forms", ["UmaUnitComNomeGrande"; 4].join(", ")));
        assert!(add(&long, "Math", Interface).unwrap().contains(" Forms,\n  Math;"));
        let ifdef = UNIT.replace("Forms", "{$IFDEF X} Forms {$ENDIF}");
        assert!(add(&ifdef, "Math", Interface).unwrap().contains("{$ENDIF}, Math;"));
        let note = UNIT.replace("Forms;", "Forms // a tela\n  ;");
        let code = add(&note, "Math", Interface).unwrap();
        assert!(code.contains("Forms, Math // a tela"), "{code}");
    }

    #[test]
    fn a_commented_unit_comes_back() {
        for (old, new) in [
            ("Classes, {Math,} Forms;", "Classes, Math, Forms;"),
            ("Classes, {Math} Forms;", "Classes, Math, Forms;"),
            ("Classes {, Math}, Forms;", "Classes , Math, Forms;"),
            ("Classes,\n  //Math,\n  Forms;", "Classes,\n  Math,\n  Forms;"),
            ("Classes, Forms (* Math *);", "Classes, Forms , Math;"),
        ] {
            let source = UNIT.replace("Classes, Forms;", old);
            assert_eq!(add(&source, "Math", Interface).unwrap(), UNIT.replace("Classes, Forms;", new));
        }
        // Um comentário que só fala dela fica
        let source = UNIT.replace("Forms;", "Forms {Math é grande};");
        assert!(add(&source, "Math", Interface).unwrap().contains("Forms {Math é grande}, Math;"));
    }

    #[test]
    fn programs_have_only_one() {
        let code = add("program Demo;\n\nbegin\nend.\n", "SysUtils", Implementation).unwrap();
        assert_eq!(code, "program Demo;\n\nuses\n  SysUtils;\n\nbegin\nend.\n");
        let code = add("program Demo;\nuses Classes;\nbegin\nend.\n", "Math", Interface).unwrap();
        assert!(code.contains("uses Classes, Math;"));
        assert!(add("// só um pedaço\n", "Math", Interface).is_err());
        assert_eq!(section_at(UNIT, UNIT.find("$R").unwrap()), Implementation);
        assert_eq!(section_at(UNIT, 20), Interface);
    }
}
