//! Model: as opções de um projeto que a pessoa pode mudar, como o Lazarus as guarda no .lpi.

use super::pascraft_build_modes::{Platform, change, modes, view};
use super::pascraft_outputs::{self, Output, split_target};
use super::pascraft_lpi::{attribute, set_attribute, set_value, value};

/// Os textos da versão que aparecem nas propriedades do arquivo, no Windows.
pub const VERSION_TEXTS: [(&str, &str); 9] = [
    ("ProductName", "Nome do produto"),
    ("ProductVersion", "Versão do produto"),
    ("FileDescription", "Descrição"),
    ("CompanyName", "Empresa"),
    ("LegalCopyright", "Direitos autorais"),
    ("LegalTrademarks", "Marcas registradas"),
    ("InternalName", "Nome interno"),
    ("OriginalFilename", "Nome original do arquivo"),
    ("Comments", "Comentários"),
];

/// Como o Lazarus escreve cada opção, e o nome dela na tela.
pub const DPI: [(&str, &str); 5] = [
    ("False", "Não"),
    ("True", "Sim, na tela principal"),
    ("Per-monitor", "Por tela, no Windows 8.1 ou mais novo"),
    ("True/PM", "Por tela, no Windows 8.1; principal nos outros"),
    ("True/PM_V2", "Por tela, versão 2 (Windows 10)"),
];
pub const LEVELS: [(&str, &str); 3] = [
    ("asInvoker", "Como quem abriu"),
    ("highestAvailable", "O máximo que o usuário tiver"),
    ("requireAdministrator", "Administrador"),
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    pub title: String,
    /// Onde sai o programa, a partir da pasta do projeto.
    pub target: String,
    /// A pasta do .exe em cada plataforma e modo. Vazio se só um modo foi lido.
    pub outputs: Vec<Output>,
    /// Onde saem as units compiladas.
    pub unit_output: String,
    pub platform: Platform,
    pub graphical: bool,
    pub has_icon: bool,
    pub manifest: bool,
    pub dpi: String,
    pub level: String,
    pub use_version: bool,
    /// Soma 1 à compilação a cada Compilar.
    pub auto_build: bool,
    /// Principal, secundária, revisão e compilação.
    pub version: [u16; 4],
    /// Na ordem de `VERSION_TEXTS`.
    pub texts: [String; VERSION_TEXTS.len()],
    pub optimization: String,
    pub debug_info: bool,
    /// Entrada e saída, limites, estouro e pilha.
    pub checks: [bool; 4],
    pub custom: String,
    pub unit_paths: String,
    pub include_paths: String,
}

const GENERAL: [&str; 2] = ["ProjectOptions", "General"];
const VERSION: [&str; 2] = ["ProjectOptions", "VersionInfo"];
const OPTIONS: [&str; 1] = ["CompilerOptions"];
const NUMBERS: [&str; 4] = ["MajorVersionNr", "MinorVersionNr", "RevisionNr", "BuildNr"];
const CHECKS: [&str; 4] = ["IOChecks", "RangeChecks", "OverflowChecks", "StackChecks"];

fn join<'a>(base: &[&'a str], rest: &[&'a str]) -> Vec<&'a str> {
    [base, rest].concat()
}

fn name(on: bool) -> &'static str {
    if on { "True" } else { "False" }
}

