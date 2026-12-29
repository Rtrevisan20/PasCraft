//! Controller: as versões gravadas de cada arquivo, para comparar e voltar atrás.
//! Ficam junto das opções da pessoa, e não na pasta do projeto.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::model::pascraft_files::read_text;
use crate::model::pascraft_project_list::path_key;

/// As mais antigas dão lugar às novas.
const MAX_VERSIONS: usize = 60;
/// Um arquivo gerado enorme não é código que alguém escreve.
const MAX_SIZE: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Version {
    /// Milissegundos desde 1970.
    #[serde(skip)]
    pub time: u64,
    pub code: String,
    /// O .lfm, se a unit tem formulário.
    pub form: Option<String>,
}

pub struct PasCraftVersions {
    folder: PathBuf,
    /// Muda quando alguma versão entra.
    pub revision: u64,
}

fn now() -> u64 {
    millis(SystemTime::now())
}

fn millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

fn plain(text: String) -> String {
    text.replace("\r\n", "\n")
}

impl PasCraftVersions {
    pub fn new(config: &Path) -> Self {
        Self { folder: config.join("history"), revision: 0 }
    }

    /// Uma pasta por arquivo. O nome não pode mudar de uma versão do Rust para outra: FNV-1a.
    fn folder_of(&self, path: &Path) -> PathBuf {
        let hash = path_key(path).bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        let name = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
        self.folder.join(format!("{name}-{hash:016x}"))
    }

    /// Os arquivos das versões, da mais nova para a mais antiga.
    fn files(&self, path: &Path) -> Vec<(u64, PathBuf)> {
        let entries = fs::read_dir(self.folder_of(path)).into_iter().flatten().flatten();
        let mut files: Vec<(u64, PathBuf)> = entries
            .filter_map(|e| Some((e.path().file_stem()?.to_str()?.parse().ok()?, e.path())))
            .collect();
        files.sort_by_key(|file| std::cmp::Reverse(file.0));
        files
    }

    fn read((time, file): &(u64, PathBuf)) -> Option<Version> {
        let version: Version = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        Some(Version { time: *time, ..version })
    }

    pub fn list(&self, path: &Path) -> Vec<Version> {
        self.files(path).iter().filter_map(Self::read).collect()
    }

    /// Guarda o que está no disco agora, se ainda não estiver guardado.
    pub fn record(&mut self, path: &Path) {
        let Ok(data) = path.metadata() else { return };
        if data.len() > MAX_SIZE {
            return;
        }
        let Ok(code) = read_text(path) else { return };
        let unit = path.extension().is_some_and(|e| {
            e.eq_ignore_ascii_case("pas") || e.eq_ignore_ascii_case("pp")
        });
        let form = unit.then(|| read_text(&path.with_extension("lfm")).ok()).flatten();
        self.add(path, code, form, data.modified().map_or_else(|_| now(), millis));
    }

    /// Guarda um texto que ainda não foi para o disco.
    pub fn keep(&mut self, path: &Path, code: String, form: Option<String>) {
        self.add(path, code, form, now());
    }

    fn add(&mut self, path: &Path, code: String, form: Option<String>, time: u64) {
        let (code, form) = (plain(code), form.map(plain));
        let files = self.files(path);
        let last = files.first().and_then(Self::read);
        if last.as_ref().is_some_and(|last| last.code == code && last.form == form) {
            return;
        }
        // Um arquivo trazido de outro lugar pode ter uma data antiga, mas chegou agora
        let time = files.first().map_or(time, |(last, _)| time.max(last + 1));
        let folder = self.folder_of(path);
        let Ok(text) = serde_json::to_vec(&Version { time, code, form }) else { return };
        // O histórico é uma ajuda: não conseguir guardar não pode impedir de salvar
        if fs::create_dir_all(&folder).is_err()
            || fs::write(folder.join(format!("{time}.json")), text).is_err()
        {
            return;
        }
        for (_, old) in files.iter().skip(MAX_VERSIONS - 1) {
            let _ = fs::remove_file(old);
        }
        self.revision += 1;
    }

    /// O arquivo mudou de nome, e leva as versões junto.
    pub fn rename(&mut self, old: &Path, new: &Path) {
        let (from, to) = (self.folder_of(old), self.folder_of(new));
        if from == to || !from.is_dir() {
            return;
        }
        if fs::create_dir_all(&to).is_ok() {
            for (_, file) in self.files(old) {
                let _ = fs::rename(&file, to.join(file.file_name().unwrap_or_default()));
            }
            // Só sai se ficou vazia
            let _ = fs::remove_dir(&from);
        }
        self.revision += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_was_saved() {
        let dir = std::env::temp_dir().join(format!("pascraft versões {}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut versions = PasCraftVersions::new(&dir);
        let unit = dir.join("Unit1.pas");
        versions.record(&unit);
        assert!(versions.list(&unit).is_empty(), "sem arquivo não há o que guardar");
        for text in ["um\r\n", "um\n", "dois\n"] {
            fs::write(&unit, text).unwrap();
            versions.record(&unit);
        }
        fs::write(unit.with_extension("lfm"), "object F: TF\nend\n").unwrap();
        versions.record(&unit);
        let list = versions.list(&unit.with_file_name("UNIT1.PAS"));
        let codes: Vec<_> = list.iter().map(|v| (v.code.as_str(), v.form.is_some())).collect();
        assert_eq!(codes, [("dois\n", true), ("dois\n", false), ("um\n", false)]);
        assert!(list.windows(2).all(|w| w[0].time > w[1].time));

        let new = dir.join("clientes.pas");
        versions.rename(&unit, &new);
        assert_eq!((versions.list(&unit).len(), versions.list(&new).len()), (0, 3));
        for n in 0..MAX_VERSIONS + 5 {
            versions.keep(&new, n.to_string(), None);
        }
        let list = versions.list(&new);
        assert_eq!((list.len(), list[0].code.as_str()), (MAX_VERSIONS, "64"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
