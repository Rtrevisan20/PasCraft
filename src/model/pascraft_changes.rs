//! Model: quais linhas mudaram desde que o arquivo foi aberto.

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LineChange {
    #[default]
    None,
    /// Mudou e ainda não foi salva.
    Unsaved,
    /// Mudou desde a abertura, e já está no disco.
    Saved,
}

/// Mais diferenças do que isto não valem uma comparação exata.
const MAX_EDITS: usize = 300;

/// Diz, para cada linha de `new`, se ela não veio de `old`.
fn differing(old: &[String], new: &[String]) -> Vec<bool> {
    compare(old, new).1
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DiffKind {
    Same,
    Removed,
    Added,
}

/// Uma linha da comparação de dois textos.
#[derive(Debug, Clone, PartialEq)]
pub struct DiffLine {
    pub kind: DiffKind,
    /// A linha em cada texto, a partir de 1. Zero: não está nele.
    pub old: usize,
    pub new: usize,
    pub text: String,
}

/// Tudo o que é preciso para ir de um texto ao outro, com as linhas iguais no meio.
pub fn diff(old: &[String], new: &[String]) -> Vec<DiffLine> {
    let (removed, added) = compare(old, new);
    let mut result = Vec::with_capacity(new.len());
    let (mut i, mut j) = (0, 0);
    while i < old.len() || j < new.len() {
        let (kind, text) = if i < old.len() && removed[i] {
            (DiffKind::Removed, &old[i])
        } else if j < new.len() && added[j] {
            (DiffKind::Added, &new[j])
        } else if i < old.len() && j < new.len() {
            (DiffKind::Same, &new[j])
        } else {
            debug_assert!(false, "as linhas iguais vêm aos pares");
            break;
        };
        i += usize::from(kind != DiffKind::Added);
        j += usize::from(kind != DiffKind::Removed);
        result.push(DiffLine {
            kind,
            old: if kind == DiffKind::Added { 0 } else { i },
            new: if kind == DiffKind::Removed { 0 } else { j },
            text: text.clone(),
        });
    }
    result
}

/// As linhas de `old` que saíram e as de `new` que entraram.
fn compare(old: &[String], new: &[String]) -> (Vec<bool>, Vec<bool>) {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let (old, middle) = (&old[start..], &new[start..]);
    let end = old.iter().rev().zip(middle.iter().rev()).take_while(|(a, b)| a == b).count();
    let (old, middle) = (&old[..old.len() - end], &middle[..middle.len() - end]);
    let mut result = (vec![false; start + old.len() + end], vec![false; new.len()]);
    let gone = &mut result.0[start..start + old.len()];
    let changed = &mut result.1[start..start + middle.len()];
    if old.is_empty() || middle.is_empty() {
        gone.fill(true);
        changed.fill(true);
    } else if !shortest_edit(old, middle, gone, changed) {
        gone.fill(true);
        changed.fill(true);
        if old.len() == middle.len() {
            for (index, changed) in changed.iter_mut().enumerate() {
                *changed = old[index] != middle[index];
                gone[index] = *changed;
            }
        }
    }
    result
}

/// O algoritmo de Myers. Falso se os textos são diferentes demais.
fn shortest_edit(
    old: &[String],
    new: &[String],
    gone: &mut [bool],
    changed: &mut [bool],
) -> bool {
    let (n, m) = (old.len() as isize, new.len() as isize);
    let limit = MAX_EDITS.min(old.len() + new.len()) as isize;
    // Até onde cada diagonal chegou em `old`, com espaço para as vizinhas
    let mut reach = vec![0isize; (2 * limit + 3) as usize];
    let at = |k: isize| (k + limit + 1) as usize;
    let mut history = Vec::new();
    for d in 0..=limit {
        history.push(reach[at(-d - 1)..=at(d + 1)].to_vec());
        for k in (-d..=d).step_by(2) {
            let down = k == -d || (k != d && reach[at(k - 1)] < reach[at(k + 1)]);
            let mut x = if down { reach[at(k + 1)] } else { reach[at(k - 1)] + 1 };
            while x < n && x - k >= 0 && x - k < m && old[x as usize] == new[(x - k) as usize] {
                x += 1;
            }
            reach[at(k)] = x;
            if x >= n && x - k >= m {
                mark(&history, k, n, gone, changed);
                return true;
            }
        }
    }
    false
}

/// Refaz o caminho de trás para a frente: cada passo para baixo é uma linha nova, e cada um
/// para o lado é uma que saiu.
fn mark(
    history: &[Vec<isize>],
    mut k: isize,
    mut x: isize,
    gone: &mut [bool],
    changed: &mut [bool],
) {
    for (d, reach) in history.iter().enumerate().skip(1).rev() {
        let d = d as isize;
        let at = |k: isize| reach[(k + d + 1) as usize];
        let down = k == -d || (k != d && at(k - 1) < at(k + 1));
        if down {
            x = at(k + 1);
            k += 1;
            if let Some(line) = changed.get_mut((x - k) as usize) {
                *line = true;
            }
        } else {
            x = at(k - 1);
            k -= 1;
            if let Some(line) = gone.get_mut(x as usize) {
                *line = true;
            }
        }
    }
    debug_assert!(x >= 0);
}

/// As marcas de um arquivo aberto.
#[derive(Debug, Default)]
pub struct LineChanges {
    opened: Vec<String>,
    saved: Vec<String>,
    /// A versão do texto em que `lines` foi calculada.
    seen: Option<u64>,
    lines: Vec<LineChange>,
}

impl LineChanges {
    pub fn new(lines: &[String]) -> Self {
        Self { opened: lines.to_vec(), saved: lines.to_vec(), seen: None, lines: Vec::new() }
    }

    pub fn mark_saved(&mut self, lines: &[String]) {
        self.saved = lines.to_vec();
        self.seen = None;
    }

    pub fn update(&mut self, lines: &[String], revision: u64) {
        if self.seen == Some(revision) {
            return;
        }
        self.seen = Some(revision);
        let unsaved = differing(&self.saved, lines);
        let changed = differing(&self.opened, lines);
        let kind = |(unsaved, changed)| match (unsaved, changed) {
            (true, _) => LineChange::Unsaved,
            (false, true) => LineChange::Saved,
            (false, false) => LineChange::None,
        };
        self.lines = unsaved.into_iter().zip(changed).map(kind).collect();
    }

    pub fn of(&self, line: usize) -> LineChange {
        self.lines.get(line).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.chars().map(String::from).collect()
    }

    fn new_lines(old: &str, new: &str) -> String {
        let result = differing(&lines(old), &lines(new));
        new.chars().zip(result).map(|(c, new)| if new { c } else { '.' }).collect()
    }

    #[test]
    fn a_diff_rebuilds_both_texts() {
        let mut seed = 7u32;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) % n
        };
        for size in [0, 1, 5, 40, 900] {
            for _ in 0..40 {
                let old: Vec<String> = (0..size).map(|_| next(6).to_string()).collect();
                let mut new = old.clone();
                for _ in 0..next(size + 2) {
                    let at = next(new.len() as u32 + 1) as usize;
                    if next(2) == 0 || at == new.len() {
                        new.insert(at, next(6).to_string());
                    } else {
                        new.remove(at);
                    }
                }
                let lines = diff(&old, &new);
                let without = |kind| -> Vec<String> {
                    lines.iter().filter(|l| l.kind != kind).map(|l| l.text.clone()).collect()
                };
                assert_eq!(without(DiffKind::Added), old);
                assert_eq!(without(DiffKind::Removed), new);
            }
        }
    }

    #[test]
    fn finds_what_is_new() {
        for (old, new, expected) in [
            ("abcd", "abcd", "...."),
            ("abcd", "abXcd", "..X.."),
            ("abcd", "aXcYd", ".X.Y."),
            ("abcd", "ad", ".."),
            ("", "ab", "ab"),
            ("abcabba", "Xcbabac", "Xcb...."),
            ("abcdef", "XabcYdefZ", "X...Y...Z"),
        ] {
            let found = new_lines(old, new);
            assert_eq!(found.matches(|c| c != '.').count(), expected.matches(|c| c != '.').count(), "{old} {new} {found}");
        }
    }

    #[test]
    fn unmarked_lines_always_come_from_the_old_text_in_order() {
        let mut seed = 7u32;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) % n
        };
        for _ in 0..500 {
            let mut text = |size| (0..size).map(|_| char::from(b'a' + next(4) as u8)).collect::<String>();
            let (old, new) = (text(12), text(14));
            let kept: Vec<char> = new_lines(&old, &new).chars().zip(new.chars())
                .filter(|(mark, _)| *mark == '.').map(|(_, c)| c).collect();
            let mut rest = old.chars();
            assert!(kept.iter().all(|c| rest.any(|o| o == *c)), "{old} {new} {kept:?}");
        }
    }

    #[test]
    fn too_many_changes_still_compare_line_by_line() {
        let old: Vec<String> = (0..5000).map(|n| n.to_string()).collect();
        let mut new = old.clone();
        (0..5000).step_by(5).for_each(|n| new[n].push('x'));
        let result = differing(&old, &new);
        assert_eq!(result.iter().filter(|c| **c).count(), 1000);
    }

    #[test]
    fn saving_turns_the_marks() {
        let mut changes = LineChanges::new(&lines("abc"));
        changes.update(&lines("aXc"), 1);
        assert_eq!(changes.of(1), LineChange::Unsaved);
        changes.mark_saved(&lines("aXc"));
        changes.update(&lines("aXcY"), 2);
        assert_eq!([1, 2, 3].map(|n| changes.of(n)), [LineChange::Saved, LineChange::None, LineChange::Unsaved]);
        // Voltar ao que era também é uma mudança, até salvar
        changes.update(&lines("abc"), 3);
        assert_eq!(changes.of(1), LineChange::Unsaved);
    }
}
