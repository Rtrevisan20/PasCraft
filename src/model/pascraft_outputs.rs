//! Model: a pasta do .exe para cada Windows e cada modo.
//!
//! O .lpi só tem uma por modo. Ela é a da plataforma em uso, para o Lazarus também compilar no lugar
//! certo. As das outras ficam no `<CustomData>` do projeto, que o Lazarus guarda sem mexer.

use super::pascraft_build_modes::{Platform, change, create_modes, modes, view};
use super::pascraft_lpi::{attribute, set_attribute, set_value, value};

const TARGET: [&str; 3] = ["CompilerOptions", "Target", "Filename"];
const DATA: [&str; 2] = ["ProjectOptions", "CustomData"];

/// `folder` vazia é a pasta do projeto.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    pub platform: Platform,
    pub mode: String,
    pub folder: String,
}

/// Separa a pasta do nome, sem perder a barra que a pessoa usa.
pub fn split_target(target: &str) -> (&str, &str) {
    target.split_at(target.rfind(['/', '\\']).map_or(0, |at| at + 1))
}

pub fn join_target(folder: &str, name: &str) -> String {
    let folder = folder.trim();
    let bar = if folder.is_empty() || folder.ends_with(['/', '\\']) { "" } else { "/" };
    format!("{folder}{bar}{}", name.trim())
}

/// Sem a barra do fim, a não ser em `C:\`.
fn plain(folder: &str) -> &str {
    let short = folder.trim_end_matches(['/', '\\']);
    if short.is_empty() || short.ends_with(':') { folder } else { short }
}

fn names(text: &str) -> Vec<String> {
    let names = modes(text).0;
    if names.is_empty() { vec!["Default".into()] } else { names }
}

fn key(platform: Platform, mode: &str) -> String {
    format!("PasCraft.{}.{mode}", platform.folder())
}

/// O que a IDE guardou no projeto com este nome, e a posição.
fn data(text: &str, key: &str) -> Option<(usize, String)> {
    let count: usize = attribute(text, &DATA, "Count")?.parse().ok()?;
    (0..count.min(1000)).find_map(|n| {
        let item = format!("Item{n}");
        let path = [DATA[0], DATA[1], &item];
        let found = attribute(text, &path, "Name")?.eq_ignore_ascii_case(key);
        found.then(|| (n, value(text, &path).unwrap_or_default()))
    })
}

fn set_data(text: &str, key: &str, folder: &str) -> Option<String> {
    let count = attribute(text, &DATA, "Count").and_then(|n| n.parse().ok()).unwrap_or(0);
    let index = data(text, key).map_or(count, |(n, _)| n);
    let item = format!("Item{index}");
    let path = [DATA[0], DATA[1], &item];
    let text = set_attribute(text, &DATA, "Count", &count.max(index + 1).to_string())?;
    let text = set_attribute(&text, &path, "Name", key)?;
    set_value(&text, &path, folder)
}

/// Uma por plataforma e modo, nesta ordem.
pub fn read(text: &str) -> Vec<Output> {
    let names = names(text);
    let modes = names.iter().map(|mode| {
        let text = view(text, mode);
        let target = value(&text, &TARGET).unwrap_or_default();
        (mode, Platform::read(&text), plain(split_target(&target).0).to_owned())
    });
    let modes: Vec<_> = modes.collect();
    let one = |platform: Platform| {
        modes.iter().map(move |(mode, current, folder)| {
            let saved = (*current != platform).then(|| data(text, &key(platform, mode))).flatten();
            let folder = saved.map_or_else(|| folder.clone(), |(_, folder)| folder);
            Output { platform, mode: (*mode).clone(), folder }
        })
    };
    Platform::ALL.into_iter().flat_map(one).collect()
}

/// Escreve só o que mudou.
pub fn write(text: &str, outputs: &[Output]) -> Option<String> {
    let mut result = text.to_owned();
    let current = |text: &str, output: &Output| Platform::read(&view(text, &output.mode)) == output.platform;
    for output in outputs.iter().filter(|o| current(text, o)) {
        result = change(&result, &output.mode, |text| {
            let target = value(text, &TARGET).unwrap_or_default();
            let (folder, name) = split_target(&target);
            if plain(folder) == plain(&output.folder) {
                return Some(text.to_owned());
            }
            set_value(text, &TARGET, &join_target(&output.folder, name))
        })?;
    }
    for output in outputs.iter().filter(|o| !current(text, o)) {
        // As outras, comparadas depois de mudar as em uso, que valem quando não há uma guardada
        if !read(&result).contains(output) {
            result = set_data(&result, &key(output.platform, &output.mode), &output.folder)?;
        }
    }
    Some(result)
}

