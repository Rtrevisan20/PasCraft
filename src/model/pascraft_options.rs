//! Model: as escolhas da pessoa sobre a aparência e o editor.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::pascraft_layout::{Desk, Layout};
use super::pascraft_format::FormatOptions;
use super::pascraft_linux_targets::LinuxOptions;
use super::pascraft_shortcuts::Shortcuts;
use super::pascraft_templates::Template;
use super::pascraft_uses_order::UsesOptions;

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

macro_rules! more_palettes {
    ($($name:ident $omni:literal $dracula:literal $one_dark:literal $monokai:literal $nord:literal $github:literal)*) => {
        impl Palette {
            pub const OMNI: Self = Self { $($name: Rgb($omni),)* };
            pub const DRACULA: Self = Self { $($name: Rgb($dracula),)* };
            pub const ONE_DARK: Self = Self { $($name: Rgb($one_dark),)* };
            pub const MONOKAI: Self = Self { $($name: Rgb($monokai),)* };
            pub const NORD: Self = Self { $($name: Rgb($nord),)* };
            pub const GITHUB_LIGHT: Self = Self { $($name: Rgb($github),)* };
        }
    };
}

// Inspirados em temas do VS Code. As cores com pouco contraste foram clareadas ou escurecidas.
more_palettes! {
    //                  Omni     Dracula  One Dark Monokai  Nord     GitHub
    background          0x191622 0x282A36 0x282C34 0x272822 0x2E3440 0xFFFFFF
    current_line        0x201B2D 0x323543 0x2F343E 0x32332B 0x363D4B 0xF6F8FA
    selection           0x41414D 0x44475A 0x3E4451 0x49483E 0x434C5E 0xBBDFFF
    caret               0xE1E1E6 0xF8F8F2 0x61AFEF 0xF8F8F0 0xD8DEE9 0x044289
    line_number         0x6C5E93 0x6D77A0 0x737C8D 0x7E7D6E 0x717F9C 0x858C94
    current_line_number 0xE1E1E6 0xF8F8F2 0xC8CDD6 0xF8F8F2 0xE5E9F0 0x1F2328
    execution           0x4F4426 0x57512F 0x534A2C 0x5A5226 0x57503A 0xFFF1B8
    code                0xE1E1E6 0xF8F8F2 0xC8CDD6 0xF8F8F2 0xE5E9F0 0x1F2328
    keyword             0xFF79C6 0xFF79C6 0xC678DD 0xF9508A 0x81A1C1 0xCF222E
    number              0x78D1E1 0xBD93F9 0xD19A66 0xAE81FF 0xC295BA 0x0550AE
    string              0xE7DE79 0xF1FA8C 0x98C379 0xE6DB74 0xA3BE8C 0x0A3069
    comment             0x7F70A9 0x7A8BC0 0x7F8899 0x8D8973 0x8391AD 0x66707B
    directive           0x988BC7 0x8BE9FD 0x56B6C2 0x66D9EF 0x8FBCBB 0x8250DF
    routine             0x67E480 0x50FA7B 0x61AFEF 0xA6E22E 0x88C0D0 0x8250DF
    panel               0x15121E 0x21222C 0x21252B 0x1F201B 0x2A2F3A 0xF6F8FA
    field               0x0F0D15 0x191A21 0x1B1D23 0x171813 0x232831 0xFFFFFF
    border              0x332D41 0x424559 0x3A3F4B 0x3E3F37 0x434C5E 0xD0D7DE
    text                0xE1E1E6 0xF8F8F2 0xD7DAE0 0xF8F8F2 0xECEFF4 0x1F2328
    weak_text           0xA29BB5 0xA9AFCB 0x9DA5B4 0xABA998 0xAEB8CA 0x57606A
    accent              0x78D1E1 0x8BE9FD 0x61AFEF 0x66D9EF 0x88C0D0 0x0969DA
    primary             0xFF79C6 0xBD93F9 0x98C379 0xA6E22E 0xEBCB8B 0x1F883D
    warning             0xE7DE79 0xF1FA8C 0xE5C07B 0xE6DB74 0xEBCB8B 0x855D00
    error               0xE96379 0xFF6E6E 0xE8757E 0xFF6B8F 0xE58B94 0xC6222D
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub colors: Palette,
}

