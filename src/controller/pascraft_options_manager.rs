//! Controller: lê e guarda as opções.

use std::path::{Path, PathBuf};

use crate::model::pascraft_files::write_text;
use crate::model::pascraft_options::{Options, Theme};
use crate::model::pascraft_templates::{Template, import};

pub struct PasCraftOptionsManager {
    file: PathBuf,
    pub options: Options,
    /// O que está no disco.
    saved: Options,
}

impl PasCraftOptionsManager {
    /// Devolve também o que a pessoa precisa saber sobre um arquivo com defeito.
    pub fn new(config: &Path) -> (Self, Option<String>) {
        let file = config.join("options.json");
        let mut problem = None;
        let mut options = Options::default();
        if let Ok(data) = std::fs::read(&file) {
            match serde_json::from_slice::<Options>(&data) {
                Ok(read) => options = read,
                Err(error) => {
                    // Guarda o arquivo: pode haver temas que a pessoa queira recuperar
                    let copy = file.with_extension("json.invalido");
                    let _ = std::fs::rename(&file, &copy);
                    problem = Some(format!(
                        "As opções não puderam ser lidas ({error}). O arquivo foi guardado em {}.",
                        copy.display()
                    ));
                }
            }
        }
        options.fix();
        (Self { file, saved: options.clone(), options }, problem)
    }

    /// Grava só se algo mudou.
    pub fn save(&mut self) -> Result<(), String> {
        if self.options == self.saved {
            return Ok(());
        }
        // Se falhar, não tenta de novo a cada quadro
        self.saved = self.options.clone();
        let text = serde_json::to_string_pretty(&self.options).map_err(|e| e.to_string())?;
        let folder = self.file.parent().unwrap_or(Path::new(""));
        std::fs::create_dir_all(folder)
            .and_then(|()| write_text(&self.file, &text))
            .map_err(|e| format!("As opções não foram salvas: {e}"))
    }
}

/// Lê um arquivo de templates do Delphi ou do Lazarus. Os antigos não são UTF-8.
pub fn import_templates(file: &Path) -> Result<Vec<Template>, String> {
    let data = std::fs::read(file).map_err(|e| e.to_string())?;
    let text = String::from_utf8(data).unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect());
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    import(&text).map_err(|e| format!("{name}: {e}"))
}

pub fn import_theme(file: &Path) -> Result<Theme, String> {
    let data = std::fs::read(file).map_err(|e| e.to_string())?;
    serde_json::from_slice(&data).map_err(|e| format!("Este arquivo não é um tema: {e}"))
}

pub fn export_theme(file: &Path, theme: &Theme) -> Result<(), String> {
    let text = serde_json::to_string_pretty(theme).map_err(|e| e.to_string())?;
    write_text(file, &text).map_err(|e| e.to_string())
}