impl Settings {
    pub fn read(text: &str) -> Self {
        let get = |base: &[&str], rest: &[&str]| value(text, &join(base, rest));
        let flag = |base: &[&str], rest: &[&str], default: bool| {
            get(base, rest).map_or(default, |v| v.eq_ignore_ascii_case("true"))
        };
        let string = |base: &[&str], rest: &[&str]| get(base, rest).unwrap_or_default();
        let or = |text: Option<String>, default: &str| {
            text.filter(|t| !t.is_empty()).unwrap_or_else(|| default.to_owned())
        };
        let number = |tag: &str| get(&VERSION, &[tag]).and_then(|v| v.parse().ok()).unwrap_or(0);
        let texts = VERSION_TEXTS.map(|(key, _)| {
            attribute(text, &join(&VERSION, &["StringTable"]), key)
                .or_else(|| get(&VERSION, &[key])) // projetos antigos
                .unwrap_or_default()
        });
        Self {
            title: string(&GENERAL, &["Title"]),
            target: string(&OPTIONS, &["Target", "Filename"]),
            unit_output: string(&OPTIONS, &["SearchPaths", "UnitOutputDirectory"]),
            platform: Platform::read(text),
            outputs: Vec::new(),
            graphical: flag(&OPTIONS, &["Linking", "Options", "Win32", "GraphicApplication"], false),
            // O Lazarus escreve se está vazio: 0 é não
            has_icon: get(&GENERAL, &["Icon"]).is_some_and(|v| v == "0"),
            manifest: flag(&GENERAL, &["UseXPManifest"], false),
            dpi: or(get(&GENERAL, &["XPManifest", "DpiAware"]), "False"),
            level: or(get(&GENERAL, &["XPManifest", "ExecutionLevel"]), "asInvoker"),
            use_version: flag(&VERSION, &["UseVersionInfo"], false),
            auto_build: flag(&VERSION, &["AutoIncrementBuild"], false),
            version: NUMBERS.map(number),
            texts,
            optimization: or(
                get(&OPTIONS, &["CodeGeneration", "Optimizations", "OptimizationLevel"]),
                "1",
            ),
            debug_info: flag(&OPTIONS, &["Linking", "Debugging", "GenerateDebugInfo"], true),
            checks: CHECKS.map(|tag| flag(&OPTIONS, &["CodeGeneration", "Checks", tag], false)),
            custom: string(&OPTIONS, &["Other", "CustomOptions"]),
            unit_paths: string(&OPTIONS, &["SearchPaths", "OtherUnitFiles"]),
            include_paths: string(&OPTIONS, &["SearchPaths", "IncludeFiles"]),
        }
    }

    /// As opções deste modo, com as pastas de todos.
    pub fn read_mode(text: &str, mode: &str) -> Self {
        Self { outputs: pascraft_outputs::read(text), ..Self::read(&view(text, mode)) }
    }

    /// Escreve as opções deste modo. O que não costuma mudar entre os modos vai para todos.
    pub fn write_mode(&self, text: &str, mode: &str) -> Option<String> {
        let old = Self::read_mode(text, mode);
        let (old_folder, old_name) = split_target(&old.target);
        let (folder, name) = split_target(&self.target);
        let mut result = pascraft_outputs::set_platform(text, mode, self.platform)?;
        let others = modes(text).0.into_iter().filter(|m| !m.eq_ignore_ascii_case(mode));
        for (index, mode) in std::iter::once(mode.to_owned()).chain(others).enumerate() {
            let in_use = index == 0;
            result = change(&result, &mode, |text| {
                let now = Self::read(text);
                let mut settings = if in_use { self.clone() } else { now.clone() };
                // Uma pasta que já era diferente neste modo continua como está
                let copy = |to: &mut String, old: &str, new: &str| {
                    if old != new && (in_use || to == old) {
                        new.clone_into(to);
                    }
                };
                let (now_folder, now_name) = split_target(&now.target);
                let (mut now_folder, mut now_name) = (now_folder.to_owned(), now_name.to_owned());
                copy(&mut now_folder, old_folder, folder);
                copy(&mut now_name, old_name, name);
                settings.target = now_folder + &now_name;
                settings.platform = now.platform;
                copy(&mut settings.unit_output, &old.unit_output, &self.unit_output);
                copy(&mut settings.unit_paths, &old.unit_paths, &self.unit_paths);
                copy(&mut settings.include_paths, &old.include_paths, &self.include_paths);
                if settings.graphical == old.graphical {
                    settings.graphical = self.graphical;
                }
                settings.write(text)
            })?;
        }
        if self.outputs.is_empty() || self.outputs == old.outputs {
            return Some(result);
        }
        pascraft_outputs::write(&result, &self.outputs)
    }

