//! Model: mensagens do compilador.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Hint,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub severity: Severity,
    pub text: String,
    pub file: Option<PathBuf>,
    /// Contadas a partir de 1, como o FPC informa. Zero: não informada.
    pub line: usize,
    pub column: usize,
}

impl Message {
    pub fn new(severity: Severity, text: impl Into<String>) -> Self {
        Self { severity, text: text.into(), file: None, line: 0, column: 0 }
    }

    /// Lê uma linha do FPC, como `unit1.pas(6,3) Error: ...`. O resto não interessa à IDE.
    pub fn parse(line: &str, folder: &Path) -> Option<Self> {
        const PREFIXES: &[(&str, Severity)] = &[
            ("Error: ", Severity::Error),
            ("Fatal: ", Severity::Error),
            ("Warning: ", Severity::Warning),
            ("Note: ", Severity::Hint),
            ("Hint: ", Severity::Hint),
        ];
        let line = line.trim_end();
        let starts = |text: &str| PREFIXES.iter().find(|(prefix, _)| text.starts_with(prefix));
        if let Some((_, severity)) = starts(line) {
            // Avisos do próprio fpc.exe que só repetem o que já foi dito
            let noise = line.contains("reading config file") || line.contains("ppcx64.exe returned");
            return (!noise).then(|| Self::new(*severity, line));
        }
        // O nome do arquivo pode ter parênteses: vale o ") " seguido de um tipo de mensagem
        let (close, severity) = line
            .match_indices(") ")
            .find_map(|(at, _)| starts(&line[at + 2..]).map(|(_, severity)| (at, *severity)))?;
        let open = line[..close].rfind('(')?;
        let mut numbers = line[open + 1..close].split(',').map(|n| n.trim().parse::<usize>());
        let row = numbers.next()?.ok()?;
        let column = numbers.next().and_then(Result::ok).unwrap_or(0);
        Some(Self {
            severity,
            text: line[close + 2..].to_owned(),
            file: Some(folder.join(&line[..open])),
            line: row,
            column,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_fpc_lines() {
        let folder = Path::new(r"C:\p");
        let m = Message::parse("unit1.pas(6,3) Error: Identifier not found \"x\"", folder).unwrap();
        assert_eq!((m.severity, m.line, m.column), (Severity::Error, 6, 3));
        assert_eq!(m.file.unwrap(), Path::new(r"C:\p\unit1.pas"));
        let m = Message::parse(r"D:\a (b)\u.pas(9) Fatal: There were 2 errors", folder).unwrap();
        assert_eq!((m.line, m.column), (9, 0));
        assert_eq!(m.file.unwrap(), Path::new(r"D:\a (b)\u.pas"));
        assert!(Message::parse("Compiling unit1.pas", folder).is_none());
        assert!(Message::parse("Hint: Start of reading config file x", folder).is_none());
        assert!(Message::parse("Fatal: Can't find unit X", folder).is_some());
    }
}
