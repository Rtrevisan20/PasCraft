//! Model: onde cada bloco do código começa e termina, para as linhas do editor e para recolher
//! rotinas. Tolera código pela metade: um erro em uma rotina não estraga as outras.

use super::pascraft_text::Pos;

/// Do `begin` ao `end`, do `try` ao `end`, do `repeat` ao `until`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    pub from: Pos,
    pub to: Pos,
    /// Quantos blocos há em volta.
    pub level: usize,
}

/// Uma rotina ou uma classe: recolhida, só a primeira linha aparece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fold {
    pub from: usize,
    pub to: usize,
}

/// Um comando que sai de onde está: `break`, `continue`, `exit`, `raise` ou `abort`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jump {
    /// Logo depois do `;` dele.
    pub at: Pos,
    pub kind: JumpKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JumpKind {
    /// Segue mais abaixo: depois do laço, ou no fim da rotina.
    Down,
    /// Volta ao começo do laço.
    Back,
    /// Uma exceção, que sobe para quem chamou.
    Raise,
}

#[derive(Debug, Default)]
pub struct Blocks {
    pub blocks: Vec<Block>,
    pub jumps: Vec<Jump>,
    pub folds: Vec<Fold>,
    /// Os que ninguém fechou.
    open: Vec<Pos>,
}

#[derive(Clone, Copy)]
struct Word<'a> {
    at: Pos,
    text: &'a str,
}

impl Word<'_> {
    fn is(&self, list: &[&str]) -> bool {
        list.iter().any(|w| w.eq_ignore_ascii_case(self.text))
    }
}

/// Um comentário que continua na próxima linha.
#[derive(Clone, Copy, PartialEq)]
enum Inside {
    Code,
    Brace,
    Paren,
}

/// As palavras e os símbolos do código, um por um. É refeito a cada tecla no arquivo inteiro, e por
/// isso só separa: não diz o que cada um é, como as cores fazem.
#[derive(Clone)]
struct Words<'a> {
    lines: &'a [String],
    line: usize,
    at: usize,
    inside: Inside,
}

fn words(lines: &[String]) -> Words<'_> {
    Words { lines, line: 0, at: 0, inside: Inside::Code }
}

impl<'a> Iterator for Words<'a> {
    type Item = Word<'a>;

    fn next(&mut self) -> Option<Word<'a>> {
        let is_word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_' || *b >= 128;
        loop {
            let line = self.lines.get(self.line)?;
            let rest = &line.as_bytes()[self.at..];
            if self.inside != Inside::Code {
                let end: &[u8] = if self.inside == Inside::Brace { b"}" } else { b"*)" };
                match rest.windows(end.len()).position(|w| w == end) {
                    Some(found) => (self.at, self.inside) = (self.at + found + end.len(), Inside::Code),
                    None => (self.line, self.at) = (self.line + 1, 0),
                }
                continue;
            }
            let size = match rest {
                [] | [b'/', b'/', ..] => {
                    (self.line, self.at) = (self.line + 1, 0);
                    continue;
                }
                [b'{', ..] => {
                    (self.at, self.inside) = (self.at + 1, Inside::Brace);
                    continue;
                }
                [b'(', b'*', ..] => {
                    (self.at, self.inside) = (self.at + 2, Inside::Paren);
                    continue;
                }
                [b, ..] if b.is_ascii_whitespace() => {
                    self.at += 1;
                    continue;
                }
                [b'\'', text @ ..] => 1 + text.iter().position(|b| *b == b'\'').map_or(text.len(), |n| n + 1),
                // `&begin` é um nome
                [b'&', name @ ..] => 1 + name.iter().take_while(|b| is_word(b)).count(),
                [b, ..] if is_word(b) => rest.iter().take_while(|b| is_word(b)).count(),
                _ => 1,
            };
            let at = self.at;
            self.at += size;
            return Some(Word { at: Pos::new(self.line, at), text: &line[at..at + size] });
        }
    }
}

