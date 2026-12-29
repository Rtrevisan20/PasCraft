//! Model: as escolhas da pessoa sobre a aparência e o editor.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::pascraft_shortcuts::Shortcuts;

/// Uma cor em 0xRRGGBB. Nos arquivos, "#RRGGBB".
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb(pub u32);

impl Rgb {
    pub fn channels(self) -> [u8; 3] {
        let [_, r, g, b] = self.0.to_be_bytes();
        [r, g, b]
    }

    pub fn from_channels([r, g, b]: [u8; 3]) -> Self {
        Self(u32::from_be_bytes([0, r, g, b]))
    }

    /// Claridade percebida, de 0 a 1 (WCAG).
    pub fn luminance(self) -> f32 {
        let [r, g, b] = self.channels().map(|c| {
            let c = f32::from(c) / 255.0;
            if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
}

impl From<Rgb> for String {
    fn from(color: Rgb) -> Self {
        format!("#{:06X}", color.0)
    }
}

impl TryFrom<String> for Rgb {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let digits = text.strip_prefix('#').filter(|d| d.len() == 6);
        let valid = digits.filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()));
        valid
            .and_then(|d| u32::from_str_radix(d, 16).ok())
            .map(Rgb)
            .ok_or_else(|| format!("\"{text}\" não é uma cor como #2D2F32"))
    }
}

macro_rules! palette {
    ($($name:ident $group:literal $label:literal $dark:literal $light:literal $classic:literal)*) => {
        /// Todas as cores da IDE. A que falta em um arquivo vem do tema escuro.
        #[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct Palette {
            $(pub $name: Rgb,)*
        }

        impl Palette {
            pub const DARK: Self = Self { $($name: Rgb($dark),)* };
            pub const LIGHT: Self = Self { $($name: Rgb($light),)* };
            pub const CLASSIC: Self = Self { $($name: Rgb($classic),)* };

            /// Grupo, nome para mostrar e a cor.
            pub fn entries(&mut self) -> Vec<(&'static str, &'static str, &mut Rgb)> {
                vec![$(($group, $label, &mut self.$name),)*]
            }
        }
    };
}

palette! {
    //                  grupo      nome                   escuro   claro    azul
    background          "Editor"   "Fundo"                0x1B1E22 0xFFFFFF 0x000080
    current_line        "Editor"   "Linha do cursor"      0x24282E 0xF1F5FA 0x1414A0
    selection           "Editor"   "Seleção"              0x264F78 0xB5D7F5 0x3A5FC8
    caret               "Editor"   "Cursor"               0xFAFEFF 0x000000 0xFFFFFF
    line_number         "Editor"   "Número da linha"      0x707A86 0x7D8691 0x8C8CD0
    current_line_number "Editor"   "Número da linha atual" 0x5CC4F8 0x0B5FA5 0xFFFFFF
    execution           "Editor"   "Linha em execução"    0x5A4E22 0xFFE9A6 0x7A5A00
    code                "Código"   "Nomes e símbolos"     0xDBDBDB 0x24292F 0xFFFF55
    keyword             "Código"   "Palavras reservadas"  0x66CDFF 0x0B5FA5 0xFFFFFF
    number              "Código"   "Números"              0xB5CEA8 0x2E7D32 0x7CF0A0
    string              "Código"   "Textos"               0xD66A5C 0xA3352B 0x55FFFF
    comment             "Código"   "Comentários"          0x6A9955 0x4F7A3A 0xB0B0B0
    directive           "Código"   "Diretivas"            0x4D9CB3 0x1F7288 0x7CE07C
    routine             "Código"   "Rotinas no autocompletar" 0xC59AE0 0x7A3FB0 0xE0A8FF
    panel               "Janela"   "Painéis"              0x1A1D21 0xF8F9FB 0x14143C
    field               "Janela"   "Campos"               0x111316 0xFFFFFF 0x0A0A2E
    border              "Janela"   "Bordas"               0x32373E 0xD3D8DF 0x4A4A9A
    text                "Janela"   "Texto"                0xD9DDE3 0x1F2328 0xE6E6F5
    weak_text           "Janela"   "Texto secundário"     0x949DA8 0x5A6270 0xA9A9D6
    accent              "Janela"   "Destaque"             0x39A5EC 0x1769B5 0x5FD7E0
    primary             "Janela"   "Ação principal"       0xF8B73E 0xF0A020 0xFFD75F
    warning             "Janela"   "Avisos"               0xE5C07B 0x8A5A00 0xFFD75F
    error               "Janela"   "Erros"                0xF47067 0xC62F2A 0xFF7A70
}

