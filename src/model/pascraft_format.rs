//! Model: formata o código. Só muda espaços, quebras de linha e as maiúsculas das palavras
//! reservadas, e desiste do arquivo inteiro se não entender a estrutura dele.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::pascraft_highlight::{Kind, Language, State, tokens};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FormatOptions {
    /// Pergunta antes.
    pub ask: bool,
    pub lower_keywords: bool,
    /// Espaços em volta dos operadores e depois das vírgulas.
    pub spaces: bool,
    /// `begin` e `else` em uma linha só deles.
    pub begin_line: bool,
    /// No máximo uma linha vazia seguida.
    pub blank_lines: bool,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self { ask: true, lower_keywords: true, spaces: true, begin_line: true, blank_lines: true }
    }
}

/// Uma linha de antes e o que fica no lugar dela.
pub type Change = (usize, Vec<String>);

const RESERVED: &[&str] = &[
    "and", "array", "as", "asm", "begin", "case", "class", "const", "constructor", "destructor", "div",
    "do", "downto", "else", "end", "except", "exports", "file", "finalization", "finally", "for",
    "function", "goto", "if", "implementation", "in", "inherited", "initialization", "interface", "is",
    "label", "library", "mod", "nil", "not", "object", "of", "or", "packed", "procedure", "program",
    "property", "raise", "record", "repeat", "resourcestring", "set", "shl", "shr", "string", "then",
    "threadvar", "to", "try", "type", "unit", "until", "uses", "var", "while", "with", "xor",
];
/// Pedem um espaço antes de um parêntese.
const SPACED: &[&str] = &[
    "and", "as", "case", "div", "do", "downto", "else", "if", "in", "is", "mod", "not", "of", "or",
    "raise", "repeat", "shl", "shr", "then", "to", "until", "while", "with", "xor",
];
const PAIRS: &[&str] = &[":=", "<=", ">=", "<>", "..", "+=", "-=", "*=", "/=", "**"];
const SECTIONS: &[&str] =
    &["uses", "type", "const", "var", "threadvar", "resourcestring", "label", "exports"];
const ROUTINES: &[&str] = &["procedure", "function", "constructor", "destructor", "operator"];
const VISIBILITY: &[&str] = &["private", "protected", "public", "published", "strict", "automated"];
/// Continuam a declaração de uma rotina, mesmo depois do `;` dela.
const DIRECTIVES: &[&str] = &[
    "abstract", "assembler", "cdecl", "compilerproc", "deprecated", "dispid", "dynamic", "experimental",
    "export", "external", "final", "forward", "inline", "internproc", "interrupt", "message",
    "noreturn", "nostackframe", "overload", "override", "pascal", "platform", "register", "reintroduce",
    "safecall", "saveregisters", "static", "stdcall", "unimplemented", "varargs", "virtual",
];
/// O que vem antes delas ainda está dentro do bloco.
const CLOSERS: &[&str] = &["end", "until", "else", "finally", "except"];

struct Token {
    line: usize,
    from: usize,
    to: usize,
    kind: Kind,
    /// Em minúsculas.
    word: String,
    /// Dentro de um bloco de código, e não de uma declaração.
    in_block: bool,
    depth: usize,
    in_asm: bool,
}

impl Token {
    fn is_code(&self) -> bool {
        !matches!(self.kind, Kind::Comment | Kind::Directive)
    }

