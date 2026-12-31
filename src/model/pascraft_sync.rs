//! Model: a edição conjunta. Nas linhas escolhidas, mudar um nome muda todos os iguais a ele.

use std::collections::HashMap;
use std::ops::Range;

use super::pascraft_highlight::{Kind, Language, State, tokens};
use super::pascraft_text::{Pos, TextBuffer};

/// Onde um nome está: a linha e o trecho dela.
pub type Place = (usize, Range<usize>);

/// Os lugares de cada nome, em minúsculas e na ordem do texto. Só os que aparecem mais de uma vez.
fn repeated(lines: &[String], first: usize, last: usize, mut state: State) -> Vec<Vec<Place>> {
    let mut names: HashMap<String, Vec<Place>> = HashMap::new();
    for (index, line) in lines.iter().enumerate().take(last + 1).skip(first) {
        let (found, next) = tokens(line, state, Language::Pascal);
        state = next;
        for (range, kind) in found {
            // Um comentário costuma falar das variáveis. Já um texto é o que aparece para as pessoas
            if !matches!(kind, Kind::Identifier | Kind::Comment) {
                continue;
            }
            for word in words(&line[range.clone()]) {
                let word = range.start + word.start..range.start + word.end;
                names.entry(line[word.clone()].to_lowercase()).or_default().push((index, word));
            }
        }
    }
    let mut groups: Vec<_> = names.into_values().filter(|places| places.len() > 1).collect();
    groups.sort_by_key(|places| (places[0].0, places[0].1.start));
    groups
}

fn words(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_alphanumeric() || c == '_', start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                start = None;
                if !text[from..].starts_with(|c: char| c.is_numeric()) {
                    found.push(from..at);
                }
            }
            _ => {}
        }
    }
    found
}

/// O nome que está mudando.
#[derive(Debug, Clone)]
struct Editing {
    /// As linhas e os lugares de antes da primeira letra, e quantos passos de desfazer havia.
    original: Vec<String>,
    places: Vec<Place>,
    steps: usize,
    /// Em qual deles a pessoa escreve, e o que já está escrito.
    at: usize,
    text: String,
}

impl Editing {
    /// Onde cada um está agora.
    fn now(&self) -> Vec<Place> {
        let (mut line, mut shift) = (usize::MAX, 0isize);
        let place = |(index, range): &Place| {
            if *index != line {
                (line, shift) = (*index, 0);
            }
            let start = range.start.saturating_add_signed(shift);
            shift += self.text.len() as isize - range.len() as isize;
            (*index, start..start + self.text.len())
        };
        self.places.iter().map(place).collect()
    }

    /// As linhas com o texto novo em todos os lugares.
    fn lines(&self, first: usize) -> Vec<String> {
        let mut lines = self.original.clone();
        for (index, range) in self.places.iter().rev() {
            lines[index - first].replace_range(range.clone(), &self.text);
        }
        lines
    }
}

#[derive(Debug, Clone)]
pub struct SyncEdit {
    pub first: usize,
    pub last: usize,
    state: State,
    count: usize,
    revision: u64,
    groups: Vec<Vec<Place>>,
    editing: Option<Editing>,
}

impl SyncEdit {
    /// Começa nas linhas da seleção e já seleciona o primeiro nome. None: nenhum se repete.
    pub fn start(buffer: &mut TextBuffer, state: State) -> Option<Self> {
        let (from, to) = buffer.selection().filter(|(from, to)| from.line < to.line)?;
        if buffer.read_only {
            return None;
        }
        // Uma linha com só o começo selecionado fica de fora
        let last = if to.byte == 0 { to.line - 1 } else { to.line };
        let mut sync = Self {
            first: from.line,
            last,
            state,
            count: buffer.lines().len(),
            revision: buffer.revision,
            groups: repeated(buffer.lines(), from.line, last, state),
            editing: None,
        };
        sync.next(buffer, false).then_some(sync)
    }

    /// Os nomes que se repetem, e se cada um é o que está mudando.
    pub fn places(&self) -> Vec<(Place, bool)> {
        let now: std::collections::HashSet<Place> = self.editing.iter().flat_map(Editing::now).collect();
        let others = self.groups.iter().flatten().filter(|p| !now.contains(p)).cloned();
        let others: Vec<_> = others.map(|p| (p, false)).collect();
        now.into_iter().map(|p| (p, true)).chain(others).collect()
    }

    /// Seleciona o próximo nome, ou o anterior. Falso se não há nenhum.
    pub fn next(&mut self, buffer: &mut TextBuffer, back: bool) -> bool {
        let now = self.editing.as_ref().and_then(|e| e.now().first().cloned());
        let before = |place: &Place| now.as_ref().is_some_and(|n| (place.0, place.1.start) < (n.0, n.1.start));
        let after = |place: &Place| now.as_ref().is_none_or(|n| (place.0, place.1.start) > (n.0, n.1.start));
        let mut firsts = self.groups.iter().map(|places| &places[0]);
        let found = if back {
            firsts.clone().rfind(|p| before(p)).or_else(|| firsts.next_back())
        } else {
            firsts.clone().find(|p| after(p)).or_else(|| firsts.next())
        };
        let Some((line, range)) = found.cloned() else { return false };
        buffer.select(Pos::new(line, range.start), Pos::new(line, range.end));
        self.edit_at(buffer);
        true
    }

    /// O nome em que o cursor está passa a ser o que muda.
    fn edit_at(&mut self, buffer: &TextBuffer) {
        let cursor = buffer.cursor();
        let here = |(line, range): &Place| *line == cursor.line && (range.start..=range.end).contains(&cursor.byte);
        if self.editing.as_ref().is_some_and(|e| here(&e.now()[e.at])) {
            return;
        }
        let found = self.groups.iter().find_map(|places| Some((places, places.iter().position(here)?)));
        self.editing = found.map(|(places, at)| {
            let (line, range) = &places[at];
            Editing {
                original: buffer.lines()[self.first..=self.last].to_vec(),
                places: places.clone(),
                steps: buffer.steps(),
                at,
                text: buffer.lines()[*line][range.clone()].to_owned(),
            }
        });
    }