/// Os temas que vêm com a IDE. O primeiro é o padrão.
pub const THEMES: [(&str, Palette); 9] = [
    ("Escuro", Palette::DARK),
    ("Claro", Palette::LIGHT),
    ("Azul clássico", Palette::CLASSIC),
    ("Omni", Palette::OMNI),
    ("Dracula", Palette::DRACULA),
    ("One Dark", Palette::ONE_DARK),
    ("Monokai", Palette::MONOKAI),
    ("Nord", Palette::NORD),
    ("GitHub claro", Palette::GITHUB_LIGHT),
];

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
    /// O texto dos erros e avisos ao lado da linha. Só desenhado: não entra no arquivo.
    pub inline_problems: bool,
    /// Uma linha de cada `begin` até o `end` dele, com uma cor por nível.
    pub guides: bool,
    /// A declaração do nome em que o mouse parou.
    pub name_info: bool,
    /// A seta ao lado de `break`, `exit`, `raise` e outros, que diz para onde o programa vai.
    pub jumps: bool,
    /// O tamanho da lista do autocompletar: a largura e quantas linhas.
    pub list_width: f32,
    pub list_rows: usize,
    /// A caixa que recolhe uma rotina ou uma classe.
    pub folding: bool,
    /// `try` e Enter viram o bloco inteiro.
    pub templates: bool,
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
            inline_problems: true,
            guides: true,
            name_info: true,
            jumps: true,
            list_width: 560.0,
            list_rows: 10,
            folding: true,
            templates: true,
            minimap: false,
            minimap_width: 110.0,
            indent: 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// Pastas onde procurar units em todos os projetos, como o Library Path do Delphi.
    pub library: Vec<std::path::PathBuf>,
    /// Onde o último projeto foi criado, para sugerir no próximo.
    pub projects: Option<std::path::PathBuf>,
    /// Nome do tema em uso.
    pub theme: String,
    /// Os temas criados ou importados pela pessoa.
    pub themes: Vec<Theme>,
    /// Tamanho de toda a janela.
    pub zoom: f32,
    /// O menu e os botões na mesma linha, como no Delphi.
    pub one_line_bar: bool,
    /// O nome embaixo dos componentes que só aparecem no designer.
    pub icon_names: bool,
    /// A janela da compilação fecha sozinha no fim.
    pub close_compile: bool,
    /// Ao iniciar, abre o que estava aberto.
    pub reopen: bool,
    pub editor: EditorOptions,
    pub shortcuts: Shortcuts,
    pub uses: UsesOptions,
    pub format: FormatOptions,
    /// Os templates criados ou importados pela pessoa.
    pub templates: Vec<Template>,
    /// Onde fica cada painel, em todos os projetos.
    #[serde(deserialize_with = "layout_or_usual")]
    pub layout: Layout,
    /// O de depuração, desde a primeira vez que ele apareceu.
    /// Outro nome no arquivo: o guardado antes tinha as três partes em um painel só.
    #[serde(rename = "debugging_layout", deserialize_with = "layout_or_none")]
    pub debug_layout: Option<Layout>,
    /// Troca para o de depuração ao depurar, e volta no fim.
    pub follow_debugger: bool,
    /// O tamanho da janela de opções, se a pessoa o mudou.
    pub options_size: Option<(f32, f32)>,
    /// Onde os programas de Linux são executados.
    pub linux: LinuxOptions,
}

/// Um layout que esta versão não entende não pode levar junto as outras opções.
fn layout_or_usual<'de, D: serde::Deserializer<'de>>(source: D) -> Result<Layout, D::Error> {
    let value = serde_json::Value::deserialize(source)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

fn layout_or_none<'de, D: serde::Deserializer<'de>>(source: D) -> Result<Option<Layout>, D::Error> {
    let value = serde_json::Value::deserialize(source)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

impl Default for Options {
    fn default() -> Self {
        let theme = THEMES[0].0.to_owned();
        Self {
            theme,
            themes: Vec::new(),
            library: Vec::new(),
            projects: None,
            zoom: 1.0,
            one_line_bar: false,
            icon_names: true,
            close_compile: true,
            reopen: true,
            editor: EditorOptions::default(),
            shortcuts: Shortcuts::default(),
            uses: UsesOptions::default(),
            format: FormatOptions::default(),
            options_size: None,
            linux: LinuxOptions::default(),
            templates: Vec::new(),
            layout: Layout::default(),
            debug_layout: None,
            follow_debugger: true,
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
        self.layout.fix();
        self.debug_layout.iter_mut().for_each(Layout::fix);
        clamp(&mut self.zoom, &ZOOM);
        clamp(&mut self.editor.font_size, &FONT_SIZE);
        clamp(&mut self.editor.line_height, &LINE_HEIGHT);
        clamp(&mut self.editor.margin, &MARGIN);
        clamp(&mut self.editor.indent, &INDENT);
        clamp(&mut self.editor.minimap_width, &MINIMAP_WIDTH);
    }

    pub fn layout_of(&mut self, desk: Desk) -> &mut Layout {
        match desk {
            Desk::Edit => &mut self.layout,
            Desk::Debug => self.debug_layout.get_or_insert_with(Layout::debugging),
        }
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
        assert!(!Palette::LIGHT.is_dark() && !Palette::GITHUB_LIGHT.is_dark());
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
