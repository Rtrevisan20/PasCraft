//! Model: lê o código como o compilador lê: segue as diretivas e os includes, sem comentários.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Place {
    /// Posição em `Source::files`. Zero é a própria unit.
    pub file: usize,
    pub line: usize,
    pub byte: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Word,
    Number,
    Text,
    Symbol,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub text: Box<str>,
    pub place: Place,
    /// `&type`: nunca é palavra reservada.
    pub escaped: bool,
}

impl Token {
    pub fn is(&self, text: &str) -> bool {
        !self.escaped
            && matches!(self.kind, TokenKind::Word | TokenKind::Symbol)
            && self.text.eq_ignore_ascii_case(text)
    }

    pub fn is_any(&self, list: &[&str]) -> bool {
        list.iter().any(|text| self.is(text))
    }
}

#[derive(Debug, Default)]
pub struct Source {
    pub files: Vec<PathBuf>,
    pub tokens: Vec<Token>,
    /// O que um `{$IFDEF}` deixa de fora, só no próprio arquivo.
    pub inactive: Vec<(Place, Place)>,
}

/// Acha um include: o nome escrito e o arquivo que o pede.
pub type FindInclude<'a> = &'a mut dyn FnMut(&str, &Path) -> Option<(PathBuf, String)>;

/// O que o FPC 3.2 para Windows de 64 bits define sozinho. A versão completa, como
/// VER3_2_4, vem de quem chama, conforme o compilador em uso.
const DEFINES: &[&str] = &[
    "fpc", "windows", "win64", "mswindows", "cpux86_64", "cpuamd64", "cpux64", "cpu64", "ver3",
    "ver3_2", "endian_little", "fpc_little_endian", "haswidestring",
    "fpc_has_unicodestring", "fpc_has_cpstring", "fpc_has_type_single", "fpc_has_type_double",
    "fpc_has_winlike_resources", "fpc_currency_is_int64", "lclwin32",
];
/// Os que mudam no Linux. Quem chama pede esse com o define `linux`.
const ONLY_WINDOWS: &[&str] =
    &["windows", "win32", "win64", "mswindows", "fpc_has_winlike_resources", "lclwin32"];
const ONLY_LINUX: &[&str] = &["linux", "unix"];
/// Os que mudam no de 32 bits. Quem chama pede esse com o define `cpui386`.
const ONLY_64: &[&str] = &["win64", "cpux86_64", "cpuamd64", "cpux64", "cpu64"];
pub const ONLY_32: &[&str] =
    &["win32", "cpui386", "cpu386", "cpux86", "cpu32", "cpu87", "fpc_has_type_extended"];
const MAX_INCLUDES: usize = 16;
/// O fim de um trecho que ainda não acabou.
const OPEN: Place = Place { file: 0, line: usize::MAX, byte: 0 };

struct Condition {
    outer: bool,
    active: bool,
    taken: bool,
    /// Depende do que a IDE não sabe, como `{$IFOPT}`.
    unknown: bool,
}

struct Lexer<'a> {
    source: Source,
    defines: HashSet<String>,
    conditions: Vec<Condition>,
    nested_comments: bool,
    interface_only: bool,
    done: bool,
    find: FindInclude<'a>,
}

