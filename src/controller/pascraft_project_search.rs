//! Controller: procura um texto em todos os arquivos do projeto, sem travar a janela.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use super::pascraft_designer::Wake;
use crate::model::pascraft_files::read_text;
use crate::model::pascraft_search::{FileMatches, Found, Matcher, Query};

/// Mais do que isto ninguém lê, e a lista ficaria pesada.
const MAX_SHOWN: usize = 5000;

#[derive(Debug, Clone, Default)]
pub struct SearchResults {
    pub query: Query,
    pub files: Vec<FileMatches>,
    pub total: usize,
    /// Arquivos que não puderam ser lidos.
    pub skipped: Vec<PathBuf>,
}

pub struct PasCraftProjectSearch {
    running: Option<Receiver<SearchResults>>,
    pub results: Option<SearchResults>,
    wake: Wake,
}

/// Um arquivo do projeto e, se está aberto com mudanças, o texto da tela.
pub type Source = (PathBuf, Option<String>);

impl PasCraftProjectSearch {
    pub fn new(wake: Wake) -> Self {
        Self { running: None, results: None, wake }
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Uma busca nova abandona a anterior.
    pub fn start(&mut self, query: Query, sources: Vec<Source>) {
        let (sender, receiver) = channel();
        self.running = Some(receiver);
        let wake = self.wake.clone();
        thread::spawn(move || {
            let _ = sender.send(search(query, sources));
            wake();
        });
    }

    pub fn poll(&mut self) {
        if let Some(results) = self.running.as_ref().and_then(|r| r.try_recv().ok()) {
            self.results = Some(results);
            self.running = None;
        }
    }

    pub fn clear(&mut self) {
        self.running = None;
        self.results = None;
    }
}

fn search(query: Query, sources: Vec<Source>) -> SearchResults {
    let matcher = query.matcher();
    let mut results = SearchResults { query, ..Default::default() };
    for (path, text) in sources {
        let text = match text.map_or_else(|| read_text(&path), Ok) {
            Ok(text) => text,
            Err(_) => {
                results.skipped.push(path);
                continue;
            }
        };
        let room = MAX_SHOWN.saturating_sub(results.total);
        let file = search_text(&matcher, &path, &text, room);
        if file.count > 0 {
            results.total += file.count;
            results.files.push(file);
        }
    }
    results
}

fn search_text(matcher: &Matcher, path: &Path, text: &str, room: usize) -> FileMatches {
    let mut file = FileMatches { path: path.to_owned(), found: Vec::new(), count: 0 };
    for (number, line) in text.lines().enumerate() {
        for range in matcher.matches(line) {
            file.count += 1;
            if file.found.len() < room {
                file.found.push(Found::new(number, line, range));
            }
        }
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_everything_and_shows_a_part() {
        let query = Query { text: "a".into(), ..Default::default() };
        let many = "a a a\r\n".repeat(MAX_SHOWN);
        let missing = PathBuf::from("nao-existe.pas");
        let sources =
            vec![("1.pas".into(), Some(many)), ("2.pas".into(), Some("b\na".into())), (missing.clone(), None)];
        let results = search(query, sources);
        assert_eq!(results.total, MAX_SHOWN * 3 + 1);
        assert_eq!(results.files.iter().map(|f| f.found.len()).sum::<usize>(), MAX_SHOWN);
        assert_eq!(results.files[1].count, 1, "o arquivo entra mesmo sem caber na lista");
        assert_eq!(results.skipped, [missing]);
    }
}
