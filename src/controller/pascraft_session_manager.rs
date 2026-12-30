//! Controller: guarda e devolve o que estava aberto.

use std::path::{Path, PathBuf};

use crate::model::pascraft_files::write_text;
use crate::model::pascraft_session::{ProjectState, Session, WindowState};

fn session_file(config: &Path) -> PathBuf {
    config.join("session.json")
}

/// O tamanho da janela, antes de ela existir.
pub fn last_window(config: &Path) -> Option<WindowState> {
    Session::read(&session_file(config)).window
}

pub struct PasCraftSessionManager {
    file: PathBuf,
    /// Só a janela da IDE guarda a sessão. Falso até `start`.
    started: bool,
    session: Session,
    /// O último estado gravado.
    saved: Option<(ProjectState, Option<WindowState>)>,
    pub window: Option<WindowState>,
}

impl PasCraftSessionManager {
    pub fn new(config: &Path) -> Self {
        let file = session_file(config);
        Self { file, started: false, session: Session::default(), saved: None, window: None }
    }

    pub fn start(&mut self) {
        self.started = true;
        self.session = Session::read(&self.file);
        self.window = self.session.window;
    }

    pub fn started(&self) -> bool {
        self.started
    }

    /// O que estava aberto por último.
    pub fn last(&self) -> Option<ProjectState> {
        self.session.projects.first().cloned()
    }

    pub fn state_of(&self, project: &Path) -> Option<ProjectState> {
        self.session.state_of(project).cloned()
    }

    /// Projetos recentes, sem os que foram apagados do disco.
    pub fn recent(&self) -> Vec<PathBuf> {
        let projects = self.session.projects.iter().filter_map(|p| p.project.clone());
        projects.filter(|p| p.is_file()).take(10).collect()
    }

    /// Os grupos em que eles foram abertos.
    pub fn recent_groups(&self) -> Vec<PathBuf> {
        let mut groups: Vec<PathBuf> = Vec::new();
        for group in self.session.projects.iter().filter_map(|p| p.group.as_ref()).filter(|g| g.is_file()) {
            if !groups.contains(group) {
                groups.push(group.clone());
            }
        }
        groups
    }

    /// Qual destes foi aberto por último.
    pub fn latest_of(&self, projects: &[PathBuf]) -> Option<PathBuf> {
        let mut recent = self.session.projects.iter().filter_map(|p| p.project.as_ref());
        recent.find(|p| projects.contains(p) && p.is_file()).cloned()
    }

    /// Tira um projeto da lista dos recentes.
    pub fn forget(&mut self, project: &Path) -> Result<(), String> {
        self.session = Session::read(&self.file);
        self.session.forget(project);
        self.write()
    }

    /// Leva o que estava aberto para os nomes novos dos arquivos.
    pub fn rename(&mut self, moved: &[(PathBuf, PathBuf)]) -> Result<(), String> {
        if !self.started {
            return Ok(());
        }
        self.session = Session::read(&self.file);
        self.session.rename(moved);
        self.saved = None;
        self.write()
    }

    fn write(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.session).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(self.file.parent().unwrap_or(Path::new("")))
            .and_then(|()| write_text(&self.file, &text))
            .map_err(|e| format!("A lista do que está aberto não foi salva: {e}"))
    }

    /// Grava só se algo mudou.
    pub fn save(&mut self, state: ProjectState) -> Result<(), String> {
        let now = (state, self.window);
        if !self.started || self.saved.as_ref() == Some(&now) {
            return Ok(());
        }
        // Outra janela da IDE pode ter gravado os projetos dela
        self.session = Session::read(&self.file);
        self.session.remember(now.0.clone());
        self.session.window = self.window;
        self.saved = Some(now);
        self.write()
    }
}
