//! Model: separa o código em partes. Serve às cores do editor e à leitura das units.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Keyword,
    Identifier,
    Number,
    String,
    Comment,
    Directive,
    Symbol,
}

/// O que ficou aberto no fim da linha anterior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Code,
    /// { ... }, com a quantidade aberta (o modo objfpc aceita um dentro do outro)
    Brace(u16),
    /// (* ... *)
    Paren(u16),
    Directive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Pascal,
    Form,
    Plain,
}

impl Language {
    pub fn of(path: &std::path::Path) -> Self {
        let extension = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        match extension.as_str() {
            "pas" | "pp" | "lpr" | "dpr" | "inc" | "p" => Self::Pascal,
            "lfm" | "dfm" => Self::Form,
            _ => Self::Plain,
        }
    }
}

pub const KEYWORDS: &[&str] = &[
    "absolute", "abstract", "and", "array", "as", "asm", "begin", "case", "class", "const",
    "constructor", "default", "destructor", "dispinterface", "div", "do", "downto", "else", "end",
    "except", "exports", "external", "file", "finalization", "finally", "for", "function",
    "generic", "goto", "if", "implementation", "in", "inherited", "initialization", "inline",
    "interface", "is", "label", "library", "mod", "nil", "not", "object", "of", "operator", "or",
    "out", "overload", "override", "packed", "private", "procedure", "program", "property",
    "protected", "public", "published", "raise", "record", "reintroduce", "repeat",
    "resourcestring", "set", "shl", "shr", "specialize", "stdcall", "strict", "string", "then",
    "threadvar", "to", "try", "type", "unit", "until", "uses", "var", "virtual", "while", "with",
    "xor",
];
const FORM_KEYWORDS: &[&str] = &["end", "false", "inherited", "inline", "item", "object", "true"];

fn is_keyword(word: &str, language: Language) -> bool {
    let list = if language == Language::Form { FORM_KEYWORDS } else { KEYWORDS };
    word.len() <= 16 && list.binary_search(&word.to_ascii_lowercase().as_str()).is_ok()
}

/// Continua um comentário a partir de `at`. Devolve onde ele acaba e o que continua aberto.
fn comment(line: &[u8], mut at: usize, state: State) -> (usize, State) {
    let (open, close, mut depth): (&[u8], &[u8], u16) = match state {
        State::Brace(depth) => (b"{", b"}", depth),
        State::Paren(depth) => (b"(*", b"*)", depth),
        _ => (b"", b"}", 1),
    };
    while at < line.len() {
        if line[at..].starts_with(close) {
            at += close.len();
            depth -= 1;
            if depth == 0 {
                return (at, State::Code);
            }
        } else if !open.is_empty() && line[at..].starts_with(open) {
            at += open.len();
            depth = depth.saturating_add(1);
        } else {
            at += 1;
        }
    }
    let state = match state {
        State::Brace(_) => State::Brace(depth),
        State::Paren(_) => State::Paren(depth),
        other => other,
    };
    (at, state)
}