/// A palavra que começa ali é código, e não parte de um comentário ou de um texto.
pub fn is_code(lines: &[String], at: Pos) -> bool {
    words(lines).any(|w| w.at == at)
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

struct Open<'a> {
    at: Pos,
    word: &'a str,
    /// Uma classe ou um registro, que não ganha linha.
    is_type: bool,
    /// A linha do cabeçalho da rotina que este bloco é o corpo.
    routine: Option<usize>,
}

/// A palavra abre o corpo de uma classe, e não uma declaração como `class of` ou `class;`.
fn opens_type(before: Word, word: Word, mut after: Words) -> bool {
    if word.is(&["record"]) {
        return before.is(&["=", "packed", "bitpacked", "of", ":"]);
    }
    if !before.is(&["=", "packed"]) {
        return false;
    }
    if word.is(&["type"]) {
        return after.next().is_some_and(|w| w.is(&["helper"]));
    }
    if !word.is(&["class", "object", "interface", "dispinterface"]) {
        return false;
    }
    let mut next = after.next();
    if next.is_some_and(|w| w.text == "(") {
        next = after.find(|w| w.text == ")").and_then(|_| after.next());
    }
    next.is_some_and(|w| !w.is(&[";", "of"]))
}

/// Descarta quase tudo só pelas duas primeiras letras das palavras que abrem ou fecham algo.
fn may_matter(word: &str) -> bool {
    let [first, second, ..] = word.as_bytes() else { return false };
    matches!(
        &[first.to_ascii_lowercase(), second.to_ascii_lowercase()],
        b"ab" | b"as" | b"be" | b"br" | b"ca" | b"cl" | b"co" | b"de" | b"di" | b"en" | b"ex" | b"fo" | b"fu"
            | b"im" | b"in" | b"ob" | b"op" | b"pr" | b"ra" | b"re" | b"tr" | b"ty" | b"un"
    )
}

/// O comando que começa em `word`, se ela é um, e não um nome igual que a pessoa declarou.
fn jump(before: &str, word: Word, after: Words) -> Option<Jump> {
    let kind = match word.text.to_ascii_lowercase().as_str() {
        "break" | "exit" => JumpKind::Down,
        "continue" => JumpKind::Back,
        "raise" | "abort" => JumpKind::Raise,
        _ => return None,
    };
    let start = [";", ":", "begin", "then", "else", "do", "of", "try", "except", "finally", "repeat"];
    if !start.iter().any(|w| w.eq_ignore_ascii_case(before)) {
        return None;
    }
    let ends = |w: &Word| w.is(&["end", "else", "until", "except", "finally"]);
    let (mut last, mut depth) = (word, 0);
    // O limite é para um parêntese que ainda não foi fechado
    for (index, next) in after.take(300).enumerate() {
        if index == 0 && !word.is(&["raise"]) {
            let alone = next.text == ";" || ends(&next) || word.is(&["exit"]) && next.text == "(";
            if !alone {
                return None;
            }
        }
        match next.text {
            "(" | "[" => depth += 1,
            ")" | "]" => depth -= 1,
            ";" if depth == 0 => {
                last = next;
                break;
            }
            _ if depth == 0 && ends(&next) => break,
            _ => {}
        }
        last = next;
    }
    Some(Jump { at: Pos::new(last.at.line, last.at.byte + last.text.len()), kind })
}

