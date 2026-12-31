//! Model: o que estava aberto, para continuar de onde parou.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const MAX_PROJECTS: usize = 20;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenedFile {
    pub path: PathBuf,
    /// O cursor.
    pub line: usize,
    pub byte: usize,
    /// Mostrava o formulário, e não o código.
    pub form: bool,
    /// O número e a linha de cada bookmark.
    pub bookmarks: Vec<(u8, usize)>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectState {
    /// None: arquivos abertos sem um projeto.
    pub project: Option<PathBuf>,
    pub files: Vec<OpenedFile>,
    /// Posição em `files`.
    pub active: Option<usize>,
    /// O arquivo do outro lado do editor dividido, também em `files`.
    pub split: Option<usize>,
    /// O arquivo ativo está no lado direito.
    pub active_right: bool,
    /// O arquivo e a linha, a partir de 1.
    pub breakpoints: Vec<(PathBuf, usize)>,
    pub watches: Vec<String>,
    /// As units tiradas do projeto e que podem ter ficado na pasta.
    pub removed: Vec<PathBuf>,
    /// O modo escolhido, como Release. None: o principal.
    pub mode: Option<String>,
    /// O grupo aberto com ele: o arquivo, se já foi salvo, e os projetos.
    pub group: Option<PathBuf>,
    pub group_projects: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub window: Option<WindowState>,
    /// O mais recente primeiro.
    pub projects: Vec<ProjectState>,
}

impl Session {
    /// Um arquivo com defeito só faz começar do zero.
    pub fn read(file: &Path) -> Self {
        let data = std::fs::read(file).ok();
        data.and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
    }

    /// Põe na frente o estado de um projeto, no lugar do anterior.
    pub fn remember(&mut self, state: ProjectState) {
        self.projects.retain(|p| p.project != state.project);
        self.projects.insert(0, state);
        self.projects.truncate(MAX_PROJECTS);
    }

    pub fn forget(&mut self, project: &Path) {
        self.projects.retain(|p| p.project.as_deref() != Some(project));
    }

    /// Arquivos que mudaram de nome, onde quer que apareçam.
    pub fn rename(&mut self, moved: &[(PathBuf, PathBuf)]) {
        for state in &mut self.projects {
            let files = state.files.iter_mut().map(|f| &mut f.path);
            let places = state.breakpoints.iter_mut().map(|(file, _)| file);
            let all = files.chain(places).chain(&mut state.project).chain(&mut state.group_projects);
            for path in all {
                if let Some((_, new)) = moved.iter().find(|(old, _)| old == path) {
                    path.clone_from(new);
                }
            }
        }
    }

    pub fn state_of(&self, project: &Path) -> Option<&ProjectState> {
        self.projects.iter().find(|p| p.project.as_deref() == Some(project))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_the_most_recent_first() {
        let state = |n: usize| ProjectState {
            project: Some(PathBuf::from(format!("{n}.lpi"))),
            ..Default::default()
        };
        let mut session = Session::default();
        (0..30).for_each(|n| session.remember(state(n)));
        session.remember(state(25));
        assert_eq!((session.projects.len(), &session.projects[0]), (MAX_PROJECTS, &state(25)));
        assert_eq!(session.projects.iter().filter(|p| **p == state(25)).count(), 1);
        let text = serde_json::to_string(&session).unwrap();
        assert_eq!(serde_json::from_str::<Session>(&text).unwrap(), session);
    }
}