    /// Escreve no .lpi só o que mudou.
    pub fn write(&self, text: &str) -> Option<String> {
        let old = Self::read(text);
        let mut result = text.to_owned();
        let mut set = |changed: bool, base: &[&str], rest: &[&str], new: &str| -> Option<()> {
            if changed {
                result = set_value(&result, &join(base, rest), new)?;
            }
            Some(())
        };
        set(self.title != old.title, &GENERAL, &["Title"], &self.title)?;
        set(self.target != old.target, &OPTIONS, &["Target", "Filename"], &self.target)?;
        let output = ["SearchPaths", "UnitOutputDirectory"];
        set(self.unit_output != old.unit_output, &OPTIONS, &output, &self.unit_output)?;
        let win = ["Linking", "Options", "Win32", "GraphicApplication"];
        set(self.graphical != old.graphical, &OPTIONS, &win, name(self.graphical))?;
        let icon = if self.has_icon { "0" } else { "-1" };
        set(self.has_icon != old.has_icon, &GENERAL, &["Icon"], icon)?;
        set(self.manifest != old.manifest, &GENERAL, &["UseXPManifest"], name(self.manifest))?;
        set(self.dpi != old.dpi, &GENERAL, &["XPManifest", "DpiAware"], &self.dpi)?;
        set(self.level != old.level, &GENERAL, &["XPManifest", "ExecutionLevel"], &self.level)?;
        // Sem isto o Lazarus guardaria o ícone e a versão em um .lrs
        if (self.has_icon || self.use_version) && (self.has_icon, self.use_version) != (old.has_icon, old.use_version) {
            set(true, &GENERAL, &["ResourceType"], "res")?;
        }
        set(self.use_version != old.use_version, &VERSION, &["UseVersionInfo"], name(self.use_version))?;
        let auto = self.auto_build != old.auto_build;
        set(auto, &VERSION, &["AutoIncrementBuild"], name(self.auto_build))?;
        for (index, tag) in NUMBERS.iter().enumerate() {
            let new = self.version[index];
            set(new != old.version[index], &VERSION, &[tag], &new.to_string())?;
        }
        let level = ["CodeGeneration", "Optimizations", "OptimizationLevel"];
        set(self.optimization != old.optimization, &OPTIONS, &level, &self.optimization)?;
        let debug = ["Linking", "Debugging", "GenerateDebugInfo"];
        set(self.debug_info != old.debug_info, &OPTIONS, &debug, name(self.debug_info))?;
        for (index, tag) in CHECKS.iter().enumerate() {
            let on = self.checks[index];
            set(on != old.checks[index], &OPTIONS, &["CodeGeneration", "Checks", tag], name(on))?;
        }
        set(self.custom != old.custom, &OPTIONS, &["Other", "CustomOptions"], &self.custom)?;
        let units = ["SearchPaths", "OtherUnitFiles"];
        set(self.unit_paths != old.unit_paths, &OPTIONS, &units, &self.unit_paths)?;
        let includes = ["SearchPaths", "IncludeFiles"];
        set(self.include_paths != old.include_paths, &OPTIONS, &includes, &self.include_paths)?;
        for (index, (key, _)) in VERSION_TEXTS.iter().enumerate() {
            if self.texts[index] != old.texts[index] {
                let table = join(&VERSION, &["StringTable"]);
                result = set_attribute(&result, &table, key, &self.texts[index])?;
            }
        }
        self.platform.write(&result)
    }

    /// "1.2.0.15"
    pub fn version_text(&self) -> String {
        self.version.map(|n| n.to_string()).join(".")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_what_it_reads() {
        let text = "<CONFIG>\n  <ProjectOptions>\n    <General>\n      <Title Value=\"p\"/>\n    \
                    </General>\n    <VersionInfo>\n      <StringTable ProductVersion=\"\"/>\n    \
                    </VersionInfo>\n  </ProjectOptions>\n  <CompilerOptions>\n    <Version Value=\"11\"/>\n  \
                    </CompilerOptions>\n</CONFIG>\n";
        let old = Settings::read(text);
        assert_eq!((old.debug_info, old.optimization.as_str(), old.title.as_str()), (true, "1", "p"));
        assert_eq!(old.write(text).as_deref(), Some(text), "sem mudar nada, nada é escrito");
        let new = Settings {
            title: "Meu \"App\"".into(),
            target: "bin\\app".into(),
            unit_output: "bin/units".into(),
            platform: Platform::Win32,
            outputs: Vec::new(),
            graphical: true,
            has_icon: true,
            manifest: true,
            dpi: "True/PM_V2".into(),
            level: "requireAdministrator".into(),
            use_version: true,
            auto_build: true,
            version: [1, 2, 0, 15],
            texts: std::array::from_fn(|n| format!("texto {n} é & ©")),
            optimization: "3".into(),
            debug_info: false,
            checks: [true, false, true, true],
            custom: "-dRELEASE\n-Xs".into(),
            unit_paths: "a;b".into(),
            include_paths: "c".into(),
        };
        let text = new.write(text).unwrap();
        assert_eq!(Settings::read(&text), new, "{text}");
        assert!(text.contains("<ResourceType Value=\"res\"/>") && text.contains("<Icon Value=\"0\"/>"));
        assert_eq!(old.write(&text).map(|t| Settings::read(&t)), Some(old));
        assert_eq!(new.version_text(), "1.2.0.15");
    }
}