/// `interface_only`: para em `implementation`, porque o resto não é visto de fora.
pub fn read(
    path: &Path,
    text: &str,
    defines: &[String],
    interface_only: bool,
    find: FindInclude,
) -> Source {
    let is_32 = defines.iter().any(|d| d.eq_ignore_ascii_case("cpui386"));
    let is_linux = defines.iter().any(|d| d.eq_ignore_ascii_case("linux"));
    let fits = |d: &str| !(is_linux && ONLY_WINDOWS.contains(&d));
    let all = DEFINES.iter().filter(|d| !is_32 || !ONLY_64.contains(d)).filter(|d| fits(d));
    let all = all.chain(ONLY_LINUX.iter().filter(|_| is_linux)).map(|d| (*d).to_owned());
    let asked = defines.iter().map(|d| d.to_lowercase()).filter(|d| fits(d));
    let mut lexer = Lexer {
        source: Source { files: vec![path.to_owned()], tokens: Vec::new(), inactive: Vec::new() },
        defines: all.chain(asked).collect(),
        conditions: Vec::new(),
        nested_comments: true,
        interface_only,
        done: false,
        find,
    };
    lexer.scan(text, 0, 0);
    if lexer.source.inactive.last().is_some_and(|(_, end)| *end == OPEN) {
        let line = text.matches('\n').count();
        let byte = text.len() - text.rfind('\n').map_or(0, |at| at + 1);
        lexer.source.inactive.last_mut().unwrap().1 = Place { file: 0, line, byte };
    }
    lexer.source
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

impl Lexer<'_> {
    fn active(&self) -> bool {
        self.conditions.last().is_none_or(|c| c.active)
    }

    /// Com certeza não será compilado.
    fn is_left_out(&self) -> bool {
        self.conditions.last().is_some_and(|c| !c.active && !c.unknown)
    }

    /// O último número da versão do FPC: 4 em 3.2.4.
    fn patch(&self) -> i64 {
        let number = |d: &String| d.strip_prefix("ver3_2_")?.parse().ok();
        self.defines.iter().find_map(number).unwrap_or(4)
    }

    fn defined(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.defines.contains(&name)
            || (name.starts_with("fpc_has_feature_") && name != "fpc_has_feature_support")
    }

    fn scan(&mut self, text: &str, file: usize, depth: usize) {
        let bytes = text.as_bytes();
        let (mut at, mut line, mut line_start) = (0, 0, 0);
        while at < bytes.len() && !self.done {
            let start = at;
            let rest = &bytes[at..];
            let run = |from: usize, test: fn(u8) -> bool| {
                from + bytes[from..].iter().take_while(|b| test(**b)).count()
            };
            let place = Place { file, line, byte: start - line_start };
            let kind = match rest[0] {
                b'\n' => {
                    at += 1;
                    line += 1;
                    line_start = at;
                    continue;
                }
                c if c.is_ascii_whitespace() => {
                    at += 1;
                    continue;
                }
                b'/' if rest.starts_with(b"//") => {
                    at = run(at, |b| b != b'\n');
                    continue;
                }
                b'{' | b'(' if rest[0] == b'{' || rest.starts_with(b"(*") => {
                    let brace = rest[0] == b'{';
                    let (open, close): (&[u8], &[u8]) =
                        if brace { (b"{", b"}") } else { (b"(*", b"*)") };
                    let directive = bytes.get(at + open.len()) == Some(&b'$');
                    let nested = self.nested_comments && !directive;
                    at += open.len();
                    let content = at;
                    let mut level = 1;
                    while at < bytes.len() {
                        if bytes[at..].starts_with(close) {
                            level -= 1;
                            if level == 0 {
                                break;
                            }
                            at += close.len();
                        } else if nested && bytes[at..].starts_with(open) {
                            level += 1;
                            at += open.len();
                        } else {
                            at += 1;
                        }
                    }
                    let end = at;
                    at = (at + close.len()).min(bytes.len());
                    for (offset, b) in bytes[start..at].iter().enumerate() {
                        if *b == b'\n' {
                            line += 1;
                            line_start = start + offset + 1;
                        }
                    }
                    // Os limites são sempre bytes ASCII, então o corte é válido
                    if directive && let Some(directive) = text.get(content + 1..end) {
                        let before = self.is_left_out();
                        self.directive(directive, file, depth);
                        let end = Place { file, line, byte: at - line_start };
                        match (before, self.is_left_out()) {
                            _ if file != 0 => {}
                            (false, true) => self.source.inactive.push((end, OPEN)),
                            (true, false) => {
                                if let Some(last) = self.source.inactive.last_mut() {
                                    last.1 = place;
                                }
                            }
                            _ => {}
                        }
                    }
                    continue;
                }
                b'\'' => {
                    at += 1;
                    while at < bytes.len() && bytes[at] != b'\n' {
                        at += 1;
                        if bytes[at - 1] == b'\'' {
                            break;
                        }
                    }
                    TokenKind::Text
                }
                b'#' => {
                    at = run(at + 1, |b| b.is_ascii_hexdigit() || b == b'$');
                    TokenKind::Text
                }
                b'$' | b'%' => {
                    at = run(at + 1, |b| b.is_ascii_hexdigit());
                    TokenKind::Number
                }
                c if c.is_ascii_digit() => {
                    at = run(at, |b| b.is_ascii_digit() || b == b'_');
                    if bytes.get(at) == Some(&b'.')
                        && bytes.get(at + 1).is_some_and(u8::is_ascii_digit)
                    {
                        at = run(at + 1, |b| b.is_ascii_digit());
                    }
                    if matches!(bytes.get(at), Some(b'e' | b'E')) {
                        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
                        at = run(at + 1 + sign, |b| b.is_ascii_digit());
                    }
                    TokenKind::Number
                }
                c if is_word_byte(c) => {
                    at = run(at, is_word_byte);
                    TokenKind::Word
                }
                b'&' if rest.get(1).is_some_and(|b| is_word_byte(*b)) => {
                    at = run(at + 1, is_word_byte);
                    TokenKind::Word
                }
                _ => {
                    let double = [b":=", b"..", b"<=", b">=", b"<>"];
                    at += if double.iter().any(|d| rest.starts_with(*d)) { 2 } else { 1 };
                    TokenKind::Symbol
                }
            };
            if !self.active() {
                continue;
            }
            let escaped = kind == TokenKind::Word && rest[0] == b'&';
            let content = &text[start + usize::from(escaped)..at];
            let token = Token { kind, text: content.into(), place, escaped };
            self.done = self.interface_only && token.is("implementation");
            self.source.tokens.push(token);
        }
    }

    fn directive(&mut self, text: &str, file: usize, depth: usize) {
        let name_end = text.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(text.len());
        let (name, rest) = text.split_at(name_end);
        let argument = rest.trim();
        let word = argument.split(|c: char| !(c.is_alphanumeric() || c == '_')).next();
        let word = word.unwrap_or_default().to_lowercase();
        let active = self.active();
        let unknown = self.conditions.last().is_some_and(|c| c.unknown);
        let condition = |test: bool| {
            let on = active && test;
            Condition { outer: active, active: on, taken: on, unknown }
        };
        match name.to_ascii_lowercase().as_str() {
            "ifdef" => self.conditions.push(condition(self.defined(&word))),
            "ifndef" => self.conditions.push(condition(!self.defined(&word))),
            "if" => self.conditions.push(condition(self.evaluate(argument))),
            "ifopt" => self.conditions.push(Condition { unknown: true, ..condition(false) }),
            "elseif" | "elifdef" | "elif" => {
                let test = self.evaluate(argument);
                if let Some(last) = self.conditions.last_mut() {
                    last.active = last.outer && !last.taken && test;
                    last.taken |= last.active;
                }
            }
            "else" => {
                if let Some(last) = self.conditions.last_mut() {
                    last.active = last.outer && !last.taken;
                    last.taken = true;
                }
            }
            "endif" | "ifend" => {
                self.conditions.pop();
            }
            _ if !active => {}
            "define" => {
                self.defines.insert(word);
            }
            "undef" => {
                self.defines.remove(&word);
            }
            "mode" => self.nested_comments = !word.starts_with("delphi") && word != "tp",
            "i" | "include" if rest.starts_with(char::is_whitespace) && depth < MAX_INCLUDES => {
                let wanted = argument.trim_matches('\'').trim();
                if wanted.is_empty() || wanted.starts_with('%') {
                    return;
                }
                let from = self.source.files[file].clone();
                if let Some((path, text)) = (self.find)(wanted, &from) {
                    self.source.files.push(path);
                    self.scan(&text, self.source.files.len() - 1, depth + 1);
                }
            }
            _ => {}
        }
    }

    /// Avalia `{$if ...}`.
    fn evaluate(&self, text: &str) -> bool {
        let mut words = Vec::new();
        let mut rest = text.trim();
        while let Some(first) = rest.chars().next() {
            let word = |c: char| c.is_alphanumeric() || c == '_';
            let end = if word(first) {
                rest.find(|c| !word(c)).unwrap_or(rest.len())
            } else if ["<=", ">=", "<>"].iter().any(|s| rest.starts_with(s)) {
                2
            } else {
                first.len_utf8()
            };
            words.push(rest[..end].to_lowercase());
            rest = rest[end..].trim_start();
        }
        Expression { lexer: self, words, at: 0 }.or(0) != 0
    }
}