/// Partes de uma linha. Os espaços ficam de fora.
pub fn tokens(line: &str, state: State, language: Language) -> (Vec<(Range<usize>, Kind)>, State) {
    let mut result = Vec::new();
    if language == Language::Plain {
        return (result, State::Code);
    }
    let bytes = line.as_bytes();
    let mut at = 0;
    let mut state = state;
    if state != State::Code {
        let kind = if state == State::Directive { Kind::Directive } else { Kind::Comment };
        let (end, next) = comment(bytes, 0, state);
        result.push((0..end, kind));
        (at, state) = (end, next);
    }
    while at < bytes.len() {
        let start = at;
        let c = bytes[at];
        let rest = &bytes[at..];
        let run = |from: usize, test: fn(&u8) -> bool| {
            from + bytes[from..].iter().take_while(|b| test(b)).count()
        };
        let kind = if c.is_ascii_whitespace() {
            at += 1;
            continue;
        } else if rest.starts_with(b"//") {
            at = bytes.len();
            Kind::Comment
        } else if rest.starts_with(b"{$") {
            (at, state) = comment(bytes, at + 1, State::Directive);
            Kind::Directive
        } else if c == b'{' && language == Language::Pascal {
            (at, state) = comment(bytes, at + 1, State::Brace(1));
            Kind::Comment
        } else if rest.starts_with(b"(*") {
            (at, state) = comment(bytes, at + 2, State::Paren(1));
            Kind::Comment
        } else if c == b'\'' {
            let end = bytes[at + 1..].iter().position(|b| *b == b'\'');
            at = end.map_or(bytes.len(), |end| at + end + 2);
            Kind::String
        } else if c == b'#' {
            at = run(at + 1, |b| b.is_ascii_hexdigit() || *b == b'$');
            Kind::String
        } else if c == b'$' || c == b'%' {
            at = run(at + 1, u8::is_ascii_hexdigit);
            if at > start + 1 { Kind::Number } else { Kind::Symbol }
        } else if c.is_ascii_digit() {
            at = run(at, |b| b.is_ascii_digit() || *b == b'_');
            // 1..10 é um intervalo, não um número com ponto
            if bytes.get(at) == Some(&b'.') && bytes.get(at + 1).is_some_and(u8::is_ascii_digit) {
                at = run(at + 1, u8::is_ascii_digit);
            }
            if matches!(bytes.get(at), Some(b'e' | b'E')) {
                let sign = usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
                let end = run(at + 1 + sign, u8::is_ascii_digit);
                if end > at + 1 + sign {
                    at = end;
                }
            }
            Kind::Number
        } else if c.is_ascii_alphabetic() || c == b'_' || c == b'&' || c >= 0x80 {
            at = run(at + 1, |b| b.is_ascii_alphanumeric() || *b == b'_' || *b >= 0x80);
            let word = &line[start..at];
            if is_keyword(word, language) { Kind::Keyword } else { Kind::Identifier }
        } else {
            at += 1;
            Kind::Symbol
        };
        result.push((start..at, kind));
    }
    (result, state)
}

/// Guarda o estado no começo de cada linha, para só reler o que mudou.
#[derive(Debug, Default)]
pub struct LineStates {
    states: Vec<State>,
}

impl LineStates {
    /// O estado no começo de `line`. `dirty_from`: primeira linha que mudou.
    pub fn at(
        &mut self,
        lines: &[String],
        line: usize,
        dirty_from: &mut usize,
        language: Language,
    ) -> State {
        self.states.truncate(dirty_from.saturating_add(1));
        *dirty_from = usize::MAX;
        if self.states.is_empty() {
            self.states.push(State::Code);
        }
        while self.states.len() <= line {
            let at = self.states.len() - 1;
            self.states.push(tokens(&lines[at], self.states[at], language).1);
        }
        self.states[line]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(line: &str, state: State) -> (Vec<(&str, Kind)>, State) {
        let (list, state) = tokens(line, state, Language::Pascal);
        (list.into_iter().map(|(r, k)| (&line[r], k)).collect(), state)
    }

    #[test]
    fn keyword_lists_are_sorted() {
        assert!(KEYWORDS.is_sorted() && FORM_KEYWORDS.is_sorted());
    }

    #[test]
    fn splits_pascal() {
        use Kind::*;
        let (list, state) = kinds("Begin x := 'it''s' + #13 + $FF; // ação", State::Code);
        assert_eq!(state, State::Code);
        assert_eq!(list[0], ("Begin", Keyword));
        assert_eq!(list[1], ("x", Identifier));
        assert!(list.contains(&("'it'", String)) && list.contains(&("#13", String)));
        assert!(list.contains(&("$FF", Number)));
        assert_eq!(list.last(), Some(&("// ação", Comment)));
        let (range, _) = kinds("1..10 1.5e-3", State::Code);
        assert_eq!(range[0], ("1", Number));
        assert_eq!(range.last(), Some(&("1.5e-3", Number)));
    }

    #[test]
    fn comments_cross_lines() {
        let (_, state) = kinds("a { b { c }", State::Code);
        assert_eq!(state, State::Brace(1));
        let (list, state) = kinds("d } end", state);
        assert_eq!((list[0], list[1]), (("d }", Kind::Comment), ("end", Kind::Keyword)));
        assert_eq!(state, State::Code);
        assert_eq!(kinds("{$mode objfpc}", State::Code).0, [("{$mode objfpc}", Kind::Directive)]);
        assert_eq!(kinds("(* x", State::Code).1, State::Paren(1));
    }
}
