//! Model: onde fica cada parte do Lazarus. No instalado pela pessoa, tudo está na pasta dele. O que
//! vem com o PasCraft fica separado: `compilador`, `componentes/LCL` e `componentes/Lazarus`.

use std::path::{Path, PathBuf};

const VARIABLE: &str = "$(LazarusDir)";

/// A pasta do Lazarus que vem com a IDE. `ide`: a pasta dela.
pub fn bundled_lazarus(ide: &Path) -> PathBuf {
    ide.join("componentes").join("Lazarus")
}

/// A pasta da IDE, quando este Lazarus é o que vem com ela.
fn ide_of(lazarus: &Path) -> Option<&Path> {
    let ide = lazarus.parent()?.parent()?;
    (bundled_lazarus(ide) == lazarus && ide.join("compilador").is_dir()).then_some(ide)
}

/// A pasta com as versões do Free Pascal.
pub fn compilers(lazarus: &Path) -> PathBuf {
    ide_of(lazarus).map_or_else(|| lazarus.join("fpc"), |ide| ide.join("compilador"))
}

pub fn lcl(lazarus: &Path) -> PathBuf {
    ide_of(lazarus).map_or_else(|| lazarus.join("lcl"), |_| lazarus.with_file_name("LCL"))
}

/// O arquivo faz parte do Lazarus, da LCL ou do Free Pascal. Os dois caminhos no mesmo formato.
pub fn belongs(path: &Path, lazarus: &Path) -> bool {
    path.starts_with(lazarus) || path.starts_with(lcl(lazarus)) || path.starts_with(compilers(lazarus))
}

/// Troca a variável que os pacotes do Lazarus usam nos caminhos deles.
pub fn expand_lazarus(text: &str, lazarus: &Path) -> String {
    let lcl = lcl(lazarus);
    let lcl = lcl.to_string_lossy();
    text.replace(&format!("{VARIABLE}/lcl/"), &format!("{lcl}/"))
        .replace(&format!("{VARIABLE}\\lcl\\"), &format!("{lcl}\\"))
        .replace(VARIABLE, &lazarus.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_part_in_both_layouts() {
        let usual = Path::new("C:/lazarus");
        assert_eq!(lcl(usual), Path::new("C:/lazarus/lcl"));
        assert_eq!(compilers(usual), Path::new("C:/lazarus/fpc"));
        assert_eq!(Path::new(&expand_lazarus("$(LazarusDir)/lcl/a.lpk", usual)), lcl(usual).join("a.lpk"));

        let ide = std::env::temp_dir().join(format!("pascraft pastas {}", std::process::id()));
        std::fs::create_dir_all(ide.join("compilador")).unwrap();
        let ours = bundled_lazarus(&ide);
        assert_eq!(lcl(&ours), ide.join("componentes").join("LCL"));
        assert_eq!(compilers(&ours), ide.join("compilador"));
        assert_eq!(Path::new(&expand_lazarus("$(LazarusDir)/lcl/a.lpk", &ours)), lcl(&ours).join("a.lpk"));
        assert_eq!(Path::new(&expand_lazarus("$(LazarusDir)/components/x", &ours)), ours.join("components/x"));
        assert!(belongs(&lcl(&ours).join("forms.pp"), &ours));
        assert!(!belongs(&ide.join("componentes/CraftDAC/CraftDAC.DB.pas"), &ours));
        std::fs::remove_dir_all(ide).unwrap();
    }
}
