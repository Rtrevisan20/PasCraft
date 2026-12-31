//! Model: o texto de um arquivo aberto, com cursor, seleção e desfazer.

use std::ops::Range;

use super::pascraft_search::Query;

/// Posição no texto. `byte` sempre cai no começo de um caractere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos {
    pub line: usize,
    pub byte: usize,
}

impl Pos {
    pub fn new(line: usize, byte: usize) -> Self {
        Self { line, byte }
    }
}

#[derive(Debug, Clone)]
struct Edit {
    start: Pos,
    removed: String,
    inserted: String,
    cursor_before: Pos,
    anchor_before: Pos,
}

/// Uma mudança que criou ou tirou linhas: as de `from` a `to` viraram as de `from` a `after`.
#[derive(Debug, Clone)]
struct Move {
    from: usize,
    to: usize,
    after: usize,
    /// Sobrou código da primeira linha, antes do trecho, e da última, depois dele.
    keeps_first: bool,
    keeps_last: bool,
}

impl Move {
    /// Onde a linha está agora. None: ela foi apagada.
    fn apply(&self, line: usize) -> Option<usize> {
        let Self { from, to, after, keeps_first, keeps_last } = *self;
        if line < from {
            Some(line)
        } else if line > to {
            Some(line - to + after)
        } else if to - from == after - from {
            Some(line)
        } else if line == to && keeps_last && !(from == to && keeps_first) {
            Some(after)
        } else if line == from && (keeps_first || from == to) {
            Some(from)
        } else {
            // Trocada por outro texto, ou só apagada
            (after > from && line <= after).then_some(line)
        }
    }
}

#[derive(Debug, Clone)]
pub struct TextBuffer {
    lines: Vec<String>,
    cursor: Pos,
    anchor: Pos,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    /// Quantos passos de desfazer havia ao salvar. None: esse ponto não existe mais.
    saved: Option<usize>,
    /// A próxima tecla continua o mesmo passo de desfazer.
    typing: bool,
    /// Muda a cada alteração.
    pub revision: u64,
    /// Primeira linha alterada desde a última consulta das cores.
    pub dirty_from: usize,
    /// O que mudou as linhas de lugar desde a última consulta.
    moves: Vec<Move>,
    /// As linhas em que uma rotina recolhida começa.
    pub folded: Vec<usize>,
    /// O número de cada bookmark, de 0 a 9, e a linha dele.
    pub bookmarks: Vec<(u8, usize)>,
    crlf: bool,
    bom: bool,
    /// O código do FPC e do Lazarus abre só para leitura.
    pub read_only: bool,
}

