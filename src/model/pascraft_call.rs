//! Model: o que vem depois do nome escolhido na lista: em uma rotina, parênteses, aspas e o `;`;
//! em uma propriedade, o `:=`.

use super::pascraft_analysis::Item;
use super::pascraft_parser::SymbolKind;
use super::pascraft_text::Pos;

/// O texto depois do nome, dividido no lugar onde o cursor fica.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tail {
    pub before: String,
    pub after: String,
}

pub const ASSIGN: &str = " := ";

const STARTERS: &[&str] = &[
    "begin", "then", "else", "do", "try", "finally", "except", "repeat", "of", "initialization",
    "finalization",
];
/// Depois delas vem um nome, e não uma chamada.
const HEADERS: &[&str] =
    &["procedure", "function", "constructor", "destructor", "property", "class", "operator", "uses"];
const CONDITIONS: &[&str] = &["if", "while", "until", "for", "case", "with"];

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Sem textos nem comentários, para só sobrar código.
fn bare(line: &str) -> String {
    let mut result = String::new();
    let (mut text, mut comment) = (false, false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' if !comment => {
                text = !text;
                result.push('\'');
            }
            _ if text => {}
            '{' => comment = true,
            '}' => comment = false,
            _ if comment => {}
            '/' if chars.peek() == Some(&'/') => break,
            _ => result.push(c),
        }
    }
    result
}

/// O trecho da instrução que já está nesta linha.
fn segment(code: &str) -> &str {
    let mut from = code.rfind(';').map_or(0, |at| at + 1);
    let mut start = from;
    while let Some(first) = code[start..].find(is_word) {
        let at = start + first;
        let end = at + code[at..].find(|c| !is_word(c)).unwrap_or(code.len() - at);
        let word = &code[at..end];
        if STARTERS.iter().any(|w| w.eq_ignore_ascii_case(word)) {
            from = end;
        }
        start = end;
    }
    code[from..].trim_start()
}

fn is_text(kind: &str) -> bool {
    let kind = kind.to_lowercase();
    kind.ends_with("string") || matches!(kind.as_str(), "tcaption" | "ttranslatestring")
}

/// Os parâmetros sem um valor padrão: se precisa de algum, e se o primeiro é um texto.
fn required(detail: &str) -> Option<bool> {
    let rest = detail.trim_start().strip_prefix('(')?;
    let mut level = 1;
    let end = rest.find(|c| {
        level += i32::from(c == '(') - i32::from(c == ')');
        level == 0
    })?;
    let first = rest[..end].split(';').next()?.trim();
    if first.is_empty() || first.contains('=') {
        return None;
    }
    let output = ["var ", "out "].iter().any(|w| first.to_lowercase().starts_with(w));
    let kind = first.split_once(':').map_or("", |(_, kind)| kind.trim());
    Some(is_text(kind) && !output)
}