impl Blocks {
    pub fn new(lines: &[String]) -> Self {
        let mut words = words(lines);
        let mut result = Self::default();
        let mut stack: Vec<Open> = Vec::new();
        // Cabeçalhos que ainda esperam o corpo: uma rotina dentro da outra
        let mut waiting: Vec<usize> = Vec::new();
        let mut in_code = !words.clone().next().is_some_and(|w| w.is(&["unit"]));
        let mut last_word = Word { at: Pos::default(), text: "" };
        while let Some(word) = words.next() {
            let previous = std::mem::replace(&mut last_word, word);
            if !may_matter(word.text) {
                continue;
            }
            let before = previous.text;
            let after = |n: usize| words.clone().nth(n - 1).map_or("", |w| w.text);
            let at = word.at;
            let is = |list: &[&str]| word.is(list);
            if before == "." || stack.last().is_some_and(|o| o.word == "asm") && !is(&["end"]) {
                continue;
            }
            if in_code {
                result.jumps.extend(jump(before, word, words.clone()));
            }
            if is(&["implementation"]) && before != "=" {
                in_code = true;
                waiting.clear();
            } else if is(&["procedure", "function", "constructor", "destructor", "operator"]) && in_code {
                // `TForm1.Click` nunca fica dentro de um bloco: o anterior é que não terminou
                if after(2) == "." && stack.iter().any(|o| !o.is_type) {
                    result.open.extend(stack.drain(..).map(|o| o.at));
                    waiting.clear();
                }
                let is_type = ["=", ":", "(", ","].contains(&before) || before.eq_ignore_ascii_case("to");
                if stack.is_empty() && !is_type {
                    let class = before.eq_ignore_ascii_case("class");
                    waiting.push(if class { previous.at.line } else { word.at.line });
                }
            } else if is(&["forward", "external"]) && before == ";" && stack.is_empty() {
                waiting.pop();
            } else if is(&["begin", "asm"]) {
                let routine = if stack.is_empty() { waiting.pop() } else { None };
                let word = if is(&["asm"]) { "asm" } else { "begin" };
                stack.push(Open { at, word, is_type: false, routine });
            } else if is(&["try", "repeat"]) || is(&["case"]) && !stack.last().is_none_or(|o| o.is_type) {
                let word = if is(&["repeat"]) { "repeat" } else { "try" };
                stack.push(Open { at, word, is_type: false, routine: None });
            } else if opens_type(previous, word, words.clone()) {
                stack.push(Open { at: word.at, word: "class", is_type: true, routine: None });
            } else if is(&["until"]) {
                if let Some(open) = stack.pop_if(|o| o.word == "repeat") {
                    result.close(open, word.at, &stack);
                }
            } else if is(&["end"]) {
                let last = after(1) == ".";
                if last {
                    // O fim do arquivo só fecha o bloco principal
                    let main = stack.first().is_some_and(|o| o.routine.is_none() && !o.is_type);
                    result.open.extend(stack.drain(usize::from(main)..).map(|o| o.at));
                }
                while let Some(open) = stack.pop_if(|o| o.word == "repeat") {
                    result.open.push(open.at);
                }
                if let Some(open) = stack.pop() {
                    result.close(open, word.at, &stack);
                }
                if last {
                    break;
                }
            }
        }
        result.open.extend(stack.into_iter().map(|o| o.at));
        result.folds.sort_by_key(|f| (f.from, std::cmp::Reverse(f.to)));
        result.folds.dedup_by_key(|f| f.from);
        result
    }

    fn close(&mut self, open: Open, to: Pos, around: &[Open]) {
        if !open.is_type {
            let level = around.iter().filter(|o| !o.is_type).count();
            self.blocks.push(Block { from: open.at, to, level });
        }
        let from = if open.is_type { Some(open.at.line) } else { open.routine };
        if let Some(from) = from.filter(|from| *from < to.line) {
            self.folds.push(Fold { from, to: to.line });
        }
    }

    pub fn fold_at(&self, line: usize) -> Option<&Fold> {
        self.folds.iter().find(|f| f.from == line)
    }

    /// A menor rotina que contém a linha.
    pub fn fold_around(&self, line: usize) -> Option<&Fold> {
        let inside = self.folds.iter().filter(|f| (f.from..=f.to).contains(&line));
        inside.min_by_key(|f| f.to - f.from)
    }

    /// O bloco que começa ali não tem o próprio fim: falta, ou é o de um bloco de fora.
    pub fn lacks_end(&self, at: Pos, lines: &[String]) -> bool {
        let of = |line: usize| indent(&lines[line]);
        self.open.contains(&at)
            || self.blocks.iter().any(|b| b.from == at && of(b.to.line) < of(at.line))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.split('\n').map(str::to_owned).collect()
    }

