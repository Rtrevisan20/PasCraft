//! Model: leitura e gravação de arquivos.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::pascraft_highlight::KEYWORDS;

pub fn read_text(path: &Path) -> io::Result<String> {
    let bytes = fs::read(path)?;
    // Trocar bytes inválidos em silêncio estragaria o arquivo ao salvar
    String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "o arquivo não está em UTF-8"))
}

/// Grava ao lado e troca no fim: uma falha no meio não deixa o arquivo pela metade.
pub fn write_text(path: &Path, text: &str) -> io::Result<()> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".pascraft-tmp");
    let result = fs::File::create(&temp)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Mantém o fim de linha que o arquivo já usa. Um arquivo novo sai com CRLF.
pub fn write_lfm(path: &Path, lfm: &str) -> io::Result<()> {
    let unix = fs::read(path).is_ok_and(|old| old.contains(&b'\n') && !old.contains(&b'\r'));
    let text = lfm.replace("\r\n", "\n");
    write_text(path, &if unix { text } else { text.replace('\n', "\r\n") })
}

pub fn is_pascal_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Serve para um nome criado aqui: as palavras da linguagem, como "begin", não servem.
pub fn is_free_name(name: &str) -> bool {
    is_pascal_identifier(name)
        && !KEYWORDS.iter().any(|word| word.eq_ignore_ascii_case(name))
}

/// Grava vários arquivos. Se um falhar, os anteriores voltam a ser como eram.
pub fn write_all(files: &[(PathBuf, String)]) -> Result<(), String> {
    let mut done: Vec<(&Path, Vec<u8>)> = Vec::new();
    for (path, text) in files {
        let result = fs::read(path).and_then(|old| write_text(path, text).map(|()| old));
        match result {
            Ok(old) => done.push((path, old)),
            Err(error) => {
                for (path, old) in done {
                    let _ = fs::write(path, old);
                }
                return Err(format!("Não foi possível gravar {}: {error}", path.display()));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_line_endings() {
        let path = std::env::temp_dir().join(format!("pascraft-eol-{}.lfm", std::process::id()));
        write_lfm(&path, "a\r\nb\r\n").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"a\r\nb\r\n");
        fs::write(&path, "x\n").unwrap();
        write_lfm(&path, "a\r\nb\r\n").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"a\nb\n");
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn validates_unit_names() {
        assert!(is_pascal_identifier("Unit1") && is_pascal_identifier("_a"));
        assert!(!is_pascal_identifier("1a") && !is_pascal_identifier("a b"));
        assert!(is_free_name("Unit1") && !is_free_name("Begin") && !is_free_name("1a"));
        assert!(!is_pascal_identifier("") && !is_pascal_identifier("ação"));
    }
}
