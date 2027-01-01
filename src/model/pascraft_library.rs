//! Model: acha e lê os fontes das units do projeto, dos pacotes e do FPC. Só leitura.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use super::pascraft_files::read_text;
use super::pascraft_lexer::{Place, Source, TokenKind, read};
use super::pascraft_parser::{Unit, parse};
use super::pascraft_text::Pos;

/// Pastas do FPC que valem para o Windows de 64 bits, na ordem em que ele procura.
const RTL: &[&str] = &[
    "win64", "win", "win/wininc", "objpas", "objpas/sysutils", "objpas/classes", "inc", "x86_64",
];
/// As do Linux, que a RTL dele usa no lugar das três primeiras.
const RTL_LINUX: &[&str] = &["linux", "unix"];
/// Pastas de outros sistemas, e as que não são código para usar.
const IGNORED: &[&str] = &[
    "aix", "amicommon", "amiga", "android", "arm", "aros", "atari", "beos", "bsd", "darwin",
    "dragonfly", "embedded", "emx", "examples", "freebsd", "gba", "go32v2", "haiku", "i386",
    "i8086", "java", "jvm", "linux", "m68k", "macos", "mips", "morphos", "msdos", "nativent",
    "nds", "netbsd", "netware", "netwlibc", "openbsd", "os2", "palmos", "powerpc", "powerpc64",
    "qnx", "solaris", "sparc", "symbian", "tests", "unix", "wii", "win16", "win32", "wince",
];

/// Um arquivo aberto na IDE vale mais do que o do disco.
#[derive(Debug, Clone)]
pub struct Overlay {
    pub path: PathBuf,
    pub revision: u64,
    pub text: Arc<str>,
}

#[derive(Clone, PartialEq)]
enum Version {
    Disk(SystemTime),
    /// O texto, e não a revisão: um arquivo reaberto começa a contar de novo.
    Open(Arc<str>),
}

#[derive(Default)]
pub struct Library {
    /// Nome em minúsculas e arquivo.
    units: HashMap<String, PathBuf>,
    fpc_source: PathBuf,
    includes: HashMap<String, PathBuf>,
    /// As do projeto e dos pacotes, onde arquivos aparecem e somem.
    folders: Vec<PathBuf>,
    defines: Vec<String>,
    read: HashMap<PathBuf, (Version, u64, Arc<Unit>)>,
    overlays: Vec<Overlay>,
    /// Muda a cada pergunta, para conferir cada arquivo uma vez só.
    round: u64,
    /// A última pergunta em que as pastas foram lidas de novo.
    refreshed: u64,
    names: Option<Vec<String>>,
}

