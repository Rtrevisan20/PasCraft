//! Model: as fontes instaladas que servem para o editor.

use std::path::{Path, PathBuf};

use skrifa::instance::{LocationRef, Size};
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};

#[derive(Debug, Clone, PartialEq)]
pub struct FontFile {
    pub name: String,
    pub path: PathBuf,
}

/// O nome e se todas as letras têm a mesma largura. None: não é uma fonte que a IDE sabe usar.
pub fn font_info(data: &[u8]) -> Option<(String, bool)> {
    let font = FontRef::new(data).ok()?;
    font.charmap().map('a')?;
    let text = |id| font.localized_strings(id).english_or_first().map(|s| s.to_string());
    let name = text(StringId::FULL_NAME).or_else(|| text(StringId::FAMILY_NAME))?;
    let fixed = font.metrics(Size::unscaled(), LocationRef::default()).is_monospace;
    Some((name, fixed))
}

/// As letras são mais finas do que o normal, como em Light e Thin.
pub fn is_light(data: &[u8]) -> bool {
    FontRef::new(data).is_ok_and(|font| font.attributes().weight.value() < 400.0)
}

/// Um estilo de uma família, com os nomes que o Windows usa.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub family: String,
    pub bold: bool,
    pub italic: bool,
    pub path: PathBuf,
    /// Qual delas, em um arquivo com várias.
    pub index: u32,
}

fn faces(path: &Path, data: &[u8]) -> Vec<Face> {
    let count = match skrifa::raw::FileRef::new(data) {
        Ok(skrifa::raw::FileRef::Collection(list)) => list.len(),
        Ok(skrifa::raw::FileRef::Font(_)) => 1,
        Err(_) => 0,
    };
    let face = |index| {
        let font = FontRef::from_index(data, index).ok()?;
        font.charmap().map('a')?;
        let text = |id| font.localized_strings(id).english_or_first().map(|s| s.to_string());
        let style = text(StringId::SUBFAMILY_NAME).unwrap_or_default().to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| style.contains(w));
        Some(Face {
            family: text(StringId::FAMILY_NAME)?,
            bold: has(&["bold"]),
            italic: has(&["italic", "oblique"]),
            path: path.to_owned(),
            index,
        })
    };
    (0..count).filter_map(face).collect()
}

/// Todas as que um programa pode usar. Leva um tempo.
pub fn system_fonts() -> Vec<Face> {
    let files = folders().into_iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten();
    let files = files.map(|f| f.path());
    files
        .filter(|path| ["ttf", "otf", "ttc"].iter().any(|e| has_extension(path, e)))
        .filter_map(|path| std::fs::read(&path).ok().map(|data| faces(&path, &data)))
        .flatten()
        .collect()
}

fn folders() -> Vec<PathBuf> {
    let variable = |name| std::env::var_os(name).map(PathBuf::from);
    let system = variable("SystemRoot").map(|p| p.join("Fonts"));
    let user = variable("LOCALAPPDATA").map(|p| p.join(r"Microsoft\Windows\Fonts"));
    system.into_iter().chain(user).collect()
}

/// Lê todas as fontes do Windows: leva um tempo.
pub fn code_fonts() -> Vec<FontFile> {
    let mut fonts: Vec<FontFile> = Vec::new();
    let files = folders().into_iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten();
    for path in files.map(|f| f.path()) {
        if !["ttf", "otf"].iter().any(|e| has_extension(&path, e)) {
            continue;
        }
        let info = std::fs::read(&path).ok().and_then(|data| font_info(&data));
        if let Some((name, true)) = info
            && !fonts.iter().any(|f| f.name == name)
        {
            fonts.push(FontFile { name, path });
        }
    }
    fonts.sort_by_key(|f| f.name.to_lowercase());
    fonts
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_fonts() {
        let mono = include_bytes!("../../assets/JetBrainsMono-Regular.ttf");
        let (name, fixed) = font_info(mono).unwrap();
        assert!(name.starts_with("JetBrains Mono") && fixed, "{name}");
        assert!(!is_light(mono) && !is_light(b"isto nao e uma fonte"));
        let list = faces(Path::new("mono.ttf"), mono);
        assert!(list.len() == 1 && !list[0].bold && !list[0].italic, "{list:?}");
        assert!(faces(Path::new("x.ttf"), b"isto nao e uma fonte").is_empty());
        assert_eq!(font_info(b"isto nao e uma fonte"), None);
        assert_eq!(font_info(&mono[..2000]), None);
    }
}