/// Onde termina um texto inserido em `start`.
fn end_of(start: Pos, text: &str) -> Pos {
    match text.rfind('\n') {
        Some(last) => Pos::new(start.line + text.matches('\n').count(), text.len() - last - 1),
        None => Pos::new(start.line, start.byte + text.len()),
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl TextBuffer {
    pub fn new(text: &str) -> Self {
        let bom = text.starts_with('\u{feff}');
        let text = text.trim_start_matches('\u{feff}');
        let crlf = text.contains("\r\n") || !text.contains('\n');
        let lines = text.replace("\r\n", "\n").split('\n').map(str::to_owned).collect();
        Self {
            lines,
            cursor: Pos::default(),
            anchor: Pos::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            saved: Some(0),
            typing: false,
            revision: 0,
            dirty_from: 0,
            moves: Vec::new(),
            folded: Vec::new(),
            bookmarks: Vec::new(),
            crlf,
            bom,
            read_only: false,
        }
    }

    /// O texto com \n, para analisar.
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// O texto como vai para o disco.
    pub fn file_text(&self) -> String {
        let body = self.lines.join(if self.crlf { "\r\n" } else { "\n" });
        if self.bom { format!("\u{feff}{body}") } else { body }
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn cursor(&self) -> Pos {
        self.cursor
    }

    pub fn modified(&self) -> bool {
        self.saved != Some(self.undo.len())
    }

    pub fn mark_saved(&mut self) {
        self.saved = Some(self.undo.len());
        self.typing = false;
    }

    pub fn clamp(&self, pos: Pos) -> Pos {
        let line = pos.line.min(self.lines.len() - 1);
        let text = &self.lines[line];
        let mut byte = pos.byte.min(text.len());
        while !text.is_char_boundary(byte) {
            byte -= 1;
        }
        Pos::new(line, byte)
    }

    pub fn end(&self) -> Pos {
        let line = self.lines.len() - 1;
        Pos::new(line, self.lines[line].len())
    }

    // ---- seleção ----

    pub fn selection(&self) -> Option<(Pos, Pos)> {
        (self.cursor != self.anchor)
            .then(|| (self.cursor.min(self.anchor), self.cursor.max(self.anchor)))
    }

    pub fn move_to(&mut self, pos: Pos, extend: bool) {
        self.cursor = self.clamp(pos);
        if !extend {
            self.anchor = self.cursor;
        }
        self.typing = false;
    }

    pub fn select(&mut self, from: Pos, to: Pos) {
        self.anchor = self.clamp(from);
        self.cursor = self.clamp(to);
        self.typing = false;
    }

    pub fn select_all(&mut self) {
        self.select(Pos::default(), self.end());
    }

    pub fn select_word(&mut self, pos: Pos) {
        let pos = self.clamp(pos);
        let range = self.word_at(pos);
        self.select(Pos::new(pos.line, range.start), Pos::new(pos.line, range.end));
    }

    pub fn word_at(&self, pos: Pos) -> Range<usize> {
        let line = &self.lines[pos.line];
        let before = line[..pos.byte].trim_end_matches(is_word).len();
        let after = line.len() - line[pos.byte..].trim_start_matches(is_word).len();
        before..after
    }

    pub fn slice(&self, from: Pos, to: Pos) -> String {
        if from.line == to.line {
            return self.lines[from.line][from.byte..to.byte].to_owned();
        }
        let mut text = self.lines[from.line][from.byte..].to_owned();
        for line in &self.lines[from.line + 1..to.line] {
            text.push('\n');
            text.push_str(line);
        }
        text.push('\n');
        text.push_str(&self.lines[to.line][..to.byte]);
        text
    }

    pub fn selected_text(&self) -> String {
        self.selection().map(|(a, b)| self.slice(a, b)).unwrap_or_default()
    }

    // ---- movimento ----

    pub fn left(&self, pos: Pos) -> Pos {
        match self.lines[pos.line][..pos.byte].chars().next_back() {
            Some(c) => Pos::new(pos.line, pos.byte - c.len_utf8()),
            None if pos.line > 0 => Pos::new(pos.line - 1, self.lines[pos.line - 1].len()),
            None => pos,
        }
    }

    pub fn right(&self, pos: Pos) -> Pos {
        match self.lines[pos.line][pos.byte..].chars().next() {
            Some(c) => Pos::new(pos.line, pos.byte + c.len_utf8()),
            None if pos.line + 1 < self.lines.len() => Pos::new(pos.line + 1, 0),
            None => pos,
        }
    }

    pub fn word_left(&self, pos: Pos) -> Pos {
        let before = self.lines[pos.line][..pos.byte].trim_end();
        let Some(last) = before.chars().next_back() else {
            return if pos.byte > 0 { Pos::new(pos.line, 0) } else { self.left(pos) };
        };
        let start = if is_word(last) {
            before.trim_end_matches(is_word).len()
        } else {
            before.len() - last.len_utf8()
        };
        Pos::new(pos.line, start)
    }

    pub fn word_right(&self, pos: Pos) -> Pos {
        let line = &self.lines[pos.line];
        let after = &line[pos.byte..];
        let Some(first) = after.chars().next() else { return self.right(pos) };
        let rest = if is_word(first) {
            after.trim_start_matches(is_word)
        } else {
            &after[first.len_utf8()..]
        };
        Pos::new(pos.line, line.len() - rest.trim_start().len())
    }

    /// Alterna entre o começo do texto e o começo da linha.
    pub fn home(&self, pos: Pos) -> Pos {
        let line = &self.lines[pos.line];
        let indent = line.len() - line.trim_start().len();
        Pos::new(pos.line, if pos.byte == indent { 0 } else { indent })
    }

    // ---- edição ----

    /// Troca o trecho sem mexer no histórico.
    fn splice(&mut self, start: Pos, end: Pos, text: &str) {
        let after = start.line + text.matches('\n').count();
        if start.line != end.line || after != start.line {
            let change = Move {
                from: start.line,
                to: end.line,
                after,
                keeps_first: !self.lines[start.line][..start.byte].trim().is_empty(),
                keeps_last: !self.lines[end.line][end.byte..].trim().is_empty(),
            };
            self.folded = self.folded.iter().filter_map(|line| change.apply(*line)).collect();
            self.bookmarks.retain_mut(|(_, line)| change.apply(*line).map(|new| *line = new).is_some());
            self.moves.push(change);
        }
        let mut joined = self.lines[start.line][..start.byte].to_owned();
        joined.push_str(text);
        joined.push_str(&self.lines[end.line][end.byte..]);
        self.lines.splice(start.line..=end.line, joined.split('\n').map(str::to_owned));
        self.revision += 1;
        self.dirty_from = self.dirty_from.min(start.line);
    }

    /// Recolhe ou abre a rotina que começa nesta linha e vai até `to`.
    pub fn toggle_fold(&mut self, from: usize, to: usize) {
        if self.folded.contains(&from) {
            self.folded.retain(|line| *line != from);
            return;
        }
        // O cursor não pode ficar onde não se vê
        let hidden = |pos: Pos| (from + 1..=to).contains(&pos.line);
        if hidden(self.cursor) || hidden(self.anchor) {
            self.move_to(Pos::new(from, self.lines[from].len()), false);
        }
        self.folded.push(from);
    }

    /// Põe um bookmark na linha do cursor. Se ele já está nela, tira.
    pub fn toggle_bookmark(&mut self, number: u8) {
        let here = (number, self.cursor.line);
        let was = self.bookmarks.contains(&here);
        self.bookmarks.retain(|(n, _)| *n != number);
        if !was {
            self.bookmarks.push(here);
        }
    }

    /// Leva o cursor ao bookmark. Falso se ele não existe neste arquivo.
    pub fn go_to_bookmark(&mut self, number: u8) -> bool {
        let Some((_, line)) = self.bookmarks.iter().find(|(n, _)| *n == number).copied() else {
            return false;
        };
        let start = self.lines.get(line).map_or(0, |text| text.len() - text.trim_start().len());
        self.move_to(Pos::new(line, start), false);
        true
    }

    /// A seleção, quando é um nome inteiro, como o de uma variável.
    pub fn selected_name(&self) -> Option<&str> {
        let (from, to) = self.selection().filter(|(from, to)| from.line == to.line)?;
        let name = &self.lines[from.line][from.byte..to.byte];
        let whole = self.word_at(from) == (from.byte..to.byte);
        (whole && !name.starts_with(char::is_numeric)).then_some(name)
    }

    /// Quantos passos dá para desfazer.
    pub fn steps(&self) -> usize {
        self.undo.len()
    }

    /// Desfaz até sobrarem `steps` passos e troca as linhas a partir de `first`, como um passo só.
    pub fn rewrite(&mut self, steps: usize, first: usize, lines: &[String]) {
        while self.undo.len() > steps {
            self.undo();
        }
        let last = first + lines.len() - 1;
        self.replace(Pos::new(first, 0), Pos::new(last, usize::MAX), &lines.join("\n"));
    }

    /// Leva linhas marcadas para onde o código delas foi, e tira as de linhas apagadas. Vale para o
    /// que mudou desde a última chamada.
    pub fn follow_lines<T>(&mut self, marks: &mut Vec<T>, line: impl Fn(&mut T) -> Option<&mut usize>) {
        for change in std::mem::take(&mut self.moves) {
            marks.retain_mut(|mark| {
                let Some(line) = line(mark) else { return true };
                match change.apply(*line) {
                    Some(new) => {
                        *line = new;
                        true
                    }
                    None => false,
                }
            });
        }
    }

    /// Troca um trecho por outro, como um passo de desfazer.
    pub fn replace(&mut self, start: Pos, end: Pos, text: &str) {
        if self.read_only {
            return;
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let (start, end) = (self.clamp(start), self.clamp(end));
        let removed = self.slice(start, end);
        if removed == text {
            return;
        }
        self.splice(start, end, &text);
        if self.saved.is_some_and(|saved| saved > self.undo.len()) {
            self.saved = None; // o ponto salvo estava no futuro que se perde agora
        }
        self.redo.clear();
        self.undo.push(Edit {
            start,
            removed,
            inserted: text.clone(),
            cursor_before: self.cursor,
            anchor_before: self.anchor,
        });
        self.cursor = end_of(start, &text);
        self.anchor = self.cursor;
        self.typing = false;
    }

    pub fn insert(&mut self, text: &str) {
        let (start, end) = self.selection().unwrap_or((self.cursor, self.cursor));
        self.replace(start, end, text);
        // Escrever o mesmo texto que estava selecionado não muda nada, mas vai para o fim dele
        if self.selection().is_some() && !self.read_only {
            self.move_to(end, false);
        }
    }

    /// Como `insert`, mas letras seguidas viram um passo só de desfazer.
    pub fn type_text(&mut self, text: &str) {
        let count = self.undo.len();
        let joins = self.typing
            && self.selection().is_none()
            && self.saved != Some(count)
            && !text.contains(['\n', ' '])
            && self.undo.last().is_some_and(|e| end_of(e.start, &e.inserted) == self.cursor);
        if joins && let Some(edit) = self.undo.last_mut() {
            edit.inserted.push_str(text);
            let at = self.cursor;
            self.splice(at, at, text);
            self.cursor = end_of(at, text);
            self.anchor = self.cursor;
        } else {
            self.insert(text);
        }
        self.typing = true;
    }

    /// Quebra a linha mantendo o recuo.
    pub fn new_line(&mut self) {
        let at = self.selection().map_or(self.cursor, |(start, _)| start);
        let line = &self.lines[at.line];
        let indent = (line.len() - line.trim_start().len()).min(at.byte);
        let text = format!("\n{}", &line[..indent]);
        self.insert(&text);
    }

    pub fn backspace(&mut self, word: bool) {
        let start = if word { self.word_left(self.cursor) } else { self.left(self.cursor) };
        let (start, end) = self.selection().unwrap_or((start, self.cursor));
        self.replace(start, end, "");
    }

    pub fn delete(&mut self, word: bool) {
        let end = if word { self.word_right(self.cursor) } else { self.right(self.cursor) };
        let (start, end) = self.selection().unwrap_or((self.cursor, end));
        self.replace(start, end, "");
    }

    /// Recua ou avança as linhas selecionadas em `size` espaços.
    /// Troca as linhas da seleção, inteiras. Uma com só o começo selecionado fica de fora.
    fn change_lines(&mut self, change: impl FnOnce(&mut Vec<String>)) {
        let Some((start, end)) = self.selection() else { return };
        let last = if end.byte == 0 && end.line > start.line { end.line - 1 } else { end.line };
        let mut lines = self.lines[start.line..=last].to_vec();
        change(&mut lines);
        let from = Pos::new(start.line, 0);
        self.replace(from, Pos::new(last, self.lines[last].len()), &lines.join("\n"));
        self.select(from, Pos::new(last, self.lines[last].len()));
    }

    /// Comenta as linhas com `//`, ou tira se todas já estão assim. Sem seleção vale a do cursor, que
    /// desce uma linha, como no Delphi.
    pub fn toggle_comment(&mut self) {
        let change = |lines: &mut Vec<String>| {
            let filled = |line: &&mut String| !line.trim().is_empty();
            let done = lines.iter_mut().filter(filled).all(|l| l.trim_start().starts_with("//"));
            for line in lines.iter_mut().filter(filled) {
                *line = if done { line.replacen("//", "", 1) } else { format!("//{line}") };
            }
        };
        if self.selection().is_some() {
            return self.change_lines(change);
        }
        let Pos { line, byte } = self.cursor;
        let mut lines = vec![self.lines[line].clone()];
        change(&mut lines);
        self.replace(Pos::new(line, 0), Pos::new(line, self.lines[line].len()), &lines[0]);
        self.move_to(Pos::new((line + 1).min(self.lines.len() - 1), byte), false);
    }

    /// Troca linhas inteiras em um passo só de desfazer. Cada marca continua na linha dela, e o
    /// cursor também. `changes` está na ordem das linhas.
    pub fn change_each(&mut self, changes: &[(usize, Vec<String>)]) {
        let (Some((first, _)), Some((last, _))) = (changes.first(), changes.last()) else { return };
        if self.read_only {
            return;
        }
        let (first, last) = (*first, *last);
        let mut lines = Vec::new();
        let mut rest = changes.iter().peekable();
        let mut steps = Vec::new();
        for (line, old) in self.lines.iter().enumerate().take(last + 1).skip(first) {
            let Some((_, new)) = rest.next_if(|(changed, _)| *changed == line) else {
                lines.push(old.clone());
                continue;
            };
            if new.is_empty() {
                // A linha some e a de baixo sobe
                steps.push(Move { from: line, to: line + 1, after: line, keeps_first: false, keeps_last: true });
            } else if new.len() > 1 {
                let after = line + new.len() - 1;
                steps.push(Move { from: line, to: line, after, keeps_first: true, keeps_last: false });
            }
            lines.extend_from_slice(new);
        }
        // De baixo para cima, uma não muda o lugar da outra
        steps.reverse();
        let follow = |line: usize| steps.iter().try_fold(line, |line, step| step.apply(line));
        let folded = self.folded.iter().filter_map(|line| follow(*line)).collect();
        let bookmarks = self.bookmarks.iter().filter_map(|(n, line)| Some((*n, follow(*line)?))).collect();
        let cursor = self.cursor;
        let margin = |line: &str| line.len() - line.trim_start().len();
        let inside = cursor.byte.saturating_sub(margin(&self.lines[cursor.line]));
        let moves = self.moves.len();
        let end = Pos::new(last, self.lines[last].len());
        if lines.is_empty() {
            self.replace(Pos::new(first, 0), Pos::new(last + 1, 0), "");
        } else {
            self.replace(Pos::new(first, 0), end, &lines.join("\n"));
        }
        self.moves.truncate(moves);
        let line = follow(cursor.line).unwrap_or(cursor.line).min(self.lines.len() - 1);
        self.moves.extend(steps);
        self.folded = folded;
        self.bookmarks = bookmarks;
        self.move_to(Pos::new(line, margin(&self.lines[line]) + inside), false);
    }

    /// Na ordem do dicionário: sem diferença entre maiúsculas, nem entre letras com e sem acento.
    pub fn sort_lines(&mut self) {
        self.change_lines(|lines| lines.sort_by_cached_key(|line| (sort_key(line), line.clone())));
    }

    /// Põe os `:=` da seleção na mesma coluna.
    pub fn align_assignments(&mut self) {
        self.change_lines(|lines| {
            let left = |line: &str| line.find(":=").map(|at| line[..at].trim_end().to_owned());
            let widest = lines.iter().filter_map(|l| left(l)).map(|l| l.chars().count()).max();
            for line in lines.iter_mut() {
                if let (Some(text), Some(widest)) = (left(line), widest) {
                    let spaces = " ".repeat(widest - text.chars().count() + 1);
                    let rest = &line[line.find(":=").unwrap_or(0)..];
                    *line = format!("{text}{spaces}{rest}");
                }
            }
        });
    }

    pub fn indent(&mut self, back: bool, size: usize) {
        let spaces = " ".repeat(size);
        let (start, end) = self.selection().unwrap_or((self.cursor, self.cursor));
        if start.line == end.line && !back {
            let column = self.lines[start.line][..start.byte].chars().count();
            self.insert(&spaces[column % size..]);
            return;
        }
        // Uma linha com só o começo selecionado fica de fora
        let last = if end.byte == 0 && end.line > start.line { end.line - 1 } else { end.line };
        let text: Vec<String> = self.lines[start.line..=last]
            .iter()
            .map(|line| match back {
                true => match line.strip_prefix('\t') {
                    Some(rest) => rest.to_owned(),
                    None => {
                        let blank = line.len() - line.trim_start_matches(' ').len();
                        line[blank.min(size)..].to_owned()
                    }
                },
                false if line.is_empty() => String::new(),
                false => format!("{spaces}{line}"),
            })
            .collect();
        let (from, to) = (Pos::new(start.line, 0), Pos::new(last, self.lines[last].len()));
        let single = start == end;
        let from_end = self.lines[start.line].len() - start.byte;
        self.replace(from, to, &text.join("\n"));
        if single {
            let byte = self.lines[start.line].len().saturating_sub(from_end);
            self.move_to(Pos::new(start.line, byte), false);
        } else {
            self.select(from, Pos::new(last, self.lines[last].len()));
        }
    }

    pub fn undo(&mut self) {
        let Some(edit) = self.undo.pop() else { return };
        self.splice(edit.start, end_of(edit.start, &edit.inserted), &edit.removed);
        self.cursor = self.clamp(edit.cursor_before);
        self.anchor = self.clamp(edit.anchor_before);
        self.typing = false;
        self.redo.push(edit);
    }

    pub fn redo(&mut self) {
        let Some(edit) = self.redo.pop() else { return };
        self.splice(edit.start, end_of(edit.start, &edit.removed), &edit.inserted);
        self.cursor = end_of(edit.start, &edit.inserted);
        self.anchor = self.cursor;
        self.typing = false;
        self.undo.push(edit);
    }

    /// Seleciona a ocorrência seguinte ou a anterior, e dá a volta no fim.
    pub fn find(&mut self, query: &Query, back: bool) -> bool {
        let matcher = query.matcher();
        let (start, end) = self.selection().unwrap_or((self.cursor, self.cursor));
        let count = self.lines.len();
        for step in 0..=count {
            let from = if back { start } else { end };
            let line = if back { from.line + count * 2 - step } else { from.line + step } % count;
            let found = matcher.matches(&self.lines[line]);
            // Na primeira linha, só o que vem depois (ou antes) de onde está
            let range = match (back, step == 0) {
                (false, true) => found.into_iter().find(|r| r.start >= from.byte),
                (false, false) => found.into_iter().next(),
                (true, true) => found.into_iter().rfind(|r| r.end <= from.byte),
                (true, false) => found.into_iter().next_back(),
            };
            if let Some(range) = range {
                self.select(Pos::new(line, range.start), Pos::new(line, range.end));
                return true;
            }
        }
        false
    }

    /// Troca a ocorrência selecionada. Falso se a seleção não é uma.
    pub fn replace_found(&mut self, query: &Query, with: &str) -> bool {
        let Some((start, end)) = self.selection().filter(|(a, b)| a.line == b.line) else {
            return false;
        };
        let found = query.matches(&self.lines[start.line]).contains(&(start.byte..end.byte));
        if found && !self.read_only {
            self.insert(with);
        }
        found
    }

    /// Troca tudo, em um passo só de desfazer. Devolve quantas trocou.
    pub fn replace_all(&mut self, query: &Query, with: &str) -> usize {
        if self.read_only {
            return 0;
        }
        let matcher = query.matcher();
        let mut count = 0;
        let mut changed: Vec<(usize, String)> = Vec::new();
        for (index, line) in self.lines.iter().enumerate() {
            let found = matcher.matches(line);
            if found.is_empty() {
                continue;
            }
            count += found.len();
            let (mut text, mut at) = (String::new(), 0);
            for range in found {
                text.push_str(&line[at..range.start]);
                text.push_str(with);
                at = range.end;
            }
            text.push_str(&line[at..]);
            changed.push((index, text));
        }
        let (Some(first), Some(last)) = (changed.first(), changed.last()) else { return 0 };
        let (first, last) = (first.0, last.0);
        let mut lines = self.lines[first..=last].to_vec();
        for (index, text) in changed {
            lines[index - first] = text;
        }
        let cursor = self.cursor;
        let end = Pos::new(last, self.lines[last].len());
        self.replace(Pos::new(first, 0), end, &lines.join("\n"));
        self.move_to(self.clamp(cursor), false);
        count
    }
}

fn sort_key(line: &str) -> String {
    let plain = |c: char| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    };
    line.to_lowercase().chars().map(plain).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_follow_their_lines() {
        let new = || TextBuffer::new("a\n  b\nc\nd");
        let check = |buffer: &mut TextBuffer, wanted: &[usize]| {
            let mut marks = vec![0usize, 1, 2, 3];
            buffer.follow_lines(&mut marks, |m| Some(m));
            assert_eq!(marks, wanted, "{:?}", buffer.lines());
        };
        // Enter antes do código, com o recuo; no meio; e no fim dele
        for (byte, wanted) in [(0, [0, 2, 3, 4]), (2, [0, 2, 3, 4]), (3, [0, 1, 3, 4])] {
            let mut buffer = new();
            buffer.move_to(Pos::new(1, byte), false);
            buffer.new_line();
            check(&mut buffer, &wanted);
            buffer.undo();
            let mut marks = wanted.to_vec();
            buffer.follow_lines(&mut marks, |m| Some(m));
            assert_eq!(marks, [0, 1, 2, 3]);
        }
        // A linha inteira selecionada, com a quebra depois ou antes dela
        let mut buffer = new();
        buffer.select(Pos::new(1, 0), Pos::new(2, 0));
        buffer.delete(false);
        check(&mut buffer, &[0, 1, 2]);
        let mut buffer = new();
        buffer.select(Pos::new(0, 1), Pos::new(1, 3));
        buffer.delete(false);
        check(&mut buffer, &[0, 1, 2]);
        // Trocar o texto, sem criar linhas, não tira nada
        let mut buffer = new();
        buffer.select_all();
        buffer.sort_lines();
        buffer.indent(false, 2);
        check(&mut buffer, &[0, 1, 2, 3]);
    }

    #[test]
    fn comments_and_uncomments() {
        let mut buffer = TextBuffer::new("  a;\n\n  b;\nc;");
        buffer.toggle_comment();
        assert_eq!((buffer.lines()[0].as_str(), buffer.cursor().line), ("//  a;", 1));
        buffer.select(Pos::new(0, 0), Pos::new(3, 0));
        buffer.toggle_comment();
        assert_eq!(buffer.text(), "////  a;\n\n//  b;\nc;");
        buffer.toggle_comment();
        assert_eq!(buffer.text(), "//  a;\n\n  b;\nc;");
        buffer.move_to(Pos::new(0, 0), false);
        buffer.toggle_comment();
        assert_eq!(buffer.lines()[0], "  a;");
        buffer.undo();
        assert_eq!(buffer.lines()[0], "//  a;", "um passo só");
    }

    #[test]
    fn sorts_and_aligns_the_selected_lines() {
        let mut buffer = TextBuffer::new("fim\nzebra\nÁgua\nbola\nagora\nfim");
        buffer.select(Pos::new(1, 2), Pos::new(5, 0));
        buffer.sort_lines();
        assert_eq!(buffer.text(), "fim\nagora\nÁgua\nbola\nzebra\nfim");
        buffer.undo();
        assert_eq!(buffer.text(), "fim\nzebra\nÁgua\nbola\nagora\nfim", "um passo só");
        let mut buffer = TextBuffer::new("  a := 1;\n  Ação   := 2;\n  x;");
        buffer.select_all();
        buffer.align_assignments();
        assert_eq!(buffer.text(), "  a    := 1;\n  Ação := 2;\n  x;");
    }

    #[test]
    fn keeps_the_file_exactly() {
        for text in ["a\r\nb\r\n", "a\nb", "", "\u{feff}unit x;\r\n", "ação\n"] {
            assert_eq!(TextBuffer::new(text).file_text(), text);
        }
    }

    #[test]
    fn typing_undoes_together_and_tracks_saving() {
        let mut b = TextBuffer::new("begin\n  x\nend.");
        b.move_to(Pos::new(1, 3), false);
        for c in ["á", "b", "c"] {
            b.type_text(c);
        }
        b.new_line();
        assert_eq!(b.text(), "begin\n  xábc\n  \nend.");
        b.undo();
        b.mark_saved();
        b.undo();
        assert_eq!(b.text(), "begin\n  x\nend.");
        assert!(b.modified());
        b.redo();
        assert!(!b.modified());
        b.type_text("z");
        b.undo();
        assert!(!b.modified(), "voltar ao ponto salvo não é mudança");
        b.undo();
        b.type_text("q");
        assert!(b.modified());
        b.undo();
        assert!(b.modified(), "o ponto salvo foi descartado");
    }

    #[test]
    fn edits_across_lines() {
        let mut b = TextBuffer::new("one\ntwo\nthree");
        b.select(Pos::new(2, 2), Pos::new(0, 1));
        assert_eq!(b.selected_text(), "ne\ntwo\nth");
        b.insert("X\r\nY");
        assert_eq!(b.text(), "oX\nYree");
        b.undo();
        assert_eq!(b.selected_text(), "ne\ntwo\nth");
        b.move_to(Pos::new(1, 0), false);
        b.backspace(false);
        assert_eq!(b.text(), "onetwo\nthree");
    }

    #[test]
    fn indents_and_finds() {
        let mut b = TextBuffer::new("a\nAÇÃO b\n");
        b.select_all();
        b.indent(false, 2);
        assert_eq!(b.text(), "  a\n  AÇÃO b\n");
        b.indent(true, 2);
        assert_eq!(b.text(), "a\nAÇÃO b\n");
        assert!(b.find(&any("ação"), false));
        assert_eq!(b.selected_text(), "AÇÃO");
        assert!(b.find(&any("A"), false), "dá a volta");
        assert_eq!(b.cursor().line, 0);
        assert!(!b.find(&any("zz"), false));
    }

    fn any(text: &str) -> Query {
        Query { text: text.into(), ..Default::default() }
    }

    #[test]
    fn finds_backwards_and_replaces() {
        let mut b = TextBuffer::new("x = X;\ny\n  x;");
        let at = |b: &mut TextBuffer, back| {
            assert!(b.find(&any("x"), back));
            let start = b.selection().unwrap().0;
            (start.line, start.byte)
        };
        let forward: Vec<_> = (0..4).map(|_| at(&mut b, false)).collect();
        assert_eq!(forward, [(0, 0), (0, 4), (2, 2), (0, 0)]);
        let back: Vec<_> = (0..4).map(|_| at(&mut b, true)).collect();
        assert_eq!(back, [(2, 2), (0, 4), (0, 0), (2, 2)]);

        assert!(b.replace_found(&any("x"), "ação"));
        assert!(!b.replace_found(&any("x"), "z"), "nada selecionado");
        assert_eq!(b.text(), "x = X;\ny\n  ação;");
        b.move_to(Pos::new(1, 1), false);
        assert_eq!(b.replace_all(&any("x"), "xx"), 2);
        assert_eq!((b.text().as_str(), b.cursor()), ("xx = xx;\ny\n  ação;", Pos::new(1, 1)));
        b.undo();
        assert_eq!(b.text(), "x = X;\ny\n  ação;", "um passo só");
        assert_eq!(b.replace_all(&any("não há"), "a"), 0);
        b.read_only = true;
        assert_eq!(b.replace_all(&any("x"), "a"), 0);
    }

    #[test]
    fn random_edits_undo_completely() {
        let original = "unit x;\n\nação é\n  begin\nend.";
        let mut b = TextBuffer::new(original);
        let mut seed = 7u32;
        let mut next = |max: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) as usize % max.max(1)
        };
        for _ in 0..3000 {
            let line = next(b.lines().len());
            let pos = Pos::new(line, next(b.lines()[line].len() + 1));
            b.move_to(pos, next(3) == 0);
            match next(8) {
                0 => b.type_text("ã"),
                1 => b.new_line(),
                2 => b.backspace(next(2) == 0),
                3 => b.delete(next(2) == 0),
                4 => b.indent(next(2) == 0, 1 + next(4)),
                5 => b.insert("x\ny\n"),
                6 => b.undo(),
                _ => b.redo(),
            }
        }
        while !b.undo.is_empty() {
            b.undo();
        }
        assert_eq!(b.text(), original);
    }

    #[test]
    fn changes_lines_and_keeps_the_marks() {
        let mut buffer = TextBuffer::new("a\nb begin\n\n\nc\nd");
        buffer.move_to(Pos::new(4, 1), false);
        buffer.folded = vec![4];
        let changes = [(1, vec!["b".to_owned(), "begin".to_owned()]), (3, vec![]), (4, vec!["  c".to_owned()])];
        buffer.change_each(&changes);
        assert_eq!(buffer.text(), "a\nb\nbegin\n\n  c\nd");
        assert_eq!((buffer.cursor(), buffer.folded.as_slice()), (Pos::new(4, 3), &[4][..]));
        let mut marks = vec![1, 4, 5];
        buffer.follow_lines(&mut marks, |m| Some(m));
        assert_eq!(marks, [1, 4, 5]);
        buffer.undo();
        assert_eq!(buffer.text(), "a\nb begin\n\n\nc\nd");
        buffer.change_each(&[(2, vec![])]);
        assert_eq!(buffer.text(), "a\nb begin\n\nc\nd");
    }
}