    /// Leva para os outros o que a pessoa acabou de escrever em um. Falso: a edição conjunta acabou.
    pub fn update(&mut self, buffer: &mut TextBuffer) -> bool {
        if buffer.lines().len() != self.count || buffer.read_only {
            return false;
        }
        if buffer.revision != self.revision {
            if !self.spread(buffer) {
                self.editing = None;
            }
            self.groups = repeated(buffer.lines(), self.first, self.last, self.state);
            self.revision = buffer.revision;
        }
        if !(self.first..=self.last).contains(&buffer.cursor().line) {
            return false;
        }
        self.edit_at(buffer);
        true
    }

    /// Falso se a mudança foi fora do nome.
    fn spread(&mut self, buffer: &mut TextBuffer) -> bool {
        let Some(editing) = &mut self.editing else { return false };
        let (line, range) = editing.now()[editing.at].clone();
        let expected = &editing.lines(self.first)[line - self.first];
        let new = &buffer.lines()[line];
        let (before, after) = (&expected[..range.start], &expected[range.end..]);
        if new.len() < before.len() + after.len() || !new.starts_with(before) || !new.ends_with(after) {
            return false;
        }
        let cursor = buffer.cursor();
        editing.text = new[before.len()..new.len() - after.len()].to_owned();
        let start = editing.now()[editing.at].1.start;
        let byte = (cursor.byte + start).saturating_sub(range.start);
        buffer.rewrite(editing.steps, self.first, &editing.lines(self.first));
        buffer.move_to(Pos::new(line, byte), false);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "begin\n  Nome.Texto := Nome.Outro; // o Nome\n  nome.Texto := 'Nome';\nend;\nNome";

    fn start() -> (TextBuffer, SyncEdit) {
        let mut buffer = TextBuffer::new(CODE);
        buffer.select(Pos::new(1, 0), Pos::new(3, 0));
        let sync = SyncEdit::start(&mut buffer, State::Code).unwrap();
        (buffer, sync)
    }

    fn type_in(buffer: &mut TextBuffer, sync: &mut SyncEdit, text: &str) {
        for c in text.chars() {
            buffer.type_text(&c.to_string());
            assert!(sync.update(buffer));
        }
    }

    #[test]
    fn changes_every_equal_name() {
        let (mut buffer, mut sync) = start();
        assert_eq!(buffer.selected_text(), "Nome");
        type_in(&mut buffer, &mut sync, "Edição1");
        let expected = "begin\n  Edição1.Texto := Edição1.Outro; // o Edição1\n  Edição1.Texto := 'Nome';\nend;\nNome";
        assert_eq!(buffer.text(), expected);
        assert_eq!(buffer.cursor(), Pos::new(1, 2 + "Edição1".len()));
        // Apagar tudo e escrever de novo continua valendo
        for _ in 0..7 {
            buffer.backspace(false);
            assert!(sync.update(&mut buffer));
        }
        type_in(&mut buffer, &mut sync, "a");
        assert_eq!(buffer.lines()[1], "  a.Texto := a.Outro; // o a");
        // Um passo só desfaz tudo
        buffer.undo();
        assert_eq!(buffer.text(), CODE);
        assert!(!buffer.modified());
    }

    #[test]
    fn goes_from_one_name_to_the_next() {
        let (mut buffer, mut sync) = start();
        type_in(&mut buffer, &mut sync, "ab");
        assert!(sync.next(&mut buffer, false));
        assert_eq!(buffer.selected_text(), "Texto");
        type_in(&mut buffer, &mut sync, "Caption");
        assert_eq!(buffer.lines()[2], "  ab.Caption := 'Nome';");
        assert!(sync.next(&mut buffer, false));
        assert_eq!(buffer.selected_text(), "ab", "depois do último, volta ao primeiro");
        assert!(sync.next(&mut buffer, true));
        assert_eq!(buffer.selected_text(), "Caption");
        // Escrever no segundo da linha também vale, e o cursor acompanha
        let at = buffer.lines()[1].rfind("ab.").unwrap();
        buffer.move_to(Pos::new(1, at + 2), false);
        assert!(sync.update(&mut buffer));
        type_in(&mut buffer, &mut sync, "cd");
        assert_eq!(buffer.lines()[1], "  abcd.Caption := abcd.Outro; // o abcd");
        assert_eq!(buffer.cursor().byte, at + 2 + 4);
        buffer.undo();
        assert_eq!(buffer.lines()[1], "  ab.Caption := ab.Outro; // o ab");
    }

    #[test]
    fn stops_outside() {
        let (mut buffer, mut sync) = start();
        // Escrever em outro lugar das linhas não muda os nomes
        buffer.move_to(Pos::new(1, 0), false);
        assert!(sync.update(&mut buffer));
        type_in(&mut buffer, &mut sync, "x");
        assert_eq!(buffer.lines()[1], "x  Nome.Texto := Nome.Outro; // o Nome");
        buffer.move_to(Pos::new(4, 0), false);
        assert!(!sync.update(&mut buffer));
        let (mut buffer, mut sync) = start();
        buffer.new_line();
        assert!(!sync.update(&mut buffer));
        // Sem nada repetido não começa
        let mut buffer = TextBuffer::new("a := 1;\nb := 2;");
        buffer.select_all();
        assert!(SyncEdit::start(&mut buffer, State::Code).is_none());
    }
}
