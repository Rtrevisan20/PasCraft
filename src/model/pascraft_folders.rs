//! Model: onde fica cada parte do Lazarus. No que a pessoa tem instalado, tudo está na pasta dele. O
//! que vem com o PasCraft fica ao lado do programa: `compilador`, `source/lcl` e, em
//! `source/componentes`, os pacotes do Lazarus junto com os da IDE.

use std::path::{Path, PathBuf};

const VARIABLE: &str = "$(LazarusDir)";

/// Os pacotes da própria IDE, cada um na pasta com o nome dele.
const OWN: [&str; 6] = ["CraftArgon2", "CraftDAC", "CraftLog", "CraftSkia", "LMX", "PasCraftUI"];

/// O código que vem com a IDE: a LCL e os pacotes. `ide`: a pasta dela.
pub fn bundled_source(ide: &Path) -> PathBuf {
    ide.join("source")
}

/// A pasta da IDE, quando este Lazarus é o que vem com ela.
fn ide_of(lazarus: &Path) -> Option<&Path> {
    let ide = lazarus.parent()?;
    (bundled_source(ide) == lazarus && ide.join("compilador").is_dir()).then_some(ide)
}

/// A pasta com as versões do Free Pascal.
pub fn compilers(lazarus: &Path) -> PathBuf {
    ide_of(lazarus).map_or_else(|| lazarus.join("fpc"), |ide| ide.join("compilador"))
}

pub fn lcl(lazarus: &Path) -> PathBuf {
    lazarus.join("lcl")
}

/// A pasta com os pacotes.
pub fn components(lazarus: &Path) -> PathBuf {
    lazarus.join(if ide_of(lazarus).is_some() { "componentes" } else { "components" })
}

/// O arquivo é de um pacote da IDE, que fica entre os do Lazarus.
pub fn is_own(path: &Path, lazarus: &Path) -> bool {
    let inside = path.strip_prefix(components(lazarus)).ok().filter(|_| ide_of(lazarus).is_some());
    let folder = inside.and_then(|p| p.components().next());
    folder.is_some_and(|f| OWN.iter().any(|name| f.as_os_str().eq_ignore_ascii_case(name)))
}

/// O arquivo faz parte do Lazarus, da LCL ou do Free Pascal. Os dois caminhos no mesmo formato.
pub fn belongs(path: &Path, lazarus: &Path) -> bool {
    path.starts_with(lazarus) && !is_own(path, lazarus) || path.starts_with(compilers(lazarus))
}

/// Troca a variável que os pacotes do Lazarus usam nos caminhos deles.
pub fn expand_lazarus(text: &str, lazarus: &Path) -> String {
    let packages = components(lazarus);
    let packages = packages.to_string_lossy();
    text.replace(&format!("{VARIABLE}/components/"), &format!("{packages}/"))
        .replace(&format!("{VARIABLE}\\components\\"), &format!("{packages}\\"))
        .replace(VARIABLE, &lazarus.to_string_lossy())
}

/// O contrário: o caminho com a variável, que vale com a IDE em qualquer pasta.
pub fn shorten_lazarus(path: &Path, lazarus: &Path) -> Option<String> {
    if is_own(path, lazarus) {
        return None;
    }
    let inside = |folder: &Path| path.strip_prefix(folder).ok().map(|p| p.display().to_string());
    let package = inside(&components(lazarus)).map(|p| format!("{VARIABLE}/components/{p}"));
    package.or_else(|| inside(lazarus).map(|p| format!("{VARIABLE}/{p}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_part_in_both_layouts() {
        let usual = Path::new("C:/lazarus");
        let same = |a: String, b: PathBuf| assert_eq!(Path::new(&a), b);
        assert_eq!(compilers(usual), Path::new("C:/lazarus/fpc"));
        same(expand_lazarus("$(LazarusDir)/components/x/x.lpk", usual), usual.join("components/x/x.lpk"));

        let ide = std::env::temp_dir().join(format!("pascraft pastas {}", std::process::id()));
        std::fs::create_dir_all(ide.join("compilador")).unwrap();
        let ours = bundled_source(&ide);
        let packages = ide.join("source").join("componentes");
        assert_eq!(compilers(&ours), ide.join("compilador"));
        same(expand_lazarus("$(LazarusDir)/lcl/a.lpk", &ours), ide.join("source/lcl/a.lpk"));
        same(expand_lazarus("$(LazarusDir)/components/x/x.lpk", &ours), packages.join("x/x.lpk"));
        same(expand_lazarus("$(LazarusDir)\\components\\x.lpk", &ours), packages.join("x.lpk"));

        // A lista guardada com um Lazarus serve para o outro
        for lazarus in [usual, &ours] {
            let file = components(lazarus).join("tachart").join("a.lpk");
            let saved = shorten_lazarus(&file, lazarus).unwrap();
            assert_eq!(saved.replace('\\', "/"), "$(LazarusDir)/components/tachart/a.lpk");
            same(expand_lazarus(&saved, lazarus), file);
        }

        let own = packages.join("CraftDAC").join("CraftDAC.DB.pas");
        assert!(!belongs(&own, &ours) && shorten_lazarus(&own, &ours).is_none());
        assert!(belongs(&packages.join("tachart").join("tagraph.pas"), &ours));
        assert!(belongs(&lcl(&ours).join("forms.pp"), &ours));
        assert!(belongs(&ide.join("compilador/3.2.4/source/rtl/x.pas"), &ours));
        std::fs::remove_dir_all(ide).unwrap();
    }
}
