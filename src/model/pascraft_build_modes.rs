//! Model: para qual Windows o projeto é compilado, e os modos dele, como Debug e Release.
//!
//! O modo principal guarda as opções no `<CompilerOptions>` do .lpi, e cada um dos outros, em uma
//! cópia inteira dentro de `<BuildModes>`. Para o resto da IDE, um projeto é sempre um .lpi com as
//! opções do modo em uso no lugar de costume: `view` monta esse texto, e `change` o desfaz.

use std::ops::Range;

use super::pascraft_lpi::{set_value, value};
use super::pascraft_project::{items, parse_xml};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Platform {
    Win32,
    #[default]
    Win64,
    Linux32,
    Linux64,
}

const CPU: [&str; 3] = ["CompilerOptions", "CodeGeneration", "TargetCPU"];
const OS: [&str; 3] = ["CompilerOptions", "CodeGeneration", "TargetOS"];

impl Platform {
    pub const ALL: [Self; 4] = [Self::Win32, Self::Win64, Self::Linux32, Self::Linux64];

    pub fn name(self) -> &'static str {
        match self {
            Self::Win32 => "Windows 32 bits",
            Self::Win64 => "Windows 64 bits",
            Self::Linux32 => "Linux 32 bits",
            Self::Linux64 => "Linux 64 bits",
        }
    }

    pub fn is_linux(self) -> bool {
        matches!(self, Self::Linux32 | Self::Linux64)
    }

    pub fn is_32(self) -> bool {
        matches!(self, Self::Win32 | Self::Linux32)
    }

    /// A pasta do que sai dela. O FPC chama de `linux` os dois Linux, e um apagaria o outro.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Win32 => "win32",
            Self::Win64 => "win64",
            Self::Linux32 => "linux32",
            Self::Linux64 => "linux64",
        }
    }

    pub fn cpu(self) -> &'static str {
        if self.is_32() { "i386" } else { "x86_64" }
    }

    pub fn os(self) -> &'static str {
        if self.is_linux() { "linux" } else { self.folder() }
    }

    /// Como o FPC e o Lazarus chamam as pastas das units prontas.
    pub fn target(self) -> &'static str {
        match self {
            Self::Win32 => "i386-win32",
            Self::Win64 => "x86_64-win64",
            Self::Linux32 => "i386-linux",
            Self::Linux64 => "x86_64-linux",
        }
    }

    pub fn read(text: &str) -> Self {
        let is = |path: &[&str], name: &str| value(text, path).is_some_and(|v| v.eq_ignore_ascii_case(name));
        let is_32 = is(&CPU, "i386") || is(&OS, "win32") && !is(&CPU, "x86_64");
        match (is(&OS, "linux"), is_32) {
            (true, true) => Self::Linux32,
            (true, false) => Self::Linux64,
            (false, true) => Self::Win32,
            (false, false) => Self::Win64,
        }
    }

    pub fn write(self, text: &str) -> Option<String> {
        if Self::read(text) == self {
            return Some(text.to_owned());
        }
        let text = set_value(text, &CPU, self.cpu())?;
        set_value(&text, &OS, self.os())
    }
}

/// Os nomes dos modos, e a posição do principal.
pub fn modes(text: &str) -> (Vec<String>, usize) {
    let Ok(xml) = parse_xml(text) else { return (Vec::new(), 0) };
    let list = items(&xml, &["ProjectOptions", "BuildModes"]);
    let list = || list.iter().filter_map(|i| Some((*i, i.attribute("Name")?)));
    let is_main = |(item, _): (roxmltree::Node, &str)| {
        item.attribute("Default").is_some_and(|v| v.eq_ignore_ascii_case("true"))
    };
    (list().map(|(_, name)| name.to_owned()).collect(), list().position(is_main).unwrap_or(0))
}

/// O modo pedido, se ainda existir, ou o principal.
pub fn mode_in_use(text: &str, wanted: Option<&str>) -> String {
    let (names, main) = modes(text);
    let found = names.iter().find(|n| wanted.is_some_and(|w| w.eq_ignore_ascii_case(n)));
    found.or(names.get(main)).cloned().unwrap_or_else(|| "Default".into())
}

