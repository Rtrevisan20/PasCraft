//! Model: os nomes que cada unit oferece, para achar a unit que falta no `uses`.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::pascraft_parser::{SymbolKind, Unit};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    Project,
    /// Dos pacotes e das pastas de busca.
    Library,
    Fpc,
}

impl Origin {
    pub fn title(self) -> &'static str {
        match self {
            Self::Project => "projeto",
            Self::Library => "pacote",
            Self::Fpc => "FPC",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameKind {
    Type,
    Unit,
    Routine,
    Const,
    Var,
}

impl NameKind {
    const LETTERS: [(Self, char); 5] =
        [(Self::Type, 'T'), (Self::Unit, 'U'), (Self::Routine, 'R'), (Self::Const, 'C'), (Self::Var, 'V')];

    fn letter(self) -> char {
        Self::LETTERS.iter().find(|(kind, _)| *kind == self).map_or('V', |(_, letter)| *letter)
    }

    fn of_letter(letter: char) -> Option<Self> {
        Self::LETTERS.iter().find(|(_, l)| *l == letter).map(|(kind, _)| *kind)
    }

    fn of(kind: SymbolKind) -> Option<Self> {
        match kind {
            SymbolKind::Type => Some(Self::Type),
            SymbolKind::Const => Some(Self::Const),
            SymbolKind::Var => Some(Self::Var),
            kind if kind.is_routine() => Some(Self::Routine),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Type => "tipo",
            Self::Unit => "unit",
            Self::Routine => "rotina",
            Self::Const => "constante",
            Self::Var => "variável",
        }
    }
}

/// O que muda quando o arquivo muda: a data e o tamanho.
pub type Stamp = (u64, u64);

/// Uma unit lida, do jeito que vai para o disco.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitNames {
    pub path: PathBuf,
    pub stamp: Stamp,
    pub name: String,
    uses: Vec<String>,
    /// Um nome por linha, com a letra do tipo antes.
    names: String,
}

impl UnitNames {
    /// Um programa ou um pedaço de unit não entra em `uses`: fica sem nome.
    pub fn new(path: &Path, stamp: Stamp, unit: &Unit) -> Self {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let mut result =
            Self { path: path.to_owned(), stamp, name: String::new(), uses: Vec::new(), names: String::new() };
        if !unit.name.eq_ignore_ascii_case(&stem) {
            return result;
        }
        result.name.clone_from(&unit.name);
        result.uses = unit.uses.iter().map(|u| u.to_lowercase()).collect();
        let mut seen = HashSet::new();
        for symbol in &unit.symbols {
            let Some(kind) = NameKind::of(symbol.kind) else { continue };
            // Cada variação de uma rotina com overload é um símbolo
            if !symbol.name.is_empty() && seen.insert((symbol.name.to_lowercase(), kind.letter())) {
                result.names.push(kind.letter());
                result.names.push_str(&symbol.name);
                result.names.push('\n');
            }
        }
        result
    }
}

const HEADER: &str = "PasCraft units 1";

/// `key`: o que muda o resultado da leitura, como os símbolos de `{$IFDEF}`.
pub fn write_cache<'a>(key: &str, units: impl Iterator<Item = &'a Arc<UnitNames>>) -> String {
    let mut text = format!("{HEADER}\t{key}\n");
    for unit in units {
        let (path, (time, size)) = (unit.path.to_string_lossy(), unit.stamp);
        text.push_str(&format!("@{path}\t{time}\t{size}\t{}\t{}\n", unit.name, unit.uses.join(",")));
        text.push_str(&unit.names);
    }
    // Um arquivo cortado no meio não vale
    text.push_str("@\n");
    text
}

