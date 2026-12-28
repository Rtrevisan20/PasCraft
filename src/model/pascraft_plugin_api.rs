//! Model: o que a IDE e os plugins dizem um ao outro. Uma linha em JSON por mensagem.
//!
//! A descrição para quem escreve plugins está em `plugins/LEIAME.md`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const API_VERSION: u32 = 1;

/// O arquivo `plugin.json`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub name: String,
    pub description: String,
    pub author: String,
    /// Um executável, ou um programa em Pascal que a IDE compila.
    pub program: String,
}

impl Manifest {
    pub fn load(file: &Path) -> Result<Self, String> {
        let text = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let manifest: Self = serde_json::from_slice(&text)
            .map_err(|e| format!("{} não é válido: {e}", file.display()))?;
        if manifest.name.trim().is_empty() || manifest.program.trim().is_empty() {
            return Err(format!("{} precisa de \"name\" e \"program\".", file.display()));
        }
        Ok(manifest)
    }
}

/// Da IDE para o plugin.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Event<'a> {
    Start { api: u32, project: Option<&'a Path> },
    /// A pessoa escolheu um comando do plugin. O texto é o que está na tela.
    Menu {
        id: &'a str,
        file: Option<&'a Path>,
        text: String,
        selection: String,
        line: usize,
        column: usize,
    },
    Project { file: &'a Path },
    Saved { file: &'a Path },
    Built { success: bool },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MenuItem {
    pub id: String,
    pub title: String,
}

/// Do plugin para a IDE.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
pub enum PluginRequest {
    /// Os comandos que o plugin oferece. Troca a lista anterior.
    Menu { items: Vec<MenuItem> },
    Status { text: String },
    Message {
        text: String,
        #[serde(default)]
        severity: String,
        #[serde(default)]
        file: Option<PathBuf>,
        #[serde(default)]
        line: usize,
        #[serde(default)]
        column: usize,
    },
    /// Troca o texto do arquivo, ou só a seleção, que foi no último `menu`.
    Replace {
        text: String,
        #[serde(default)]
        selection: bool,
    },
    Open {
        file: PathBuf,
        #[serde(default)]
        line: usize,
        #[serde(default)]
        column: usize,
    },
    Save,
    Compile,
    Run,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_the_documented_format() {
        let event = Event::Built { success: true };
        assert_eq!(serde_json::to_string(&event).unwrap(), r#"{"event":"built","success":true}"#);
        let read = |text: &str| serde_json::from_str::<PluginRequest>(text);
        assert_eq!(
            read(r#"{"cmd":"replace","text":"a"}"#).unwrap(),
            PluginRequest::Replace { text: "a".into(), selection: false }
        );
        assert_eq!(read(r#"{"cmd":"compile"}"#).unwrap(), PluginRequest::Compile);
        assert!(read(r#"{"cmd":"apagar"}"#).is_err());
    }
}