struct Expression<'a, 'b> {
    lexer: &'a Lexer<'b>,
    words: Vec<String>,
    at: usize,
}

impl Expression<'_, '_> {
    fn eat(&mut self, text: &str) -> bool {
        let found = self.words.get(self.at).is_some_and(|w| w == text);
        self.at += usize::from(found);
        found
    }

    fn or(&mut self, depth: usize) -> i64 {
        let mut value = self.and(depth);
        while self.eat("or") {
            value |= self.and(depth);
        }
        value
    }

    fn and(&mut self, depth: usize) -> i64 {
        let mut value = self.compare(depth);
        while self.eat("and") {
            value &= self.compare(depth);
        }
        value
    }

    fn compare(&mut self, depth: usize) -> i64 {
        let left = self.term(depth);
        let Some(operator) = self.words.get(self.at).cloned() else { return left };
        let test: fn(&i64, &i64) -> bool = match operator.as_str() {
            "=" => i64::eq,
            "<>" => i64::ne,
            "<" => i64::lt,
            ">" => i64::gt,
            "<=" => i64::le,
            ">=" => i64::ge,
            _ => return left,
        };
        self.at += 1;
        let right = self.term(depth);
        i64::from(test(&left, &right))
    }

    fn term(&mut self, depth: usize) -> i64 {
        if depth > 32 {
            return 0;
        }
        if self.eat("not") {
            return i64::from(self.term(depth + 1) == 0);
        }
        if self.eat("(") {
            let value = self.or(depth + 1);
            self.eat(")");
            return value;
        }
        let Some(word) = self.words.get(self.at).cloned() else { return 0 };
        self.at += 1;
        match word.as_str() {
            "defined" | "undefined" | "declared" | "sizeof" => {
                let parenthesis = self.eat("(");
                let name = self.words.get(self.at).cloned().unwrap_or_default();
                self.at += 1;
                if parenthesis {
                    self.eat(")");
                }
                match word.as_str() {
                    "defined" => i64::from(self.lexer.defined(&name)),
                    "undefined" => i64::from(!self.lexer.defined(&name)),
                    "sizeof" => 8,
                    _ => 0,
                }
            }
            "true" => 1,
            "fpc_fullversion" => 30200 + self.lexer.patch(),
            "fpc_version" => 3,
            "fpc_release" => 2,
            "fpc_patch" => self.lexer.patch(),
            "lcl_fullversion" => 4_080_000,
            "lcl_major" => 4,
            "lcl_minor" => 8,
            number => number.parse().unwrap_or(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> String {
        let mut find = |name: &str, _: &Path| {
            (name == "a.inc").then(|| (PathBuf::from("a.inc"), "dentro".to_owned()))
        };
        let source = read(Path::new("u.pas"), text, &["Meu".into()], false, &mut find);
        source.tokens.iter().map(|t| &*t.text).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn linux_is_not_windows() {
        let text = "{$ifdef windows}a{$else}b{$endif}{$ifdef unix}c{$endif}{$ifdef cpu64}d{$endif}{$ifdef win32}e{$endif}";
        let words = |defines: &[&str]| {
            let defines: Vec<String> = defines.iter().map(|d| (*d).to_owned()).collect();
            let source = read(Path::new("u.pas"), text, &defines, false, &mut |_, _| None);
            source.tokens.iter().map(|t| &*t.text).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(words(&[]), "a d");
        assert_eq!(words(&["linux"]), "b c d");
        assert_eq!(words(&["linux", "win32", "cpui386"]), "b c");
    }

    #[test]
    fn marks_what_is_left_out() {
        let left_out = |text: &str| {
            let mut find = |_: &str, _: &Path| None;
            let source = read(Path::new("u.pas"), text, &["MEU".into()], false, &mut find);
            let lines: Vec<&str> = text.split('\n').collect();
            let at = |p: Place| lines[..p.line].iter().map(|l| l.len() + 1).sum::<usize>() + p.byte;
            let parts = source.inactive.iter().map(|(from, to)| text[at(*from)..at(*to)].trim());
            parts.collect::<Vec<_>>().join("|")
        };
        assert_eq!(left_out("a {$IFDEF UNIX}\n b\n{$ELSE} c {$ENDIF} d"), "b");
        assert_eq!(left_out("{$ifdef meu} a {$else} b {$ifdef unix} c {$endif} d\n{$endif} e"), "b {$ifdef unix} c {$endif} d");
        assert_eq!(left_out("{$ifdef unix}\n a"), "a");
        assert_eq!(left_out("{$ifopt D+} a {$ifdef unix} b {$endif} {$else} c {$endif}"), "");
        assert_eq!(left_out("{$ifndef unix} a {$endif}"), "");
    }

    #[test]
    fn follows_directives() {
        assert_eq!(words("a {$ifdef UNIX} b {$else} c {$endif} d"), "a c d");
        assert_eq!(words("{$ifndef fpc}a{$ifdef fpc}b{$endif}{$else}c{$endif}"), "c");
        assert_eq!(words("{$if defined(windows) and not defined(wince)}a{$endif}"), "a");
        assert_eq!(words("{$define VER3_2_2}{$if FPC_FULLVERSION >= 30204}a{$else}b{$endif}"), "b");
        assert_eq!(words("{$define VER3_2_4}{$if FPC_FULLVERSION >= 30204}a{$else}b{$endif}"), "a");
        assert_eq!(words("{$if FPC_FULLVERSION >= 30300}a{$elseif defined(meu)}b{$else}c{$endif}"), "b");
        assert_eq!(words("{$define X}{$ifdef x}a{$endif}{$undef X}{$ifdef x}b{$endif}"), "a");
        assert_eq!(words("a {$I a.inc} {$I-} {$i 'falta.inc'} b"), "a dentro b");
    }

    #[test]
    fn splits_tokens() {
        assert_eq!(words("x:=1..2; // fim\n{ a { b } c } (* d *) 'e''f'#13 &type"), "x := 1 .. 2 ; 'e' 'f' #13 type");
        assert_eq!(words("{$mode delphi} { a { b } c"), "c");
        assert_eq!(words("'aberto\nação"), "'aberto ação");
        for broken in ["{", "(*", "'", "{$", "{$if (((", "&", "#", "$", "{$else}{$endif}"] {
            words(broken);
        }
    }

    #[test]
    fn keeps_places() {
        let mut find = |_: &str, _: &Path| None;
        let source = read(Path::new("u"), "{ é\n } a\n  b", &[], false, &mut find);
        let places: Vec<_> = source.tokens.iter().map(|t| (t.place.line, t.place.byte)).collect();
        assert_eq!(places, [(1, 3), (2, 2)]);
    }
}
