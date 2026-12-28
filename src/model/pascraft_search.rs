//! Model: procurar um texto em linhas de código.

use std::ops::Range;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Query {
    pub text: String,
    pub match_case: bool,
    pub whole_word: bool,
}

/// "1 troca", "2 trocas".
pub fn counted(count: usize, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Query {
    fn needle(&self) -> Vec<char> {
        match self.match_case {
            true => self.text.chars().collect(),
            false => self.text.chars().flat_map(char::to_lowercase).collect(),
        }
    }

    /// Todas as ocorrências em uma linha, em bytes, sem se sobrepor.
    pub fn matches(&self, line: &str) -> Vec<Range<usize>> {
        self.matcher().matches(line)
    }

    /// Para procurar em muitas linhas.
    pub fn matcher(&self) -> Matcher {
        Matcher { needle: self.needle(), match_case: self.match_case, whole_word: self.whole_word }
    }
}

pub struct Matcher {
    needle: Vec<char>,
    match_case: bool,
    whole_word: bool,
}

impl Matcher {
    fn end_at(&self, line: &str, begin: usize) -> Option<usize> {
        let mut wanted = self.needle.iter();
        for (at, c) in line[begin..].char_indices() {
            if self.match_case {
                if wanted.next() != Some(&c) {
                    return None;
                }
            } else {
                for lower in c.to_lowercase() {
                    if wanted.next() != Some(&lower) {
                        return None;
                    }
                }
            }
            if wanted.len() == 0 {
                return Some(begin + at + c.len_utf8());
            }
        }
        None
    }

    pub fn matches(&self, line: &str) -> Vec<Range<usize>> {
        let mut found: Vec<Range<usize>> = Vec::new();
        if self.needle.is_empty() {
            return found;
        }
        let mut before = None;
        for (begin, c) in line.char_indices() {
            let free = found.last().is_none_or(|last| last.end <= begin);
            if free
                && !(self.whole_word && before.is_some_and(is_word))
                && let Some(end) = self.end_at(line, begin)
                && !(self.whole_word && line[end..].chars().next().is_some_and(is_word))
            {
                found.push(begin..end);
            }
            before = Some(c);
        }
        found
    }
}

/// Uma ocorrência, com o que aparece em volta dela.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// A partir de 0.
    pub line: usize,
    pub range: Range<usize>,
    pub before: String,
    pub text: String,
    pub after: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileMatches {
    pub path: PathBuf,
    pub found: Vec<Found>,
    /// Inclui as que não couberam em `found`.
    pub count: usize,
}

impl Found {
    pub fn new(line: usize, content: &str, range: Range<usize>) -> Self {
        let before = content[..range.start].trim_start();
        let skip = before.chars().count().saturating_sub(60);
        Self {
            line,
            before: before.chars().skip(skip).collect(),
            text: content[range.clone()].to_owned(),
            after: content[range.end..].chars().take(120).collect(),
            range,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, match_case: bool, whole_word: bool, line: &str) -> Vec<Range<usize>> {
        Query { text: text.into(), match_case, whole_word }.matches(line)
    }

    #[test]
    fn finds_with_options() {
        assert_eq!(found("nome", false, false, "Nome, NomeB, _nome"), [0..4, 6..10, 14..18]);
        assert_eq!(found("Nome", true, false, "Nome, nome"), vec![0..4]);
        assert_eq!(found("nome", false, true, "Nome, NomeB, _nome, nome"), [0..4, 20..24]);
        assert_eq!(found("ação", false, false, "xAÇÃO"), vec![1..7]);
        assert_eq!(found("aa", false, false, "aaaaa"), [0..2, 2..4]);
        assert_eq!(found(":=", false, true, "a := b"), vec![2..4]);
        assert!(found("", false, false, "a").is_empty());
        assert!(found("abc", false, false, "ab").is_empty());
    }
}