impl Library {
    /// `folders`: as do projeto e dos pacotes, que têm prioridade sobre o FPC.
    pub fn new(folders: &[PathBuf], fpc_source: &Path, defines: Vec<String>) -> Self {
        let mut library = Self {
            defines,
            folders: folders.to_vec(),
            fpc_source: fpc_source.to_owned(),
            ..Default::default()
        };
        for folder in folders {
            library.add_folder(folder);
        }
        let is_32 = library.defines.iter().any(|d| d == "cpui386");
        let is_linux = library.defines.iter().any(|d| d == "linux");
        for folder in RTL_LINUX.iter().filter(|_| is_linux) {
            library.add_folder(&fpc_source.join("rtl").join(folder));
        }
        for folder in RTL.iter().skip(if is_linux { 3 } else { 0 }) {
            let folder = match *folder {
                "win64" if is_32 => "win32",
                "x86_64" if is_32 => "i386",
                folder => folder,
            };
            library.add_folder(&fpc_source.join("rtl").join(folder));
        }
        let mut packages: Vec<PathBuf> = std::fs::read_dir(fpc_source.join("packages"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join("src"))
            .collect();
        packages.sort();
        for package in packages {
            library.add_tree(&package, 0);
        }
        library
    }

    fn add_tree(&mut self, folder: &Path, depth: usize) {
        for sub in self.add_folder(folder) {
            let name = sub.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            if depth < 4 && !IGNORED.contains(&name.as_str()) {
                self.add_tree(&sub, depth + 1);
            }
        }
    }

    /// Devolve as subpastas.
    fn add_folder(&mut self, folder: &Path) -> Vec<PathBuf> {
        let mut folders = Vec::new();
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(path);
                continue;
            }
            let lower = |part: Option<&std::ffi::OsStr>| {
                part.unwrap_or_default().to_string_lossy().to_lowercase()
            };
            match lower(path.extension()).as_str() {
                "pas" | "pp" => {
                    self.units.entry(lower(path.file_stem())).or_insert(path);
                }
                "inc" => {
                    self.includes.entry(lower(path.file_name())).or_insert(path);
                }
                _ => {}
            }
        }
        folders.sort();
        folders
    }

    /// Começa uma pergunta nova, com os arquivos abertos neste momento.
    pub fn start(&mut self, overlays: Vec<Overlay>) {
        self.round += 1;
        self.overlays = overlays;
        self.add_overlays();
    }

    fn add_overlays(&mut self) {
        for overlay in &self.overlays {
            // Um arquivo novo do projeto pode não estar no disco quando o índice foi feito
            let stem = overlay.path.file_stem().unwrap_or_default().to_string_lossy();
            self.units.entry(stem.to_lowercase()).or_insert_with(|| overlay.path.clone());
        }
    }

    /// Uma unit pode ter sido criada, renomeada ou apagada depois que o índice foi feito.
    fn refresh(&mut self) -> bool {
        if self.refreshed == self.round {
            return false;
        }
        self.refreshed = self.round;
        let (folders, before) = (self.folders.clone(), self.units.len());
        self.units.retain(|_, path| !folders.iter().any(|f| path.parent() == Some(f)));
        for folder in &folders {
            self.add_folder(folder);
        }
        self.add_overlays();
        if self.units.len() != before {
            self.names = None;
        }
        true
    }

    /// O arquivo de cada unit.
    pub fn sources(&self) -> impl Iterator<Item = &PathBuf> {
        self.units.values()
    }

    pub fn fpc_source(&self) -> &Path {
        &self.fpc_source
    }

    pub fn defines(&self) -> &[String] {
        &self.defines
    }

    pub fn path(&self, unit: &str) -> Option<&PathBuf> {
        self.units.get(&unit.to_lowercase())
    }

    /// O texto de um arquivo, como está na IDE ou no disco.
    pub fn text(&self, path: &Path) -> Option<Arc<str>> {
        let overlay = self.overlays.iter().find(|o| o.path == path);
        overlay.map(|o| o.text.clone()).or_else(|| Some(read_text(path).ok()?.into()))
    }

    /// O que a unit mostra para as outras.
    pub fn unit(&mut self, name: &str) -> Option<Arc<Unit>> {
        let found = self.read_unit(name);
        if found.is_none() && self.refresh() {
            return self.read_unit(name);
        }
        found
    }

    fn read_unit(&mut self, name: &str) -> Option<Arc<Unit>> {
        let path = self.path(name)?.clone();
        if let Some((_, round, unit)) = self.read.get(&path)
            && *round == self.round
        {
            return Some(unit.clone());
        }
        let overlay = self.overlays.iter().find(|o| o.path == path).cloned();
        let version = match &overlay {
            Some(overlay) => Version::Open(overlay.text.clone()),
            None => Version::Disk(std::fs::metadata(&path).and_then(|m| m.modified()).ok()?),
        };
        if let Some((old, round, unit)) = self.read.get_mut(&path)
            && *old == version
        {
            *round = self.round;
            return Some(unit.clone());
        }
        let text = match overlay {
            Some(overlay) => overlay.text,
            None => read_text(&path).ok()?.into(),
        };
        let unit = Arc::new(self.parse(&path, &text, true).0);
        self.read.insert(path, (version, self.round, unit.clone()));
        Some(unit)
    }

    pub fn parse(
        &self,
        path: &Path,
        text: &str,
        interface_only: bool,
    ) -> (Unit, Vec<super::pascraft_lexer::Token>) {
        parse(self.source(path, text, interface_only))
    }

    /// Os trechos que um `{$IFDEF}` deixa fora do programa.
    pub fn inactive(&self, path: &Path, text: &str) -> Vec<(Pos, Pos)> {
        let pos = |place: Place| Pos::new(place.line, place.byte);
        let parts = self.source(path, text, false).inactive.into_iter();
        parts.map(|(from, to)| (pos(from), pos(to))).collect()
    }

    fn source(&self, path: &Path, text: &str, interface_only: bool) -> Source {
        let mut find = |name: &str, from: &Path| {
            let name = name.replace('\\', "/");
            let folder = from.parent().unwrap_or(Path::new(""));
            let file = name.rsplit('/').next().unwrap_or(&name).to_lowercase();
            let names = [name.clone(), format!("{name}.inc"), format!("{name}.pp")];
            let near = names.iter().map(|n| folder.join(n)).find(|p| p.is_file());
            let path = near.or_else(|| {
                self.includes.get(&file).or(self.includes.get(&format!("{file}.inc"))).cloned()
            })?;
            let text = read_text(&path).ok()?;
            Some((path, text))
        };
        read(path, text, &self.defines, interface_only, &mut find)
    }

    /// Os nomes das units, como cada uma se declara. Abre os arquivos só na primeira vez.
    pub fn unit_names(&mut self) -> &[String] {
        let units = &self.units;
        self.names.get_or_insert_with(|| {
            let mut names: Vec<String> =
                units.iter().filter_map(|(stem, path)| declared_name(stem, path)).collect();
            names.sort_by_key(|n| n.to_lowercase());
            names
        })
    }
}

fn declared_name(stem: &str, path: &Path) -> Option<String> {
    use std::io::Read;
    let mut head = Vec::new();
    std::fs::File::open(path).ok()?.take(6000).read_to_end(&mut head).ok()?;
    let head = String::from_utf8_lossy(&head);
    let source = read(path, &head, &[], true, &mut |_, _| None);
    let at = source.tokens.iter().position(|t| t.is("unit"));
    let Some(at) = at else {
        // Um programa ou um pedaço de unit não entra em uses; um cabeçalho longo demais, sim
        return source.tokens.is_empty().then(|| stem.to_owned());
    };
    let mut name = String::new();
    for token in source.tokens[at + 1..].iter().take_while(|t| t.kind == TokenKind::Word || t.is(".")) {
        name.push_str(&token.text);
    }
    name.eq_ignore_ascii_case(stem).then_some(name)
}