/// Vazio se o arquivo é de outra versão, de outra configuração, ou está com defeito.
pub fn read_cache(key: &str, text: &str) -> HashMap<PathBuf, Arc<UnitNames>> {
    let mut units = HashMap::new();
    let body = text.strip_prefix(&format!("{HEADER}\t{key}\n")).and_then(|t| t.strip_suffix("@\n"));
    for part in body.unwrap_or("").strip_prefix('@').unwrap_or("").split("\n@") {
        let (head, names) = part.split_once('\n').unwrap_or((part, ""));
        let fields: Vec<&str> = head.split('\t').collect();
        let [path, time, size, name, uses] = fields[..] else { continue };
        let Some(stamp) = time.parse().ok().zip(size.parse().ok()) else { continue };
        let mut names = names.to_owned();
        if !names.is_empty() && !names.ends_with('\n') {
            names.push('\n');
        }
        let uses = uses.split(',').filter(|u| !u.is_empty()).map(str::to_owned).collect();
        let unit = UnitNames { path: path.into(), stamp, name: name.to_owned(), uses, names };
        units.insert(unit.path.clone(), Arc::new(unit));
    }
    units
}

struct IndexedUnit {
    name: String,
    lower: String,
    path: PathBuf,
    origin: Origin,
    /// Quantas outras a usam. A mais usada é quase sempre a que se quer.
    popularity: u32,
}

struct Entry {
    start: u32,
    kind: NameKind,
    unit: u32,
}

/// Todos os nomes em um texto só: procurar nele é mais rápido do que em uma lista.
#[derive(Default)]
pub struct UnitIndex {
    text: String,
    /// O mesmo, em minúsculas e com as mesmas posições.
    lower: String,
    entries: Vec<Entry>,
    units: Vec<IndexedUnit>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub name: String,
    pub kind: NameKind,
    pub unit: String,
    pub path: PathBuf,
    pub origin: Origin,
}

impl UnitIndex {
    pub fn new<'a>(units: impl Iterator<Item = (&'a Arc<UnitNames>, Origin)>) -> Self {
        let mut index = Self::default();
        let mut used: HashMap<&str, u32> = HashMap::new();
        let mut list: Vec<_> = units.filter(|(unit, _)| !unit.name.is_empty()).collect();
        list.sort_by(|a, b| a.0.path.cmp(&b.0.path));
        for (unit, _) in &list {
            for name in &unit.uses {
                *used.entry(name).or_default() += 1;
            }
        }
        for (unit, origin) in &list {
            let lower = unit.name.to_lowercase();
            let popularity = used.get(lower.as_str()).copied().unwrap_or(0);
            let number = index.units.len() as u32;
            index.add(&unit.name, NameKind::Unit, number);
            for line in unit.names.lines() {
                let mut chars = line.chars();
                if let Some(kind) = chars.next().and_then(NameKind::of_letter) {
                    index.add(chars.as_str(), kind, number);
                }
            }
            let (name, path) = (unit.name.clone(), unit.path.clone());
            index.units.push(IndexedUnit { name, lower, path, origin: *origin, popularity });
        }
        index.lower = index.text.to_ascii_lowercase();
        index
    }

    fn add(&mut self, name: &str, kind: NameKind, unit: u32) {
        self.entries.push(Entry { start: self.text.len() as u32, kind, unit });
        self.text.push_str(name);
        self.text.push('\n');
    }

    pub fn units(&self) -> usize {
        self.units.len()
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    fn range(&self, entry: usize) -> std::ops::Range<usize> {
        let end = self.entries.get(entry + 1).map_or(self.text.len(), |e| e.start as usize);
        self.entries[entry].start as usize..end - 1
    }

    /// Os mais prováveis primeiro. Várias palavras: todas têm de aparecer, no nome ou na unit.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Found> {
        let query = query.to_ascii_lowercase();
        let mut words = query.split_whitespace();
        let Some(first) = words.next() else { return Vec::new() };
        let others: Vec<&str> = words.collect();
        let mut found = Vec::new();
        let mut last = usize::MAX;
        for (at, _) in self.lower.match_indices(first) {
            let number = self.entries.partition_point(|e| e.start as usize <= at) - 1;
            if number == last {
                continue;
            }
            last = number;
            let (entry, range) = (&self.entries[number], self.range(number));
            let unit = &self.units[entry.unit as usize];
            let lower = &self.lower[range.clone()];
            if !others.iter().all(|w| lower.contains(w) || unit.lower.contains(w)) {
                continue;
            }
            let fit = fit(&self.text[range.clone()], at - range.start, first.len());
            let key = (fit, unit.origin != Origin::Project, entry.kind, Reverse(unit.popularity), range.len());
            found.push((key, number));
        }
        if found.len() > limit {
            found.select_nth_unstable(limit);
            found.truncate(limit);
        }
        found.sort_unstable();
        let result = |(_, number): (_, usize)| {
            let entry = &self.entries[number];
            let unit = &self.units[entry.unit as usize];
            Found {
                name: self.text[self.range(number)].to_owned(),
                kind: entry.kind,
                unit: unit.name.clone(),
                path: unit.path.clone(),
                origin: unit.origin,
            }
        };
        found.into_iter().map(result).collect()
    }
}