impl Default for Palette {
    fn default() -> Self {
        Self::DARK
    }
}

impl Palette {
    pub fn is_dark(&self) -> bool {
        self.panel.luminance() < 0.18
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub colors: Palette,
}

/// Os temas que vêm com a IDE. O primeiro é o padrão.
pub const THEMES: [(&str, Palette); 3] =
    [("Escuro", Palette::DARK), ("Claro", Palette::LIGHT), ("Azul clássico", Palette::CLASSIC)];

pub const ZOOM: std::ops::RangeInclusive<f32> = 0.75..=2.0;
pub const FONT_SIZE: std::ops::RangeInclusive<f32> = 8.0..=36.0;
pub const LINE_HEIGHT: std::ops::RangeInclusive<f32> = 1.0..=2.0;
pub const MARGIN: std::ops::RangeInclusive<usize> = 20..=400;
pub const MINIMAP_WIDTH: std::ops::RangeInclusive<f32> = 60.0..=300.0;
pub const INDENT: std::ops::RangeInclusive<usize> = 1..=8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorOptions {
    /// Arquivo da fonte. None: JetBrains Mono, que vem com a IDE.
    pub font: Option<PathBuf>,
    pub font_size: f32,
    pub line_height: f32,
    pub line_numbers: bool,
    pub current_line: bool,
    /// Linha vertical na margem direita.
    pub show_margin: bool,
    pub margin: usize,
    /// Continua na linha de baixo o que passa da margem direita.
    pub wrap: bool,
    /// A barra ao lado das linhas que mudaram.
    pub line_changes: bool,
    pub minimap: bool,
    pub minimap_width: f32,
    /// Espaços de um Tab.
    pub indent: usize,
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            font: None,
            font_size: 14.0,
            line_height: 1.15,
            line_numbers: true,
            current_line: true,
            show_margin: false,
            margin: 100,
            wrap: false,
            line_changes: true,
            minimap: false,
            minimap_width: 110.0,
            indent: 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// Onde está o Lazarus, se a pessoa escolheu. None: a IDE procura.
    pub lazarus: Option<std::path::PathBuf>,
    /// Pastas onde procurar units em todos os projetos, como o Library Path do Delphi.
    pub library: Vec<std::path::PathBuf>,
    /// Nome do tema em uso.
    pub theme: String,
    /// Os temas criados ou importados pela pessoa.
    pub themes: Vec<Theme>,
    /// Tamanho de toda a janela.
    pub zoom: f32,
    /// Ao iniciar, abre o que estava aberto.
    pub reopen: bool,
    pub editor: EditorOptions,
    pub shortcuts: Shortcuts,
}

impl Default for Options {
    fn default() -> Self {
        let theme = THEMES[0].0.to_owned();
        Self {
            theme,
            themes: Vec::new(),
            lazarus: None,
            library: Vec::new(),
            zoom: 1.0,
            reopen: true,
            editor: EditorOptions::default(),
            shortcuts: Shortcuts::default(),
        }
    }
}

fn clamp<T: PartialOrd + Copy>(value: &mut T, range: &std::ops::RangeInclusive<T>) {
    if *value < *range.start() {
        *value = *range.start();
    } else if *value > *range.end() {
        *value = *range.end();
    }
}

impl Options {
    /// Um arquivo editado à mão não pode deixar a janela impossível de usar.
    pub fn fix(&mut self) {
        clamp(&mut self.zoom, &ZOOM);
        clamp(&mut self.editor.font_size, &FONT_SIZE);
        clamp(&mut self.editor.line_height, &LINE_HEIGHT);
        clamp(&mut self.editor.margin, &MARGIN);
        clamp(&mut self.editor.indent, &INDENT);
        clamp(&mut self.editor.minimap_width, &MINIMAP_WIDTH);
    }

