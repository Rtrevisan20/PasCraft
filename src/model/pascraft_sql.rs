//! Model: divide um texto SQL em partes, para as cores do editor.

use std::ops::Range;

use super::pascraft_highlight::Kind;

/// As palavras comuns aos bancos que os componentes atendem.
const KEYWORDS: &[&str] = &[
    "all", "and", "any", "as", "asc", "begin", "between", "by", "case", "cast", "coalesce",
    "commit", "create", "cross", "current_date", "current_time", "current_timestamp", "default",
    "delete", "desc", "distinct", "else", "end", "escape", "except", "exists", "false", "fetch",
    "first", "for", "from", "full", "group", "having", "in", "inner", "insert", "intersect",
    "into", "is", "join", "key", "left", "like", "limit", "merge", "natural", "not", "null",
    "offset", "on", "or", "order", "outer", "over", "partition", "primary", "recursive",
    "references", "returning", "right", "rollback", "rows", "select", "set", "table", "then",
    "true", "union", "unique", "update", "using", "values", "when", "where", "with",
];

/// Partes em ordem, sem buracos: juntas, são o texto inteiro.
pub fn tokens(text: &str) -> Vec<(Range<usize>, Kind)> {
    let mut result: Vec<(Range<usize>, Kind)> = Vec::new();
    let mut at = 0;
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        let until = |end: &str, from: usize| {
            rest[from..].find(end).map_or(rest.len(), |found| from + found + end.len())
        };
        let word = |from: usize| {
            let part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
            rest[from..].find(|c| !part(c)).map_or(rest.len(), |end| from + end)
        };
        let (length, kind) = match first {
            '-' if rest.starts_with("--") => {
                (rest.find('\n').unwrap_or(rest.len()), Kind::Comment)
            }
            '/' if rest.starts_with("/*") => (until("*/", 2), Kind::Comment),
            '\'' => (until("'", 1), Kind::String),
            '"' => (until("\"", 1), Kind::Identifier),
            '`' => (until("`", 1), Kind::Identifier),
            // :: é uma conversão do PostgreSQL
            ':' if rest.starts_with("::") => (2, Kind::Symbol),
            // Um parâmetro
            ':' if word(1) > 1 => (word(1), Kind::Directive),
            c if c.is_ascii_digit() => {
                let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.');
                (end.unwrap_or(rest.len()), Kind::Number)
            }
            c if c.is_alphabetic() || c == '_' => {
                let end = word(0);
                let lower = rest[..end].to_lowercase();
                let known = KEYWORDS.binary_search(&lower.as_str()).is_ok();
                (end, if known { Kind::Keyword } else { Kind::Identifier })
            }
            c => (c.len_utf8(), Kind::Symbol),
        };
        match result.last_mut() {
            Some((range, last)) if *last == kind && kind == Kind::Symbol => range.end = at + length,
            _ => result.push((at..at + length, kind)),
        }
        at += length;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_query() {
        assert!(KEYWORDS.is_sorted());
        let sql = "SELECT nome, 1.5 -- ação\nfrom \"Ação\" where id = :id and x::int <> 'd''água' /* a";
        let parts = tokens(sql);
        let kinds = |kind: Kind| -> Vec<&str> {
            parts.iter().filter(|(_, k)| *k == kind).map(|(r, _)| &sql[r.clone()]).collect()
        };
        assert_eq!(kinds(Kind::Keyword), ["SELECT", "from", "where", "and"]);
        assert_eq!(kinds(Kind::Directive), [":id"]);
        assert_eq!(kinds(Kind::Comment), ["-- ação", "/* a"]);
        assert_eq!(kinds(Kind::String), ["'d'", "'água'"]);
        assert_eq!(kinds(Kind::Number), ["1.5"]);
        assert_eq!(kinds(Kind::Identifier), ["nome", "\"Ação\"", "id", "x", "int"]);
        let all: String = parts.iter().map(|(r, _)| &sql[r.clone()]).collect();
        assert_eq!(all, sql);
        assert!(tokens("'aberto").len() == 1 && tokens("").is_empty() && tokens(":").len() == 1);
    }
}