    fn is(&self, list: &[&str]) -> bool {
        list.contains(&self.word.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Block {
    Begin,
    Try,
    Repeat,
    /// Depois do `of`, cada instrução começa com um rótulo, até o `else`.
    Case { labels: bool },
    Asm,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Frame {
    /// `depth`: os parênteses abertos em volta, em uma rotina anônima.
    Block { block: Block, level: usize, depth: usize },
    /// A instrução de um `then`, `else`, `do` ou rótulo.
    Nest { level: usize, then: bool, label: bool, otherwise: bool },
    Type { level: usize, variant: bool },
    Section { level: usize },
    /// Uma rotina que ainda espera o corpo.
    Routine { level: usize },
}

impl Frame {
    /// O recuo do que fica dentro.
    fn inside(self) -> usize {
        match self {
            Self::Block { level, .. } | Self::Nest { level, .. } | Self::Section { level } => level + 1,
            Self::Type { level, variant } => level + 1 + usize::from(variant),
            Self::Routine { level } => level,
        }
    }
}

#[derive(Clone)]
struct Parser {
    frames: Vec<Frame>,
    depth: usize,
    /// O próximo começa uma instrução ou declaração.
    start: bool,
    /// O recuo da instrução atual.
    level: usize,
    /// O cabeçalho de uma classe vai até este, e um atributo até o `]`.
    header: Option<usize>,
    attribute: bool,
    in_code: bool,
    done: bool,
}

type Step = Result<Option<usize>, String>;

fn problem(token: &Token) -> String {
    format!("não entendi a estrutura na linha {}, em \"{}\"", token.line + 1, token.word)
}

impl Parser {
    fn top(&self) -> Option<Frame> {
        self.frames.last().copied()
    }

    fn inside(&self) -> usize {
        self.top().map_or(0, Frame::inside)
    }

    fn in_block(&self) -> bool {
        matches!(self.top(), Some(Frame::Block { .. } | Frame::Nest { .. }))
    }

    fn in_asm(&self) -> bool {
        matches!(self.top(), Some(Frame::Block { block: Block::Asm, .. }))
    }

    fn pop_nests(&mut self) {
        while self.frames.pop_if(|f| matches!(f, Frame::Nest { .. })).is_some() {}
    }

    fn pop_section(&mut self) {
        while self.frames.pop_if(|f| matches!(f, Frame::Section { .. })).is_some() {}
    }

    /// O recuo de uma instrução que começa aqui: no meio da linha, vale o da linha.
    fn begin_statement(&mut self, word: &str, first: bool) -> usize {
        self.level = match self.top() {
            Some(Frame::Nest { level, .. }) if !first => level,
            // `else` e, na linha de baixo, `if`: é a mesma corrente
            Some(Frame::Nest { level, otherwise: true, .. }) if word == "if" => level,
            _ => self.inside(),
        };
        self.level
    }

    /// Lê um. Devolve o recuo da linha se ela começa por ele. None: continua a linha de cima.
    fn read(&mut self, code: &[Token], at: usize, first: bool) -> Step {
        let token = &code[at];
        let word = token.word.as_str();
        let before = if at > 0 { code[at - 1].word.as_str() } else { "" };
        let next = code.get(at + 1).map_or("", |t| t.word.as_str());
        if let Some(until) = self.header {
            if at >= until {
                (self.header, self.start) = (None, true);
            }
            return Ok(None);
        }
        let is_word = matches!(token.kind, Kind::Keyword | Kind::Identifier) && before != ".";
        if self.in_asm() && !(is_word && word == "end" && before != "@") {
            return Ok(None);
        }
        let start = self.start;
        if is_word && let Some(step) = self.keyword(code, at, first, before, next)? {
            return Ok(Some(step));
        }
        if is_word && ["then", "do", "of"].contains(&word) && self.depth == 0 {
            return Ok(None);
        }
        match word {
            "(" | "[" => {
                self.attribute = word == "[" && start && !self.in_block();
                self.depth += 1;
            }
            ")" | "]" => {
                self.depth = self.depth.checked_sub(1).ok_or_else(|| problem(token))?;
                if self.depth == 0 && std::mem::take(&mut self.attribute) {
                    self.start = true;
                    return Ok(None);
                }
            }
            ";" if self.depth == 0 => {
                self.pop_nests();
                self.start = true;
                return Ok(None);
            }
            ":" if self.depth == 0 => {
                if let Some(Frame::Block { block: Block::Case { labels: true }, .. }) = self.top() {
                    self.frames.push(Frame::Nest { level: self.level, then: false, label: true, otherwise: false });
                    self.start = true;
                }
                return Ok(None);
            }
            _ => {}
        }
        if !start || self.depth > 0 && !["(", "["].contains(&word) {
            return Ok(None);
        }
        self.start = false;
        if !self.in_block() && DIRECTIVES.contains(&word) && ![":", ",", "="].contains(&next) {
            if let ("forward" | "external", Some(Frame::Routine { .. })) = (word, self.top()) {
                self.frames.pop();
            }
            return Ok(None);
        }
        Ok(Some(self.begin_statement(word, first)))
    }

    /// As palavras que mudam a estrutura. None: é uma palavra comum ali.
    fn keyword(&mut self, code: &[Token], at: usize, first: bool, before: &str, next: &str) -> Step {
        let token = &code[at];
        let word = token.word.as_str();
        let failed = || Err(problem(token));
        let (start, flat) = (self.start, self.depth == 0);
        let declares = start && flat && !self.in_block();
        match word {
            "interface" | "implementation" if flat && start && !self.in_block() => {
                self.pop_section();
                self.frames.retain(|f| !matches!(f, Frame::Routine { .. }));
                if !self.frames.is_empty() {
                    return failed();
                }
                self.in_code = word == "implementation";
                Ok(Some(0))
            }
            "initialization" | "finalization" if flat && start => {
                self.pop_section();
                self.frames.retain(|f| !matches!(f, Frame::Routine { .. }));
                let alone = match self.frames[..] {
                    [] => true,
                    [Frame::Block { block: Block::Begin, level: 0, .. }] => word == "finalization",
                    _ => false,
                };
                if !alone {
                    return failed();
                }
                self.frames.clear();
                self.frames.push(Frame::Block { block: Block::Begin, level: 0, depth: 0 });
                Ok(Some(0))
            }
            _ if SECTIONS.contains(&word)
                && (declares || flat && before == "class" && !self.in_block() && ["var", "threadvar", "const"].contains(&word)) =>
            {
                self.pop_section();
                let level = if start { self.inside() } else { self.level };
                self.frames.push(Frame::Section { level });
                self.start = true;
                Ok(Some(level))
            }
            _ if VISIBILITY.contains(&word) && declares && ![":", ",", "="].contains(&next) => {
                let depth = self.frames.iter().rposition(|f| !matches!(f, Frame::Section { .. }));
                let Some(Frame::Type { level, .. }) = depth.map(|at| self.frames[at]) else { return Ok(None) };
                self.pop_section();
                Ok(Some(level))
            }
            "property" if declares => {
                self.pop_section();
                self.start = false;
                Ok(Some(self.begin_statement(word, first)))
            }
            "class" | "generic" if declares => {
                if !ROUTINES.contains(&next) && !["property", "var", "threadvar", "const"].contains(&next) {
                    return Ok(None);
                }
                self.pop_section();
                self.start = false;
                self.level = self.inside() + usize::from(matches!(self.top(), Some(Frame::Routine { .. })));
                Ok(Some(self.level))
            }
            _ if ROUTINES.contains(&word) && flat && !self.in_block() => {
                let after = !start && ["class", "generic"].contains(&before);
                if !start && !after || [":", ",", "="].contains(&next) {
                    return Ok(None);
                }
                if start {
                    self.pop_section();
                    self.level =
                        self.inside() + usize::from(matches!(self.top(), Some(Frame::Routine { .. })));
                }
                self.start = false;
                if self.in_code && !matches!(self.top(), Some(Frame::Type { .. })) {
                    self.frames.push(Frame::Routine { level: self.level });
                }
                Ok(Some(self.level))
            }
            // O bloco de cima não terminou
            "procedure" | "function" | "constructor" | "destructor" if start && flat => failed(),
            "begin" | "asm" => {
                let block = if word == "asm" { Block::Asm } else { Block::Begin };
                if flat && start {
                    self.pop_section();
                }
                let level = match self.top() {
                    // Uma rotina anônima
                    _ if !flat || !start => self.level,
                    Some(Frame::Nest { level, label, .. }) => level + usize::from(label && first),
                    Some(Frame::Type { .. }) => return failed(),
                    _ => self.inside(),
                };
                self.frames.push(Frame::Block { block, level, depth: self.depth });
                (self.depth, self.start) = (0, true);
                Ok(Some(level))
            }
            "try" | "repeat" if start && flat && self.in_block() => {
                let level = self.begin_statement(word, first);
                let block = if word == "try" { Block::Try } else { Block::Repeat };
                self.frames.push(Frame::Block { block, level, depth: 0 });
                Ok(Some(level))
            }
            "case" if start && flat => {
                let level = self.begin_statement(word, first);
                self.start = false;
                let in_block = self.in_block();
                match self.frames.last_mut() {
                    Some(Frame::Type { variant, .. }) => *variant = true,
                    _ if in_block => {
                        let block = Block::Case { labels: false };
                        self.frames.push(Frame::Block { block, level, depth: 0 });
                    }
                    _ => return failed(),
                }
                Ok(Some(level))
            }
            "of" if flat => {
                match self.frames.last_mut() {
                    Some(Frame::Block { block: Block::Case { labels }, .. }) if !*labels => {
                        (*labels, self.start) = (true, true);
                    }
                    // `case X: Integer of`, e não `array of` em um campo
                    Some(Frame::Type { variant: true, .. })
                        if code[..at].iter().rev().take_while(|t| t.word != ";").any(|t| t.word == "case") =>
                    {
                        self.start = true;
                    }
                    _ => {}
                }
                Ok(None)
            }
            "then" | "do" if flat && self.in_block() => {
                self.frames.push(Frame::Nest { level: self.level, then: word == "then", label: false, otherwise: false });
                self.start = true;
                Ok(None)
            }
            "else" if flat => {
                while let Some(Frame::Nest { level, then, .. }) = self.top() {
                    self.frames.pop();
                    if then {
                        self.frames.push(Frame::Nest { level, then: false, label: false, otherwise: true });
                        self.start = true;
                        return Ok(Some(level));
                    }
                }
                self.start = true;
                match self.frames.last_mut() {
                    Some(Frame::Block { block: Block::Case { labels }, level, .. }) if *labels => {
                        // Sem rótulos daqui em diante
                        let level = *level;
                        self.frames.pop();
                        self.frames.push(Frame::Block { block: Block::Try, level, depth: 0 });
                        Ok(Some(level))
                    }
                    Some(Frame::Block { block: Block::Try, level, .. }) => Ok(Some(*level)),
                    _ => failed(),
                }
            }
            "finally" | "except" if flat => {
                self.pop_nests();
                self.start = true;
                match self.top() {
                    Some(Frame::Block { block: Block::Try, level, .. }) => Ok(Some(level)),
                    _ => failed(),
                }
            }
            "until" if flat => {
                self.pop_nests();
                self.start = false;
                match self.frames.pop() {
                    Some(Frame::Block { block: Block::Repeat, level, .. }) => {
                        self.level = level;
                        Ok(Some(level))
                    }
                    _ => failed(),
                }
            }
            "end" => {
                if !flat {
                    return failed();
                }
                self.pop_nests();
                self.pop_section();
                self.start = false;
                match self.top() {
                    Some(Frame::Block { block: Block::Repeat, .. }) => failed(),
                    Some(Frame::Block { level, depth, .. }) => {
                        self.frames.pop();
                        self.depth = depth;
                        self.level = level;
                        self.frames.pop_if(|f| matches!(f, Frame::Routine { .. }));
                        self.done = next == "." && self.frames.is_empty();
                        Ok(Some(level))
                    }
                    Some(Frame::Type { level, .. }) => {
                        self.frames.pop();
                        self.level = level;
                        Ok(Some(level))
                    }
                    _ if next == "." => {
                        self.done = true;
                        Ok(Some(0))
                    }
                    _ => failed(),
                }
            }
            _ => {
                if let Some(until) = type_header(code, at, before) {
                    self.frames.push(Frame::Type { level: self.level, variant: false });
                    self.start = until == at;
                    self.header = (until > at).then_some(until);
                }
                Ok(None)
            }
        }
    }
}

/// O fim do cabeçalho, se a palavra abre o corpo de uma classe ou de um registro.
fn type_header(code: &[Token], at: usize, before: &str) -> Option<usize> {
    let word = |at: usize| code.get(at).map_or("", |t: &Token| t.word.as_str());
    let close = |open: usize| {
        let mut depth = 0;
        (open..code.len()).find(|at| {
            depth += i32::from(word(*at) == "(") - i32::from(word(*at) == ")");
            depth == 0
        })
    };
    let mut end = at;
    match word(at) {
        "record" if ["=", "packed", "bitpacked", "of", ":"].contains(&before) => {}
        "class" | "object" | "interface" | "dispinterface" if ["=", "packed"].contains(&before) => {}
        "type" if before == "=" && word(at + 1) == "helper" => {}
        _ => return None,
    }
    while ["sealed", "abstract", "helper"].contains(&word(end + 1)) {
        end += 1;
    }
    if word(at) != "record" && word(end + 1) == "(" {
        end = close(end + 1)?;
    }
    if word(end + 1) == "for" {
        end += 2;
        while word(end + 1) == "." {
            end += 2;
        }
    }
    // Só o nome, sem corpo
    (!["of", ";"].contains(&word(end + 1))).then_some(end)
}

/// A coluna do primeiro caractere, com cada tab valendo um recuo.
fn column(line: &str, size: usize) -> usize {
    let blank = line.chars().take_while(|c| c.is_whitespace());
    blank.map(|c| if c == '\t' { size } else { 1 }).sum()
}

fn read_tokens(lines: &[String]) -> (Vec<Vec<Token>>, Vec<bool>) {
    let mut state = State::Code;
    let (mut result, mut continued) = (Vec::new(), Vec::new());
    for (number, line) in lines.iter().enumerate() {
        continued.push(state != State::Code);
        let (found, next) = tokens(line, state, Language::Pascal);
        state = next;
        let mut list: Vec<Token> = Vec::new();
        for (range, kind) in found {
            if let Some(last) = list.last_mut()
                && (kind, last.kind) == (Kind::Symbol, Kind::Symbol)
                && last.to == range.start
                && last.to - last.from == 1
                && PAIRS.contains(&&line[last.from..range.end])
            {
                last.to = range.end;
                last.word = line[last.from..last.to].to_owned();
                continue;
            }
            let word = line[range.clone()].to_lowercase();
            let (from, to) = (range.start, range.end);
            list.push(Token { line: number, from, to, kind, word, in_block: false, depth: 0, in_asm: false });
        }
        result.push(list);
    }
    (result, continued)
}

/// Os espaços entre dois da mesma linha. `gap`: os que havia.
fn space(before: Option<&Token>, a: &Token, b: &Token, gap: usize) -> usize {
    if !a.is_code() || !b.is_code() || a.in_asm || b.in_asm {
        return gap;
    }
    let one = gap.min(1);
    // Colunas alinhadas de propósito
    let aligned = if gap > 1 { gap } else { 1 };
    let value = |t: &Token| {
        matches!(t.kind, Kind::Identifier | Kind::Number | Kind::String)
            || t.is(&[")", "]", "^", "nil", "string", "end", "inherited"])
    };
    let sign = |t: &Token| t.is(&["+", "-"]);
    match (a.word.as_str(), b.word.as_str()) {
        (_, "," | ";") => 0,
        ("," | ";", _) => aligned,
        (_, ")" | "]") | ("(" | "[", _) => 0,
        (_, ":=" | "=") => aligned,
        (_, "+=" | "-=" | "*=" | "/=" | "<=" | ">=" | "<>" | "/" | "*" | "**") => 1,
        (":=" | "=", _) => aligned,
        ("+=" | "-=" | "*=" | "/=" | "<=" | ">=" | "<>" | "/" | "*" | "**", _) => 1,
        // Em Writeln(X:5:2) o número é o tamanho
        (_, ":") | (":", _) if a.in_block && a.depth.max(b.depth) > 0 => one,
        (_, ":") => if gap > 1 { gap } else { 0 },
        (":", _) => aligned,
        (_, "+" | "-") if value(a) => 1,
        ("+" | "-", _) if before.is_some_and(value) => 1,
        (_, _) if sign(a) => 0,
        (_, "(" | "[") if SPACED.contains(&a.word.as_str()) => 1,
        _ => one,
    }
}

/// Um pedaço de uma linha que vai para uma linha só dele.
struct Piece {
    from: usize,
    to: usize,
}

fn pieces(list: &[Token], options: &FormatOptions) -> Vec<Piece> {
    let code: Vec<usize> = (0..list.len()).filter(|at| list[*at].is_code()).collect();
    let mut result = vec![Piece { from: 0, to: list.len() }];
    if !options.begin_line {
        return result;
    }
    for (order, at) in code.iter().enumerate().skip(1) {
        let before = &list[code[order - 1]];
        let cut = match list[*at].word.as_str() {
            "begin" => order + 1 == code.len() && before.is(&["then", "else", "do", ":"]),
            "else" => order == 1 && before.word == "end",
            _ => false,
        };
        if cut && let Some(last) = result.last_mut() {
            last.to = *at;
            result.push(Piece { from: *at, to: list.len() });
        }
    }
    result
}

/// O que não pode mudar: tudo, menos os espaços e as maiúsculas fora dos textos.
fn essence(lines: &[String]) -> String {
    let mut result = String::new();
    let mut state = State::Code;
    for line in lines {
        let (found, next) = tokens(line, state, Language::Pascal);
        state = next;
        for (range, kind) in found {
            let text = &line[range];
            match kind {
                Kind::String => result.push_str(text),
                Kind::Keyword => result.push_str(&text.to_lowercase()),
                _ => result.extend(text.chars().filter(|c| !c.is_whitespace())),
            }
        }
    }
    result
}

/// Formata o arquivo e devolve o que muda nas linhas de `only`, ou em todas.
pub fn format(
    lines: &[String],
    size: usize,
    options: &FormatOptions,
    only: Option<RangeInclusive<usize>>,
) -> Result<Vec<Change>, String> {
    let (mut list, continued) = read_tokens(lines);
    let result = lay_out(lines, &mut list, &continued, size, options)?;
    let chosen = |line: usize| only.as_ref().is_none_or(|only| only.contains(&line));
    let mut after = Vec::new();
    let mut changes = Vec::new();
    for (line, new) in result.into_iter().enumerate() {
        if chosen(line) && new.as_slice() != std::slice::from_ref(&lines[line]) {
            after.extend_from_slice(&new);
            changes.push((line, new));
        } else {
            after.push(lines[line].clone());
        }
    }
    if essence(lines) != essence(&after) {
        return Err("o código mudaria de sentido".into());
    }
    Ok(changes)
}

fn lay_out(
    lines: &[String],
    list: &mut [Vec<Token>],
    continued: &[bool],
    size: usize,
    options: &FormatOptions,
) -> Result<Vec<Vec<String>>, String> {
    // Todo o código em uma fila só, para olhar à frente. `places`: onde cada linha começa nela
    let mut code: Vec<Token> = Vec::new();
    let mut places = Vec::new();
    for line in list.iter() {
        places.push(code.len());
        code.extend(line.iter().filter(|t| t.is_code()).map(|t| Token { word: t.word.clone(), ..*t }));
    }
    let is_unit = code.first().is_some_and(|t| t.word == "unit");
    let mut parser = Parser {
        frames: Vec::new(),
        depth: 0,
        start: true,
        level: 0,
        header: None,
        attribute: false,
        in_code: !is_unit,
        done: false,
    };
    let mut branches: Vec<Parser> = Vec::new();
    let mut result: Vec<Vec<String>> = Vec::with_capacity(lines.len());
    // A linha em que a instrução começou: o recuo de antes e o de agora
    let mut base = (0, 0);
    // Comentários em linhas só deles, que esperam o recuo do código de baixo
    let mut waiting: Vec<(usize, usize, usize)> = Vec::new();
    // A coluna do comentário no fim da última linha de código
    let mut beside = None;
    let mut shift: isize = 0;
    let mut blank = false;
    for (number, line) in lines.iter().enumerate() {
        let old = column(line, size);
        let trimmed = line.trim();
        if parser.done {
            result.push(vec![line.clone()]);
            continue;
        }
        if trimmed.is_empty() && !continued[number] {
            let repeated = options.blank_lines && blank;
            result.push(if repeated { Vec::new() } else { vec![String::new()] });
            blank = true;
            continue;
        }
        blank = false;
        let mut at = places[number];
        let tokens = &mut list[number];
        let first_code = tokens.iter().position(Token::is_code);
        let directive = tokens.first().is_some_and(|t| t.kind == Kind::Directive);
        // Um comentário longo anda junto com a primeira linha dele
        if continued[number] || directive || first_code.is_none() {
            let mut keep = true;
            if !continued[number] {
                shift = 0;
                // Na primeira coluna, `//    codigo;` e um bloco longo costumam ser código que alguém
                // comentou. E o que está embaixo do comentário de uma linha faz parte dele
                let long = continued.get(number + 1) == Some(&true);
                let apart = line.starts_with("//  ") || long && old == 0;
                if let Some((_, new)) = beside.filter(|(before, _)| *before == old && old > 0) {
                    (shift, keep) = (new as isize - old as isize, false);
                } else if !directive && !apart {
                    let level = if parser.start { Some(parser.inside() * size) } else { None };
                    let new = level.unwrap_or_else(|| follow(old, base, &parser, "", size));
                    if !parser.in_asm() {
                        shift = new as isize - old as isize;
                        if level.is_some() {
                            waiting.push((number, old, new));
                        }
                    }
                    keep = false;
                }
            }
            for token in tokens.iter() {
                if token.is_code() {
                    parser.read(&code, at, false)?;
                    at += 1;
                } else {
                    branch(&mut parser, &mut branches, token);
                }
            }
            let new = (old as isize + shift).max(0) as usize;
            let text = if keep && shift == 0 { line.trim_end().to_owned() } else { indented(new, trimmed) };
            result.push(vec![text]);
            continue;
        }

        let last = tokens.last().filter(|t| t.kind == Kind::Comment);
        let last = last.map(|t| (old + line[..t.from].trim_start().chars().count(), t.to - t.from));
        let mut new_lines = Vec::new();
        for (order, piece) in pieces(tokens, options).into_iter().enumerate() {
            let mut column = None;
            let mut first = true;
            let verbatim = parser.in_asm();
            let word = tokens[piece.from..piece.to].iter().find(|t| t.is_code());
            let word = word.map_or(String::new(), |t| t.word.clone());
            for token in &mut tokens[piece.from..piece.to] {
                if !token.is_code() {
                    branch(&mut parser, &mut branches, token);
                    continue;
                }
                token.in_asm = parser.in_asm();
                let depth = parser.depth;
                let level = parser.read(&code, at, first)?;
                (token.in_block, token.depth) = (parser.in_block(), depth.max(parser.depth));
                if first {
                    column = level.map(|level| level * size);
                }
                first = false;
                at += 1;
            }
            let closes = CLOSERS.contains(&word.as_str());
            let new = match column {
                Some(new) => {
                    // Antes de um `end`, o comentário ainda é do bloco
                    for (line, old, own) in waiting.drain(..) {
                        // O comentário pode ser do que já passou: fica no recuo mais perto do que tinha
                        let own_side = closes || old.abs_diff(own) < old.abs_diff(new);
                        let new = if own_side { own } else { new };
                        realign(&mut result, line, new, lines, continued, size);
                    }
                    if order == 0 {
                        base = (old, new);
                    } else {
                        base.1 = new;
                    }
                    new
                }
                None if verbatim => old,
                None => follow(old, base, &parser, &word, size),
            };
            if column.is_none() {
                waiting.clear();
            }
            new_lines.push(match verbatim && column.is_none() {
                true => line.trim_end().to_owned(),
                false => indented(new, &join(line, &tokens[piece.from..piece.to], options)),
            });
            shift = new as isize - old as isize;
        }
        beside = last.zip(new_lines.last()).map(|((old, size), new)| {
            let start = new.len().saturating_sub(size);
            (old, new.get(..start).map_or(old, |text| text.chars().count()))
        });
        result.push(new_lines);
    }
    let open = parser.frames.iter().any(|f| matches!(f, Frame::Block { .. } | Frame::Type { .. }));
    if open || parser.depth > 0 {
        return Err("falta fechar um bloco ou um parêntese".into());
    }
    Ok(result)
}

fn indented(size: usize, text: &str) -> String {
    if text.is_empty() { String::new() } else { format!("{}{text}", " ".repeat(size)) }
}

/// Uma linha que continua a de cima mantém a distância que tinha dela.
fn follow(old: usize, base: (usize, usize), parser: &Parser, word: &str, size: usize) -> usize {
    if old > base.0 {
        base.1 + old - base.0
    } else if parser.in_block() && ![")", "]", "then", "do", "of"].contains(&word) {
        base.1 + size
    } else {
        base.1
    }
}

/// Muda o recuo de um comentário que já saiu, com as linhas que ele tem.
fn realign(
    result: &mut [Vec<String>],
    line: usize,
    new: usize,
    lines: &[String],
    continued: &[bool],
    size: usize,
) {
    let shift = new as isize - column(&lines[line], size) as isize;
    let rest = (line + 1..result.len()).take_while(|at| continued[*at]);
    for at in std::iter::once(line).chain(rest) {
        let new = (column(&lines[at], size) as isize + shift).max(0) as usize;
        if result[at].len() == 1 {
            result[at][0] = indented(new, lines[at].trim());
        }
    }
}

/// Cada lado de um `{$IFDEF}` começa do mesmo lugar.
fn branch(parser: &mut Parser, branches: &mut Vec<Parser>, token: &Token) {
    let Some(name) = token.word.strip_prefix("{$").or_else(|| token.word.strip_prefix("(*$")) else { return };
    if name.starts_with("else") {
        if let Some(saved) = branches.last() {
            *parser = saved.clone();
        }
    } else if name.starts_with("endif") || name.starts_with("ifend") {
        branches.pop();
    } else if ["ifdef", "ifndef", "if ", "ifopt"].iter().any(|w| name.starts_with(w)) {
        branches.push(parser.clone());
    }
}

/// Os pedaços de uma linha com os espaços certos entre eles.
fn join(line: &str, tokens: &[Token], options: &FormatOptions) -> String {
    let mut result = String::new();
    let mut before: Option<&Token> = None;
    for (at, token) in tokens.iter().enumerate() {
        if let Some(last) = at.checked_sub(1).map(|at| &tokens[at]) {
            let blank = &line[last.to..token.from];
            let gap = blank.chars().count();
            let size = if options.spaces { space(before, last, token, gap) } else { gap };
            if size == gap { result.push_str(blank) } else { result.push_str(&" ".repeat(size)) }
            before = Some(last);
        }
        let text = &line[token.from..token.to];
        let after_dot = at.checked_sub(1).is_some_and(|at| tokens[at].word == ".");
        let lower = options.lower_keywords && !token.in_asm && !after_dot && token.kind == Kind::Keyword;
        match lower && RESERVED.contains(&token.word.as_str()) {
            true => result.push_str(&token.word),
            false => result.push_str(text),
        }
    }
    result.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.split('\n').map(str::to_owned).collect()
    }

    fn formatted(text: &str) -> Result<String, String> {
        let mut lines = lines(text);
        for (line, new) in format(&lines, 2, &FormatOptions::default(), None)?.into_iter().rev() {
            lines.splice(line..=line, new);
        }
        Ok(lines.join("\n"))
    }

    /// Formata `code`, e formatar de novo não muda mais nada.
    fn check(code: &str, wanted: &str) {
        let found = formatted(code).unwrap();
        assert_eq!(found, wanted);
        assert_eq!(formatted(&found).unwrap(), wanted, "de novo");
    }

    #[test]
    fn indents_a_unit() {
        check(
            "unit U;\ninterface\nuses\nClasses, SysUtils,\nForms;\ntype\nTA=class(TForm)\nB:TButton;\n\
             private\nFX:Integer;\nconst\nZ=1;\npublic\nprocedure P;virtual;\nproperty X:Integer read FX;\n\
             end;\nTR=record\nA:Byte;\ncase Integer of\n0:(B:Byte);\nend;\nvar\nA:TA;\nimplementation\n\
             {$R *.lfm}\n// Sobre P\nprocedure TA.P;\nvar\nI:Integer;\nfunction Q:Integer;\nbegin\n\
             Result:=-1;\nend;\nbegin\nEnd;\nend.\n",
            "unit U;\ninterface\nuses\n  Classes, SysUtils,\n  Forms;\ntype\n  TA = class(TForm)\n    \
             B: TButton;\n  private\n    FX: Integer;\n    const\n      Z = 1;\n  public\n    \
             procedure P; virtual;\n    property X: Integer read FX;\n  end;\n  TR = record\n    A: Byte;\n    \
             case Integer of\n      0: (B: Byte);\n  end;\nvar\n  A: TA;\nimplementation\n{$R *.lfm}\n\
             // Sobre P\nprocedure TA.P;\nvar\n  I: Integer;\n  function Q: Integer;\n  begin\n    \
             Result := -1;\n  end;\nbegin\nend;\nend.\n",
        );
    }

    #[test]
    fn indents_statements() {
        check(
            "begin\nif A=1 then begin\nB;\nend else if C then\nD\nelse begin\nE(1,2);\n// fim\nend;\n\
             for I:=0 to N-1 do\nif X then\nY;\ncase K of\n1:Z;\n2,3:begin\nW;\nend;\nelse\nV;\nend;\ntry\nT;\n\
             except\non E:Exception do\nR;\nend;\nrepeat\nU;\nuntil not(A);\nend.",
            "begin\n  if A = 1 then\n  begin\n    B;\n  end\n  else if C then\n    D\n  else\n  begin\n    \
             E(1, 2);\n    // fim\n  end;\n  for I := 0 to N - 1 do\n    if X then\n      Y;\n  case K of\n    \
             1: Z;\n    2, 3:\n      begin\n        W;\n      end;\n  else\n    V;\n  end;\n  try\n    T;\n  \
             except\n    on E: Exception do\n      R;\n  end;\n  repeat\n    U;\n  until not (A);\nend.",
        );
    }

    #[test]
    fn keeps_what_was_aligned_or_is_not_code() {
        check(
            "begin\nX  := 1;\nLong := A+\n     B;\nP(A,\n  -1, X:5:2, P^+1);\n{ um\n  dois }\n\
             S:='A  :=B'+#13;\nL:=TList<Integer>.Create;\n{$IFDEF X}\nif A then begin\n{$ELSE}\n\
             if B then begin\n{$ENDIF}\nC;\nend;\nasm\n   MOV  eax,1\nend;\nend.",
            "begin\n  X  := 1;\n  Long := A +\n       B;\n  P(A,\n    -1, X:5:2, P^ + 1);\n{ um\n  dois }\n  \
             S := 'A  :=B' + #13;\n  L := TList<Integer>.Create;\n{$IFDEF X}\n  if A then\n  begin\n{$ELSE}\n  \
             if B then\n  begin\n{$ENDIF}\n    C;\n  end;\n  asm\n   MOV  eax,1\n  end;\nend.",
        );
    }

    #[test]
    fn refuses_what_it_does_not_understand() {
        for code in ["begin\nif A then begin\nB;\nend.", "begin\nend;\nend;\nend.", "begin\nA(;\nend.", "begin\nuntil A;\nend."] {
            assert!(formatted(code).is_err(), "{code}");
        }
    }

    #[test]
    fn formats_only_some_lines() {
        let lines = lines("begin\nA:=1;\nB:=2;\n\n\nC;\nend.");
        let changes = format(&lines, 4, &FormatOptions::default(), Some(2..=4)).unwrap();
        assert_eq!(changes, [(2, vec!["    B := 2;".to_owned()]), (4, vec![])]);
    }

    /// Com a pasta do Lazarus em PASCRAFT_FORMAT, passa pelo código dele.
    #[test]
    fn formats_real_code() {
        let Some(folder) = std::env::var_os("PASCRAFT_FORMAT") else { return };
        let (mut total, mut failed, mut changed, mut all) = (0, Vec::new(), 0, 0);
        let options = FormatOptions { spaces: false, begin_line: false, blank_lines: false, ..Default::default() };
        let mut samples = Vec::new();
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if !path.extension().is_some_and(|e| e == "pas" || e == "pp") {
                continue;
            }
            let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).replace("\r\n", "\n");
            total += 1;
            let old = lines(&text);
            all += old.len();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            match format(&old, 2, &options, None) {
                Err(error) => failed.push(format!("{name}: {error}")),
                Ok(changes) => {
                    let indent = changes.iter().filter(|(l, new)| new.first().is_some_and(|n| column(n, 2) != column(&old[*l], 2)));
                    let indent: Vec<_> = indent.collect();
                    changed += indent.len();
                    for (line, new) in indent.iter().filter(|(l, _)| !old[*l].trim().is_empty()).take(6) {
                        samples.push(format!("{name}:{}\n  -{}\n  +{}", line + 1, old[*line], new[0]));
                    }
                }
            }
            let full = |text: &str| formatted(text);
            if let Ok(once) = full(&text)
                && let Ok(twice) = full(&once)
                && let Some((a, b)) = once.lines().zip(twice.lines()).find(|(a, b)| a != b)
            {
                failed.push(format!("{name}: de novo mudou\n  {a}\n  {b}"));
            }
        }
        println!("{total} arquivos, {all} linhas, {changed} recuos mudados\n{}\n{}", failed.join("\n"), samples.join("\n"));
    }
}