/// Troca a plataforma deste modo e dos que usam a mesma, com a pasta de cada uma.
pub fn set_platform(text: &str, mode: &str, platform: Platform) -> Option<String> {
    let of = |text: &str, mode: &str| Platform::read(&view(text, mode));
    let old = of(text, mode);
    if old == platform {
        return Some(text.to_owned());
    }
    let outputs = read(text);
    let mut result = text.to_owned();
    for name in names(text).iter().filter(|name| of(text, name) == old) {
        result = change(&result, name, |text| platform.write(text))?;
    }
    write(&result, &outputs)
}

/// Cria Debug e Release, com as pastas do modo que havia.
pub fn split_modes(text: &str) -> Option<String> {
    let old = read(text);
    let new = create_modes(text)?;
    let folder = |platform: Platform| old.iter().find(|o| o.platform == platform);
    let outputs: Vec<_> = read(&new)
        .into_iter()
        .map(|o| Output { folder: folder(o.platform).map_or(o.folder, |old| old.folder.clone()), ..o })
        .collect();
    write(&new, &outputs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "<CONFIG>\n  <ProjectOptions>\n    <BuildModes>\n      <Item Name=\"Default\" \
        Default=\"True\"/>\n    </BuildModes>\n  </ProjectOptions>\n  <CompilerOptions>\n    <Target>\n      \
        <Filename Value=\"bin\\demo\"/>\n    </Target>\n  </CompilerOptions>\n</CONFIG>\n";

    fn folders(text: &str) -> Vec<String> {
        read(text).into_iter().map(|o| o.folder).collect()
    }

    #[test]
    fn splits_the_target() {
        for target in ["demo", "bin/demo", "a\\b\\demo.exe", "$(TargetOS)/$(BuildMode)/demo", "../demo"] {
            let (folder, name) = split_target(target);
            assert_eq!(join_target(folder, name), target);
        }
        assert_eq!(join_target(" ", "demo"), "demo");
        assert_eq!((plain("a/"), plain("C:\\"), plain("")), ("a", "C:\\", ""));
    }

    #[test]
    fn each_platform_and_mode_has_a_folder() {
        let text = split_modes(ONE).unwrap();
        assert_eq!(folders(&text), ["bin"; 8], "tudo como estava");
        assert_eq!(write(&text, &read(&text)).unwrap(), text, "sem mudar nada, nada é escrito");

        let mut outputs = read(&text);
        for (output, folder) in outputs.iter_mut().zip(["a32", "", "C:\\x & y", "d64", "l32", "", "l64", "r"]) {
            output.folder = folder.into();
        }
        let text = write(&text, &outputs).unwrap();
        assert_eq!(read(&text), outputs, "{text}");
        let target = |text: &str, mode| value(&view(text, mode), &TARGET).unwrap();
        assert_eq!(target(&text, "Debug"), "C:\\x & y/demo");
        assert_eq!(target(&text, "Release"), "d64/demo");

        // Ao trocar de plataforma, o Lazarus vê a pasta dela, e nenhuma se perde
        let new = set_platform(&text, "Release", Platform::Win32).unwrap();
        assert_eq!(read(&new), outputs, "{new}");
        assert_eq!((target(&new, "Debug"), target(&new, "Release")), ("a32/demo".into(), "demo".into()));
        let back = set_platform(&new, "Debug", Platform::Win64).unwrap();
        assert_eq!((read(&back), target(&back, "Release")), (outputs, "d64/demo".into()));
    }

    #[test]
    fn modes_can_have_their_own_platform() {
        let text = split_modes(ONE).unwrap();
        let text = change(&text, "Release", |t| Platform::Win32.write(t)).unwrap();
        let text = set_platform(&text, "Release", Platform::Win64).unwrap();
        let text = change(&text, "Debug", |t| Platform::Win32.write(t)).unwrap();
        // Só mudam os que usam a mesma plataforma
        let new = set_platform(&text, "Debug", Platform::Win64).unwrap();
        for mode in ["Debug", "Release"] {
            assert_eq!(Platform::read(&view(&new, mode)), Platform::Win64);
        }
        let new = change(&new, "Debug", |t| Platform::Win32.write(t)).unwrap();
        assert_eq!(set_platform(&new, "Debug", Platform::Win32).unwrap(), new);
        assert_eq!(Platform::read(&view(&new, "Release")), Platform::Win64);
    }

    #[test]
    fn keeps_what_others_saved() {
        let text = set_data(ONE, "Outro", "valor").unwrap();
        let mut outputs = read(&text);
        outputs[0].folder = "x32".into();
        let text = write(&text, &outputs).unwrap();
        assert_eq!(data(&text, "Outro"), Some((0, "valor".into())));
        assert_eq!(folders(&text), ["x32", "bin", "bin", "bin"]);
        assert!(text.contains("<CustomData Count=\"2\">"), "{text}");
    }
}
