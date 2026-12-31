//! Model: o andamento de uma compilação, para a janela que a acompanha.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::pascraft_messages::{Message, Severity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub enum Stage {
    Compile,
    Link,
    Done,
}

/// O que o FPC está fazendo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step<File = PathBuf> {
    /// Começou um arquivo.
    File { file: File, lines: usize },
    /// Chegou a esta linha do arquivo. O FPC avisa a cada 100.
    Line(usize),
    Link,
}

impl Step<String> {
    /// Lê `Compiling unit1.pas`, `Linking demo.exe` ou `100 9.438/11.232 Kb Used`.
    pub fn parse(line: &str) -> Option<Self> {
        let line = line.trim_end();
        if let Some(file) = line.strip_prefix("Compiling ") {
            let resource = file.starts_with("resource ");
            return (!resource).then(|| Self::File { file: file.to_owned(), lines: 0 });
        }
        if line.starts_with("Linking ") {
            return Some(Self::Link);
        }
        let (number, _) = line.strip_suffix(" Kb Used")?.split_once(' ')?;
        number.parse().ok().map(Self::Line)
    }
}

pub struct CompileProgress {
    /// O nome e o arquivo do projeto.
    pub project: String,
    pub path: PathBuf,
    /// Compila também o que não mudou.
    pub all: bool,
    pub stage: Stage,
    pub file: Option<PathBuf>,
    pub line: usize,
    /// As linhas de todos os arquivos até agora.
    pub total: usize,
    pub errors: usize,
    pub warnings: usize,
    pub hints: usize,
    started: Instant,
    /// Quando acabou, e se deu certo.
    pub finished: Option<(Instant, bool)>,
}

impl CompileProgress {
    pub fn new(project: String, path: PathBuf, all: bool) -> Self {
        Self {
            project,
            path,
            all,
            stage: Stage::Compile,
            file: None,
            line: 0,
            total: 0,
            errors: 0,
            warnings: 0,
            hints: 0,
            started: Instant::now(),
            finished: None,
        }
    }

    pub fn step(&mut self, step: Step) {
        match step {
            Step::File { file, lines } => {
                self.file = Some(file);
                self.line = 0;
                self.total += lines;
            }
            Step::Line(line) => self.line = line,
            Step::Link => self.stage = Stage::Link,
        }
    }

    pub fn count(&mut self, message: &Message) {
        // As duas que fecham a lista só repetem que houve erros
        let summary = ["Fatal: There were ", "Fatal: Compilation aborted"];
        match message.severity {
            Severity::Error if summary.iter().any(|s| message.text.starts_with(s)) => {}
            Severity::Error => self.errors += 1,
            Severity::Warning => self.warnings += 1,
            Severity::Hint => self.hints += 1,
            Severity::Info => {}
        }
    }

    pub fn finish(&mut self, success: bool) {
        if success {
            self.stage = Stage::Done;
        }
        self.finished = Some((Instant::now(), success));
    }

    pub fn elapsed(&self) -> Duration {
        self.finished.map_or_else(Instant::now, |(end, _)| end) - self.started
    }

    pub fn title(&self) -> &'static str {
        match (self.finished, self.all) {
            (None, false) => "Compilando",
            (None, true) => "Compilando tudo",
            (Some((_, true)), _) => "Compilação concluída",
            (Some((_, false)), _) => "A compilação falhou",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_compiler_is_doing() {
        let file = |file: &str| Some(Step::File { file: file.to_owned(), lines: 0 });
        assert_eq!(Step::parse("Compiling unit1.pas\r\n"), file("unit1.pas"));
        assert_eq!(Step::parse(r"Compiling D:\a b\u.pas"), file(r"D:\a b\u.pas"));
        assert_eq!(Step::parse("Compiling resource out\\demo.or"), None);
        assert_eq!(Step::parse("Linking demo.exe"), Some(Step::Link));
        assert_eq!(Step::parse("15100 270.669/273.568 Kb Used"), Some(Step::Line(15100)));
        assert_eq!(Step::parse("11 lines compiled, 0.0 sec, 32400 bytes code"), None);
    }

    #[test]
    fn counts_each_problem_once() {
        let mut progress = CompileProgress::new("demo".into(), PathBuf::new(), false);
        for (severity, text) in [
            (Severity::Error, "Error: Identifier not found \"x\""),
            (Severity::Error, "Fatal: There were 1 errors compiling module, stopping"),
            (Severity::Error, "Fatal: Compilation aborted"),
            (Severity::Warning, "Warning: x"),
            (Severity::Hint, "Note: y"),
            (Severity::Hint, "Hint: z"),
        ] {
            progress.count(&Message::new(severity, text));
        }
        assert_eq!((progress.errors, progress.warnings, progress.hints), (1, 1, 2));
    }
}