/// `start` e `end`: a palavra que o nome vai substituir.
pub fn tail(item: &Item, lines: &[String], start: Pos, end: Pos) -> Tail {
    let nothing = Tail::default();
    if !item.kind.is_routine() && !item.assigns {
        return nothing;
    }
    let before = bare(&lines[start.line][..start.byte]);
    let after = lines[end.line][end.byte..].trim();
    let alone = after.is_empty() || after.starts_with("//") || after.starts_with('{');
    // No meio de uma instrução, só o nome
    if !alone && !after.starts_with(';') || before.trim_end().ends_with('@') {
        return nothing;
    }
    let part = segment(&before);
    let first = part.split(|c| !is_word(c)).next().unwrap_or_default().to_lowercase();
    if HEADERS.contains(&first.as_str()) {
        return nothing;
    }
    let assigned = part.split_once(":=").map(|(left, _)| left.trim());
    // Um evento recebe a rotina, e não o resultado dela
    let event = |left: &str| {
        let name = &left[left.trim_end_matches(is_word).len()..];
        name.len() > 2 && name[..2].eq_ignore_ascii_case("on") && name[2..].starts_with(char::is_uppercase)
    };
    if assigned.is_some_and(event) {
        return nothing;
    }
    let chain = |text: &str| text.chars().all(|c| is_word(c) || ".^[]()'".contains(c));
    let calls = chain(part) || first == "raise" || first == "inherited";
    // A linha de cima pode ainda não ter terminado
    let previous = lines[..start.line].iter().rev().map(|l| bare(l)).find(|l| !l.trim().is_empty());
    let continues = !before.contains(';')
        && segment(&before).len() == before.trim_start().len()
        && previous.is_some_and(|line| {
            let line = line.trim_end();
            !line.ends_with([';', ':']) && !segment(line).is_empty()
        });
    let balanced = part.matches('(').count() == part.matches(')').count();
    if item.assigns {
        // Só quando a propriedade é o que a instrução tem até aqui
        let whole = chain(part) && !continues && balanced;
        return if whole { Tail { before: ASSIGN.into(), after: String::new() } } else { nothing };
    }
    let next = lines[end.line + 1..].iter().find(|l| !l.trim().is_empty());
    let more = next.is_some_and(|l| {
        let word = l.trim_start().split(|c| !is_word(c)).next().unwrap_or_default();
        word.eq_ignore_ascii_case("else")
    });
    let ends = after.is_empty() && !continues && balanced && !more
        && !CONDITIONS.contains(&first.as_str())
        && (calls || assigned.is_some());
    let close = if ends { ";" } else { "" };

    match required(&item.detail) {
        Some(text) => {
            // Uma função costuma receber uma variável; um aviso, um texto escrito ali
            let quotes = text && calls && !continues && item.kind != SymbolKind::Function;
            let quote = if quotes { "'" } else { "" };
            Tail { before: format!("({quote}"), after: format!("{quote}){close}") }
        }
        // O valor de uma função pode continuar em outra coisa
        None if item.kind != SymbolKind::Function => Tail { before: close.into(), after: String::new() },
        None => nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete(kind: SymbolKind, detail: &str, code: &str) -> String {
        let (left, right) = code.split_once('|').unwrap();
        let lines: Vec<String> = format!("{left}{right}").split('\n').map(str::to_owned).collect();
        let at = Pos::new(left.matches('\n').count(), left.len() - left.rfind('\n').map_or(0, |n| n + 1));
        let assigns = kind == SymbolKind::Property;
        let item = Item { name: "Nome".into(), detail: detail.into(), kind, rank: 0, assigns };
        let tail = tail(&item, &lines, at, at);
        format!("{}|{}", tail.before, tail.after)
    }

    #[test]
    fn finishes_a_call() {
        use SymbolKind::{Constructor, Function, Procedure};
        let show = |code| complete(Procedure, "(const aMsg: string)", code);
        assert_eq!(show("begin\n  |"), "('|');");
        assert_eq!(show("  if A then |"), "('|');");
        assert_eq!(show("  A := 1; Dialogs.|"), "('|');");
        assert_eq!(show("  if A then\n    |\n  else\n    B;"), "('|')", "antes do else não vai ;");
        assert_eq!(show("  |;"), "('|')");
        assert_eq!(show("  |('a');"), "|", "a chamada já está escrita");
        assert_eq!(show("  | + 1"), "|");
        assert_eq!(show("procedure TForm1.|"), "|");
        assert_eq!(show("  P := @|"), "|");
        let click = |code| complete(Procedure, "(Sender: TObject)", code);
        assert_eq!(click("  Button1.OnClick := |"), "|");
        assert_eq!(click("begin\n  |"), "(|);");
        let number = |code| complete(Function, "(const S: string): Integer", code);
        assert_eq!(number("begin\n  X := |"), "(|);");
        assert_eq!(number("begin\n  if |"), "(|)");
        assert_eq!(number("begin\n  Mostra(|"), "(|)");
        assert_eq!(number("begin\n  X := A +\n    |"), "(|)", "a instrução veio da linha de cima");
        assert_eq!(complete(Function, ": string", "begin\n  X := |"), "|");
        assert_eq!(complete(Procedure, "", "begin\n  Lista.|"), ";|");
        assert_eq!(complete(Procedure, "(A: Integer = 0)", "begin\n  |"), ";|");
        assert_eq!(complete(Procedure, "(var S: string)", "begin\n  |"), "(|);");
        assert_eq!(complete(Constructor, "(const msg: string)", "begin\n  raise Exception.|"), "('|');");
        assert_eq!(complete(Constructor, "", "begin\n  L := TStringList.|"), ";|");
        assert_eq!(complete(SymbolKind::Var, "", "begin\n  |"), "|");
    }
    #[test]
    fn assigns_a_property() {
        let set = |code| complete(SymbolKind::Property, ": string", code);
        for code in ["begin\n  Edit1.|", "  if A then Edit1.|", "  A := 1; TEdit(Sender).|;", "  with B do\n    |"] {
            assert_eq!(set(code), " := |", "{code}");
        }
        for code in [
            "  if Edit1.|", "  X := Edit1.|", "  Mostra(Edit1.|", "  X := A +\n    Edit1.|", "  Edit1.| := 'a';",
            "  Edit1.| + 1", "  property |", "  while Edit1.|", "  case Edit1.|",
        ] {
            assert_eq!(set(code), "|", "{code}");
        }
    }
}