/// Onde estão as opções do principal e as deste modo. None: ele usa as do principal.
fn places(text: &str, mode: &str) -> Option<(Range<usize>, Range<usize>)> {
    let xml = parse_xml(text).ok()?;
    let skip = text.len() - text.trim_start_matches('\u{feff}').len();
    let place = |n: roxmltree::Node| skip + n.range().start..skip + n.range().end;
    let main = xml.root_element().children().find(|n| n.has_tag_name("CompilerOptions"))?;
    let list = items(&xml, &["ProjectOptions", "BuildModes"]);
    let item = list.iter().find(|i| i.attribute("Name").is_some_and(|n| n.eq_ignore_ascii_case(mode)))?;
    let own = item.children().find(|n| n.has_tag_name("CompilerOptions"))?;
    // O principal também pode ter uma cópia: vale a de fora, como no Lazarus
    let is_main = item.attribute("Default").is_some_and(|v| v.eq_ignore_ascii_case("true"));
    (!is_main).then(|| (place(main), place(own)))
}

fn swap(text: &str, (a, a_text): (Range<usize>, &str), (b, b_text): (Range<usize>, &str)) -> String {
    let (first, second) = if a.start < b.start { ((a, a_text), (b, b_text)) } else { ((b, b_text), (a, a_text)) };
    let middle = &text[first.0.end..second.0.start];
    [&text[..first.0.start], first.1, middle, second.1, &text[second.0.end..]].concat()
}

/// O .lpi com as opções deste modo no lugar das do principal.
pub fn view(text: &str, mode: &str) -> String {
    match places(text, mode) {
        Some((main, own)) => {
            let own = text[own].to_owned();
            format!("{}{own}{}", &text[..main.start], &text[main.end..])
        }
        None => text.to_owned(),
    }
}

/// Muda o .lpi como ele é visto neste modo.
pub fn change(text: &str, mode: &str, change: impl Fn(&str) -> Option<String>) -> Option<String> {
    let new = change(&view(text, mode))?;
    let Some((main, _)) = places(text, mode) else { return Some(new) };
    let (new_main, new_own) = places(&new, mode)?;
    let options = new[new_main.clone()].to_owned();
    Some(swap(&new, (new_main, &text[main]), (new_own, &options)))
}

/// Muda todos os modos do mesmo jeito.
pub fn change_all(text: &str, edit: impl Fn(&str) -> Option<String>) -> Option<String> {
    let (names, _) = modes(text);
    if names.is_empty() {
        return edit(text);
    }
    let mut result = text.to_owned();
    let mut main_done = false;
    for name in &names {
        // Os que não têm opções próprias são o principal
        if places(&result, name).is_some() || !std::mem::replace(&mut main_done, true) {
            result = change(&result, name, &edit)?;
        }
    }
    Some(result)
}