/// O quanto o nome combina com o que foi escrito: 0 é o próprio nome.
fn fit(name: &str, at: usize, length: usize) -> u8 {
    let bytes = name.as_bytes();
    let whole = at + length == bytes.len();
    // Quem procura "button" quer TButton
    let prefix = at == 1 && matches!(bytes[0], b'T' | b'E' | b'I' | b'P') && bytes[1].is_ascii_uppercase();
    let word = at > 0
        && (bytes[at - 1] == b'_' || bytes[at - 1] == b'.' || bytes[at].is_ascii_uppercase() && bytes[at - 1].is_ascii_lowercase());
    match (at, prefix, whole) {
        (0, _, true) => 0,
        (_, true, true) => 1,
        (0, _, _) => 2,
        (_, true, _) => 3,
        _ if word => 4,
        _ => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(name: &str, uses: &[&str], names: &[&str]) -> Arc<UnitNames> {
        Arc::new(UnitNames {
            path: format!("C:/fontes/{name}.pas").into(),
            stamp: (7, 9),
            name: name.into(),
            uses: uses.iter().map(|u| (*u).to_owned()).collect(),
            names: names.iter().map(|n| format!("{n}\n")).collect(),
        })
    }

    fn index(units: &[(Arc<UnitNames>, Origin)]) -> UnitIndex {
        UnitIndex::new(units.iter().map(|(u, o)| (u, *o)))
    }

    #[test]
    fn the_likely_ones_come_first() {
        let index = index(&[
            (unit("Outra", &["classes"], &["TStringList", "RStringListar", "CMyStringList"]), Origin::Fpc),
            (unit("Classes", &[], &["TTStringList", "TTStrings", "TTStringListSort"]), Origin::Fpc),
            (unit("fgl", &["classes"], &["TTStringList"]), Origin::Fpc),
            (unit("Unit1", &["classes"], &["TTMeuStringList"]), Origin::Project),
        ]);
        let names = |query: &str| -> Vec<String> {
            index.search(query, 50).iter().map(|f| format!("{}.{}", f.unit, f.name)).collect()
        };
        assert_eq!(names("tstringlist")[..2], ["Classes.TStringList", "fgl.TStringList"], "a mais usada antes");
        assert_eq!(names("StringList")[0], "Outra.StringList");
        assert_eq!(names("stringlist")[1], "Classes.TStringList");
        assert_eq!(names("tstringlist fgl"), ["fgl.TStringList"]);
        assert_eq!(names("class"), ["Classes.Classes"]);
        assert!(names("stringlist").contains(&"Unit1.TMeuStringList".to_owned()));
        assert!(names("nadaassim").is_empty() && names("  ").is_empty());
        assert_eq!(index.search("s", 2).len(), 2);
    }

    #[test]
    fn the_cache_brings_back_the_same() {
        let units = [unit("Classes", &["sysutils", "types"], &["TTList", "RMax"]), unit("Vazia", &[], &[])];
        let text = write_cache("win64", units.iter());
        let read = read_cache("win64", &text);
        assert_eq!(read.len(), 2);
        for unit in &units {
            assert_eq!(&read[&unit.path], unit);
        }
        assert!(read_cache("win32", &text).is_empty());
        assert!(read_cache("win64", &text[..text.len() - 5]).is_empty(), "cortado no meio");
        assert!(read_cache("win64", "lixo").is_empty());
    }
}
