//! Model: passa um projeto feito até a 0.3.0 para os nomes novos do LMX. As units eram `LmxForms`,
//! e agora são `LMX.Forms`.

use std::fs;
use std::path::{Path, PathBuf};

use super::pascraft_files::{read_text, write_all};
use super::pascraft_project::{LMX, Project};

/// Onde ficam os arquivos de antes da troca, na pasta do projeto.
pub const COPY: &str = "antes-dos-nomes-novos-do-LMX";

const UNITS: &[(&str, &str)] = &[
    ("LmxCanvas", "LMX.Canvas"),
    ("LmxCanvasSkia", "LMX.Skia.Canvas"),
    ("LmxSkiaApi", "LMX.Skia.Api"),
    ("LmxControls", "LMX.Controls"),
    ("LmxForms", "LMX.Forms"),
    ("LmxDBGrid", "LMX.DBGrids"),
    ("LmxDesign", "LMX.Design"),
    ("LmxReg", "LMX.Reg"),
];
/// Os controles saíram da `LmxControls` para as units com os nomes da LCL.
const CONTROLS: &str = "LMX.Controls, LMX.ExtCtrls, LMX.StdCtrls";

/// Os arquivos do projeto que ainda têm os nomes antigos, já com os novos.
pub fn renamed(project: &Project) -> Vec<(PathBuf, String)> {
    if !project.packages.iter().any(|(name, _)| name.eq_ignore_ascii_case(LMX)) {
        return Vec::new();
    }
    let mut files = vec![project.main.clone()];
    for unit in &project.units {
        files.extend([unit.clone(), unit.with_extension("lfm")]);
    }
    files.sort();
    files.dedup();
    let change = |file: PathBuf| {
        let old = read_text(&file).ok()?;
        let new = rename(&old);
        (new != old).then_some((file, new))
    };
    files.into_iter().filter_map(change).collect()
}

/// Guarda uma cópia dos arquivos e grava os novos. Devolve a pasta da cópia.
pub fn apply(project: &Project, files: &[(PathBuf, String)]) -> Result<PathBuf, String> {
    let folder = project.file.parent().unwrap_or(Path::new(""));
    let mut copy = folder.join(COPY);
    let mut number = 2;
    while copy.exists() {
        copy = folder.join(format!("{COPY}-{number}"));
        number += 1;
    }
    for (index, (file, _)) in files.iter().enumerate() {
        // Um arquivo de outra pasta pode ter o mesmo nome de um daqui
        let inside = file.strip_prefix(folder).map(Path::to_owned).unwrap_or_else(|_| {
            Path::new(&format!("fora-{index}")).join(file.file_name().unwrap_or_default())
        });
        let target = copy.join(inside);
        fs::create_dir_all(target.parent().unwrap_or(&copy))
            .and_then(|()| fs::copy(file, &target))
            .map_err(|e| format!("{}: {e}", target.display()))?;
    }
    write_all(files)?;
    Ok(copy)
}

/// Troca as units e o começo das classes. Textos entre aspas e nomes de componentes ficam.
fn rename(source: &str) -> String {
    let mut result = String::with_capacity(source.len());
    let mut rest = source;
    let (mut quoted, mut after_dot) = (false, false);
    while let Some(first) = rest.chars().next() {
        let word = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
        if word == 0 {
            // Um texto não passa do fim da linha
            quoted = if first == '\n' { false } else { quoted ^ (first == '\'') };
            after_dot = first == '.';
            result.push(first);
            rest = &rest[first.len_utf8()..];
            continue;
        }
        let (name, next) = rest.split_at(word);
        let unit = UNITS.iter().find(|(old, _)| old.eq_ignore_ascii_case(name));
        match unit {
            _ if quoted || after_dot => result.push_str(name),
            // O nome sozinho é a unit. Com um ponto, diz de qual unit é o que vem depois
            Some(("LmxControls", _)) if !next.starts_with('.') => result.push_str(CONTROLS),
            Some((_, new)) => result.push_str(new),
            None => result.push_str(&class_name(name)),
        }
        after_dot = false;
        rest = next;
    }
    result
}

fn class_name(name: &str) -> String {
    let after = name.get(1..4).filter(|_| name.starts_with(['T', 'I']));
    let class = after == Some("Lmx") && name[4..].starts_with(|c: char| c.is_ascii_uppercase());
    if class { format!("{}LMX{}", &name[..1], &name[4..]) } else { name.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_units_and_classes_and_nothing_else() {
        let old = "uses\n  Classes, LmxForms, LmxControls, LmxDBGrid, DB;\ntype\n  TForm1 = class(TLmxForm)\n    \
                   LmxEdit1: TLmxEdit;\n    LmxDBGrid1: TLmxDBGrid;\n  end;\n\
                   begin\n  S := 'LmxForms, TLmxEdit é';\n  LmxControls.Draw(ILmxCanvas(C), Self.LmxForms);\nend.\n";
        let new = "uses\n  Classes, LMX.Forms, LMX.Controls, LMX.ExtCtrls, LMX.StdCtrls, LMX.DBGrids, DB;\ntype\n  \
                   TForm1 = class(TLMXForm)\n    LmxEdit1: TLMXEdit;\n    LmxDBGrid1: TLMXDBGrid;\n  end;\n\
                   begin\n  S := 'LmxForms, TLmxEdit é';\n  LMX.Controls.Draw(ILMXCanvas(C), Self.LmxForms);\nend.\n";
        assert_eq!(rename(old), new);
        assert_eq!(rename(new), new, "o que já foi trocado fica igual");
        let form = "object Form1: TForm1\n  object LmxDBGrid: TLmxDBGrid\n    Caption = 'TLmxEdit'\n  end\nend\n";
        assert!(rename(form).contains(": TLMXDBGrid\n    Caption = 'TLmxEdit'"));
    }
}