/// Troca o modo único de um projeto antigo por Debug, com as opções dele, e Release. None se ele já
/// tem mais de um.
pub fn create_modes(text: &str) -> Option<String> {
    let (names, _) = modes(text);
    if names.len() > 1 {
        return None;
    }
    // Um projeto sem a lista ganha uma, para depois trocar
    let text = match text.contains("<BuildModes") {
        true => text.to_owned(),
        false => set_value(text, &["ProjectOptions", "BuildModes", "Item"], "")?,
    };
    let xml = parse_xml(&text).ok()?;
    let skip = text.len() - text.trim_start_matches('\u{feff}').len();
    let part = |n: roxmltree::Node| skip + n.range().start..skip + n.range().end;
    let root = xml.root_element();
    let options = root.children().find(|n| n.has_tag_name("CompilerOptions"))?;
    let list = root.children().find(|n| n.has_tag_name("ProjectOptions"))?;
    let list = list.children().find(|n| n.has_tag_name("BuildModes"))?;
    // Os arquivos antigos numeram os itens
    let counted = list.attribute("Count").is_some();
    let (count, first, second) =
        if counted { (" Count=\"2\"", "Item1", "Item2") } else { ("", "Item", "Item") };

    let mut release = format!("<CONFIG>{}</CONFIG>", &text[part(options)]);
    for (path, new) in [
        (&["CodeGeneration", "SmartLinkUnit"][..], "True"),
        (&["CodeGeneration", "Optimizations", "OptimizationLevel"], "3"),
        (&["Linking", "Debugging", "GenerateDebugInfo"], "False"),
        (&["Linking", "Debugging", "StripSymbols"], "True"),
        (&["Linking", "LinkSmart"], "True"),
    ] {
        release = set_value(&release, &[&["CompilerOptions"], path].concat(), new)?;
    }
    let release = release.strip_prefix("<CONFIG>")?.strip_suffix("</CONFIG>")?.trim();
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let new = [
        format!("<BuildModes{count}>"),
        format!("      <{first} Name=\"Debug\" Default=\"True\"/>"),
        format!("      <{second} Name=\"Release\">"),
        format!("        {release}"),
        format!("      </{second}>"),
        "    </BuildModes>".to_owned(),
    ]
    .join(newline);
    let place = part(list);
    let result = format!("{}{new}{}", &text[..place.start], &text[place.end..]);
    (modes(&result).0.len() == 2).then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_platform_goes_and_comes_back() {
        let text = "<CONFIG><CompilerOptions/></CONFIG>";
        for platform in Platform::ALL {
            let new = platform.write(text).unwrap();
            assert_eq!(Platform::read(&new), platform, "{new}");
            for other in Platform::ALL {
                assert_eq!(Platform::read(&other.write(&new).unwrap()), other);
            }
        }
    }

    const TEXT: &str = "<CONFIG>\n  <ProjectOptions>\n    <BuildModes>\n      <Item Name=\"Debug\" Default=\"True\"/>\n      \
        <Item Name=\"Release\">\n        <CompilerOptions>\n          <A Value=\"r\"/>\n        </CompilerOptions>\n      </Item>\n    \
        </BuildModes>\n  </ProjectOptions>\n  <CompilerOptions>\n    <A Value=\"d\"/>\n  </CompilerOptions>\n</CONFIG>\n";
    const A: [&str; 2] = ["CompilerOptions", "A"];

    #[test]
    fn each_mode_has_its_options() {
        assert_eq!(modes(TEXT), (vec!["Debug".into(), "Release".into()], 0));
        assert_eq!(mode_in_use(TEXT, Some("release")), "Release");
        assert_eq!(mode_in_use(TEXT, Some("Outro")), "Debug");
        let see = |text: &str, mode| value(&view(text, mode), &A).unwrap();
        assert_eq!((see(TEXT, "Debug"), see(TEXT, "Release")), ("d".into(), "r".into()));

        let new = change(TEXT, "Release", |t| set_value(t, &A, "novo")).unwrap();
        assert_eq!(new, TEXT.replace("\"r\"", "\"novo\""));
        let new = change(TEXT, "Debug", |t| set_value(t, &A, "novo")).unwrap();
        assert_eq!(new, TEXT.replace("\"d\"", "\"novo\""));
        let new = change_all(TEXT, |t| set_value(t, &A, "x")).unwrap();
        assert_eq!(new, TEXT.replace("\"d\"", "\"x\"").replace("\"r\"", "\"x\""));
        // Uma mudança fora das opções vale para todos
        let new = change(TEXT, "Release", |t| set_value(t, &["ProjectOptions", "T"], "1")).unwrap();
        assert_eq!(value(&new, &["ProjectOptions", "T"]).as_deref(), Some("1"));
        assert_eq!((see(&new, "Debug"), see(&new, "Release")), ("d".into(), "r".into()));
    }

    #[test]
    fn creates_the_modes_of_an_old_project() {
        assert_eq!(create_modes(TEXT), None);
        for list in [
            "",
            "<BuildModes>\n<Item Name=\"Default\" Default=\"True\"/>\n</BuildModes>",
            "<BuildModes Count=\"1\">\n<Item1 Name=\"Default\" Default=\"True\"/>\n</BuildModes>",
        ] {
            let old = format!(
                "<CONFIG>\n  <ProjectOptions>\n    <Version Value=\"12\"/>\n    {list}\n  </ProjectOptions>\n  \
                 <CompilerOptions>\n    <A Value=\"d\"/>\n  </CompilerOptions>\n</CONFIG>\n"
            );
            let new = create_modes(&old).unwrap_or_else(|| panic!("{old}"));
            assert_eq!(modes(&new), (vec!["Debug".into(), "Release".into()], 0), "{new}");
            assert_eq!(new.contains("Count=\"2\""), list.contains("Count"));
            let debug = ["CompilerOptions", "Linking", "Debugging", "GenerateDebugInfo"];
            let release = view(&new, "Release");
            assert_eq!(value(&release, &debug).as_deref(), Some("False"), "{new}");
            assert_eq!(value(&release, &A).as_deref(), Some("d"));
            assert_eq!(value(&view(&new, "Debug"), &debug), None);
        }
    }

    #[test]
    fn writes_the_platform_like_lazarus() {
        assert_eq!(Platform::read(TEXT), Platform::Win64);
        assert_eq!(Platform::Win64.write(TEXT).unwrap(), TEXT);
        let new = change_all(TEXT, |t| Platform::Win32.write(t)).unwrap();
        for mode in ["Debug", "Release"] {
            let text = view(&new, mode);
            assert_eq!(Platform::read(&text), Platform::Win32);
            assert_eq!(value(&text, &OS).as_deref(), Some("win32"));
        }
    }
}
