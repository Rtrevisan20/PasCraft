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
        assert_eq!(font_info(b"isto nao e uma fonte"), None);
        assert_eq!(font_info(&mono[..2000]), None);
    }
}