    const UNIT: &str = "unit U;\ninterface\ntype\n  TA = class(TB)\n    procedure X;\n  end;\n  TC = class;\n  \
        TD = class of TA;\n  TE = class(TA);\n  TF = procedure of object;\n  TR = record\n    case Integer of\n      \
        0: (A: Byte);\n  end;\nprocedure Fora;\nimplementation\nprocedure Depois; forward;\n\
        procedure TA.X;\n  function Dentro: Integer;\n  begin\n    Result := 1;\n  end;\nbegin\n  try\n    \
        case A of\n      1: B;\n    end;\n  finally\n    repeat\n      C;\n    until D;\n  end; // end\nend;\n\
        procedure Depois;\nbegin\n  P(procedure begin A; end);\nend;\nend.";

    #[test]
    fn finds_blocks_and_routines() {
        let blocks = Blocks::new(&lines(UNIT));
        let folds: Vec<_> = blocks.folds.iter().map(|f| (f.from, f.to)).collect();
        assert_eq!(folds, [(3, 5), (10, 13), (17, 32), (18, 21), (33, 36)]);
        let mut found: Vec<_> = blocks.blocks.iter().map(|b| (b.from.line, b.to.line, b.level)).collect();
        found.sort();
        assert_eq!(found, [(19, 21, 0), (22, 32, 0), (23, 31, 1), (24, 26, 2), (28, 30, 2), (34, 36, 0), (35, 35, 1)]);
        assert!(blocks.open.is_empty(), "{:?}", blocks.open);
        assert_eq!(blocks.fold_around(20).map(|f| f.from), Some(18));
        assert_eq!(blocks.fold_around(24).map(|f| f.from), Some(17));
        assert_eq!(blocks.fold_around(15), None);
    }

    #[test]
    fn finds_the_commands_that_leave() {
        use JumpKind::{Back, Down, Raise};
        let text = "unit U;\ninterface\nprocedure Abort;\nimplementation\nprocedure Abort;\nbegin\n  \
                    while A do\n    if B then Break else continue;\n  Exit(F(1; 2)); // fim\n  X.Break;\n  \
                    Break := 1;\n  raise E.Create('a;',\n    [B]);\n  try\n  except\n    raise\n  end;\n  \
                    // raise;\n  ABORT;\nend;\nend.";
        let found: Vec<_> = Blocks::new(&lines(text)).jumps.iter().map(|j| (j.at.line, j.at.byte, j.kind)).collect();
        assert_eq!(found, [
            (7, 19, Down), (7, 34, Back), (8, 16, Down), (12, 9, Raise), (15, 9, Raise), (18, 8, Raise),
        ]);
    }

    #[test]
    fn an_unfinished_block_stays_in_its_routine() {
        let text = "unit U;\nimplementation\nprocedure T.A;\nbegin\n  if X then\n  begin\nend;\n\
                    procedure T.B;\nbegin\nend;\nprocedure T.C;\nbegin\nend.";
        let lines = lines(text);
        let blocks = Blocks::new(&lines);
        assert_eq!(blocks.folds, [Fold { from: 7, to: 9 }]);
        // O de dentro ficou com o fim do de fora
        assert!(blocks.lacks_end(Pos::new(5, 2), &lines));
        assert!(blocks.lacks_end(Pos::new(3, 0), &lines));
        assert!(!blocks.lacks_end(Pos::new(8, 0), &lines));
        assert!(blocks.lacks_end(Pos::new(11, 0), &lines), "o end. é da unit");
        let program = ["program P;", "begin", "  A;", "end."].map(str::to_owned);
        assert!(!Blocks::new(&program).lacks_end(Pos::new(1, 0), &program));
    }

    #[test]
    fn skips_comments_and_texts() {
        let lines = lines("A{ begin\nbegin }B(* end\n*)C 'é end''s' &end D // end\n'aberto end\nE");
        let found: Vec<&str> = words(&lines).map(|w| w.text).collect();
        assert_eq!(found, ["A", "B", "C", "'é end'", "'s'", "&end", "D", "'aberto end", "E"]);
    }
}
