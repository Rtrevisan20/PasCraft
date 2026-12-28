//! Model: leitura e gravação dos arquivos do formulário.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use super::pascraft_design::Design;

pub fn read_lfm(path: &Path) -> io::Result<String> {
    let bytes = fs::read(path)?;
    // Trocar bytes inválidos em silêncio estragaria o arquivo ao salvar
    String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "o arquivo não está em UTF-8"))
}

/// Grava ao lado e troca no fim: uma falha no meio não deixa o arquivo pela metade.
fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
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
    write_atomic(path, &if unix { text } else { text.replace('\n', "\r\n") })
}

pub fn is_pascal_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Unit de um formulário novo, com um campo para cada componente.
pub fn new_unit_source(unit: &str, design: &Design) -> String {
    let mut units: BTreeSet<&str> = design.components.iter().map(|c| c.unit.as_str()).collect();
    for fixed in ["", "Classes", "SysUtils", "Forms", "Controls", "Graphics", "Dialogs"] {
        units.remove(fixed);
    }
    let uses: String = units.iter().map(|u| format!(", {u}")).collect();
    let fields: String =
        design.components.iter().map(|c| format!("    {}: {};\n", c.name, c.class)).collect();
    let (form, class) = (&design.form, &design.form_class);
    format!(
        "unit {unit};\n\n{{$mode objfpc}}{{$H+}}\n\ninterface\n\nuses\n  Classes, SysUtils, Forms, \
         Controls, Graphics, Dialogs{uses};\n\ntype\n  {class} = class(TForm)\n{fields}  private\n\n  \
         public\n\n  end;\n\nvar\n  {form}: {class};\n\nimplementation\n\n{{$R *.lfm}}\n\nend.\n"
    )
    .replace('\n', "\r\n")
}

/// Cria o .pas de um formulário novo. Nunca mexe em um que já existe.
pub fn create_unit_if_missing(lfm: &Path, design: &Design) -> io::Result<bool> {
    let pas = lfm.with_extension("pas");
    if pas.exists() {
        return Ok(false);
    }
    let unit = lfm.file_stem().unwrap_or_default().to_string_lossy();
    write_atomic(&pas, &new_unit_source(&unit, design))?;
    Ok(true)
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
        assert!(!is_pascal_identifier("") && !is_pascal_identifier("ação"));
    }
}