    /// O tema em uso, se a pessoa pode mudar as cores dele.
    pub fn own_theme(&mut self) -> Option<&mut Theme> {
        self.themes.iter_mut().find(|t| t.name == self.theme)
    }

    pub fn palette(&self) -> Palette {
        let own = self.themes.iter().find(|t| t.name == self.theme).map(|t| t.colors);
        let built_in = || THEMES.iter().find(|t| t.0 == self.theme).map(|t| t.1);
        own.or_else(built_in).unwrap_or_default()
    }

    pub fn is_name_free(&self, name: &str) -> bool {
        !THEMES.iter().any(|t| t.0 == name) && !self.themes.iter().any(|t| t.name == name)
    }

    /// Acrescenta e passa a usar o tema. Um nome que já existe ganha um número.
    pub fn add_theme(&mut self, mut theme: Theme) {
        let base = match theme.name.trim() {
            "" => "Meu tema".to_owned(),
            name => name.to_owned(),
        };
        theme.name = base.clone();
        let mut number = 2;
        while !self.is_name_free(&theme.name) {
            theme.name = format!("{base} {number}");
            number += 1;
        }
        self.theme = theme.name.clone();
        self.themes.push(theme);
    }

    /// Exclui o tema em uso e volta ao padrão.
    pub fn remove_theme(&mut self) {
        self.themes.retain(|t| t.name != self.theme);
        self.theme = THEMES[0].0.to_owned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: Rgb, b: Rgb) -> f32 {
        let (a, b) = (a.luminance() + 0.05, b.luminance() + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn themes_are_readable() {
        for (name, p) in THEMES {
            for (what, front, back, least) in [
                ("texto", p.text, p.panel, 7.0),
                ("texto no campo", p.text, p.field, 7.0),
                ("texto secundário", p.weak_text, p.panel, 4.5),
                ("destaque", p.accent, p.panel, 4.5),
                ("aviso", p.warning, p.panel, 4.5),
                ("erro", p.error, p.panel, 4.5),
                ("nomes", p.code, p.background, 7.0),
                ("nomes na seleção", p.code, p.selection, 4.5),
                ("nomes na execução", p.code, p.execution, 4.5),
                ("palavras", p.keyword, p.background, 4.5),
                ("números", p.number, p.background, 4.5),
                ("textos", p.string, p.background, 3.8),
                ("comentários", p.comment, p.background, 3.8),
                ("diretivas", p.directive, p.background, 3.8),
                ("rotinas", p.routine, p.panel, 4.5),
                ("número da linha", p.line_number, p.background, 3.0),
            ] {
                let value = contrast(front, back);
                assert!(value >= least, "{name}, {what}: {value:.1}");
            }
        }
        assert!(Palette::DARK.is_dark() && Palette::CLASSIC.is_dark());
        assert!(!Palette::LIGHT.is_dark());
    }

    #[test]
    fn reads_partial_files() {
        let text = r##"{"theme":"Meu","zoom":9,"themes":[{"name":"Meu","colors":{"panel":"#010203"}}]}"##;
        let mut options: Options = serde_json::from_str(text).unwrap();
        options.fix();
        assert_eq!(options.zoom, 2.0);
        assert_eq!(options.palette().panel, Rgb(0x010203));
        assert_eq!(options.palette().text, Palette::DARK.text);
        assert_eq!(options.editor, EditorOptions::default());
        for bad in ["\"010203\"", "\"#12345\"", "\"#+12345\"", "\"#ççç\"", "7"] {
            assert!(serde_json::from_str::<Rgb>(bad).is_err(), "{bad}");
        }
        options.theme = "Sumiu".into();
        assert_eq!(options.palette(), Palette::DARK);
    }

    #[test]
    fn keeps_theme_names_unique() {
        let mut options = Options::default();
        for expected in ["Claro 2", "Claro 3"] {
            options.add_theme(Theme { name: "Claro".into(), colors: Palette::LIGHT });
            assert_eq!(options.theme, expected);
        }
        options.remove_theme();
        assert_eq!((options.theme.as_str(), options.themes.len()), ("Escuro", 1));
        assert!(options.own_theme().is_none(), "os temas da IDE não mudam");
    }
}
