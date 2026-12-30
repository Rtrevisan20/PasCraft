//! Model: os atalhos de teclado, os padrões e os que a pessoa mudou.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Uma tecla com seus modificadores. O nome da tecla é o do egui: "F9", "S", "Up".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (on, name) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            if on {
                f.write_str(name)?;
            }
        }
        f.write_str(&self.key)
    }
}

impl FromStr for Chord {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let mut chord = Self { ctrl: false, alt: false, shift: false, key: String::new() };
        let mut rest = text;
        loop {
            let (flag, after) = if let Some(after) = rest.strip_prefix("Ctrl+") {
                (&mut chord.ctrl, after)
            } else if let Some(after) = rest.strip_prefix("Alt+") {
                (&mut chord.alt, after)
            } else if let Some(after) = rest.strip_prefix("Shift+") {
                (&mut chord.shift, after)
            } else {
                break;
            };
            *flag = true;
            rest = after;
        }
        chord.key = rest.to_owned();
        if rest.is_empty() { Err(()) } else { Ok(chord) }
    }
}

/// Teclas do editor de texto, que não podem virar atalhos de outra coisa.
const EDITOR: &[&str] = &[
    "A", "C", "V", "X", "Y", "Z", "Left", "Right", "Home", "End", "Backspace", "Delete", "Insert",
];

impl Chord {
    /// Para a tela: as setas e o espaço são mais claros assim.
    pub fn label(&self) -> String {
        let key = match self.key.as_str() {
            "Up" => "↑",
            "Down" => "↓",
            "Left" => "←",
            "Right" => "→",
            "Space" => "Espaço",
            "Plus" => "+",
            "Minus" => "-",
            "Backslash" => "\\",
            "Slash" => "/",
            "OpenBracket" => "[",
            "CloseBracket" => "]",
            key => key,
        };
        Self { key: key.to_owned(), ..self.clone() }.to_string()
    }

    /// Por que não pode ser um atalho.
    pub fn problem(&self) -> Option<String> {
        let function = self.key.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
        if !function && !self.ctrl && !self.alt {
            return Some("Use Ctrl, Alt ou uma tecla de F1 a F12.".into());
        }
        let system = self.alt && !self.ctrl && self.key == "F4";
        // Com Shift, o A é da busca de units, como no Delphi
        let editor = EDITOR.contains(&self.key.as_str()) && !(self.shift && self.key == "A");
        if self.ctrl && !self.alt && editor || system {
            return Some(format!("{} já é usado pelo editor ou pelo Windows.", self.label()));
        }
        None
    }
}

macro_rules! shortcuts {
    ($($name:ident $group:literal $label:literal $delphi:literal $lazarus:literal $code:literal)*) => {
        /// O que se pode fazer pelo teclado.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Shortcut {
            $($name,)*
        }

        impl Shortcut {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            /// Nome no arquivo de opções.
            pub fn id(self) -> &'static str {
                match self { $(Self::$name => stringify!($name),)* }
            }

            pub fn group(self) -> &'static str {
                match self { $(Self::$name => $group,)* }
            }

            pub fn label(self) -> &'static str {
                match self { $(Self::$name => $label,)* }
            }

            fn default_chord(self, style: Style) -> &'static str {
                match (self, style) {
                    $((Self::$name, Style::Delphi) => $delphi,
                    (Self::$name, Style::Lazarus) => $lazarus,
                    (Self::$name, Style::VsCode) => $code,)*
                }
            }
        }
    };
}

shortcuts! {
    //             grupo        nome                                  Delphi            Lazarus           VS Code
    NewProject     "Arquivo"    "Novo projeto"                         "Ctrl+Shift+N"    "Ctrl+Shift+N"    "Ctrl+Shift+N"
    NewUnit        "Arquivo"    "Nova unit"                            "Ctrl+N"          "Ctrl+N"          "Ctrl+N"
    NewForm        "Arquivo"    "Novo formulário"                      "Ctrl+Alt+N"      "Ctrl+Alt+N"      "Ctrl+Alt+N"
    Open           "Arquivo"    "Abrir"                                "Ctrl+O"          "Ctrl+O"          "Ctrl+O"
    Save           "Arquivo"    "Salvar"                               "Ctrl+S"          "Ctrl+S"          "Ctrl+S"
    SaveAll        "Arquivo"    "Salvar tudo"                          "Ctrl+Shift+S"    "Ctrl+Shift+S"    "Ctrl+Shift+S"
    Close          "Arquivo"    "Fechar o arquivo"                     "Ctrl+F4"         "Ctrl+W"          "Ctrl+W"
    ToggleForm     "Arquivo"    "Trocar entre código e formulário"     "F12"             "F12"             "Shift+F12"
    OnlyEditor     "Arquivo"    "Mostrar só o editor"                  "Ctrl+Shift+F12"  "Ctrl+Shift+F12"  "Ctrl+Shift+F12"
    Split          "Arquivo"    "Dividir o editor"                     "Ctrl+Backslash"  "Ctrl+Backslash"  "Ctrl+Backslash"
    Packages       "Arquivo"    "Pacotes"                              ""                ""                ""
    Options        "Arquivo"    "Opções"                               ""                ""                "Ctrl+Comma"
    ProjectOptions "Arquivo"    "Opções do projeto"                    "Ctrl+Shift+F11"  "Ctrl+Shift+F11"  ""
    Compile        "Executar"   "Compilar"                             "Ctrl+F9"         "Ctrl+F9"         "Ctrl+Shift+B"
    Build          "Executar"   "Compilar tudo"                        "Shift+F9"        "Shift+F9"        "Ctrl+Alt+B"
    Debug          "Executar"   "Depurar ou continuar"                 "F9"              "F9"              "F5"
    Run            "Executar"   "Executar sem o depurador"             "Ctrl+Shift+F9"   "Ctrl+Shift+F9"   "Ctrl+F5"
    Stop           "Executar"   "Parar"                                "Ctrl+F2"         "Ctrl+F2"         "Shift+F5"
    Pause          "Executar"   "Pausar"                               ""                ""                "F6"
    StepOver       "Executar"   "Próxima linha"                        "F8"              "F8"              "F10"
    StepInto       "Executar"   "Entrar na rotina"                     "F7"              "F7"              "F11"
    StepOut        "Executar"   "Sair da rotina"                       "Shift+F8"        "Shift+F8"        "Shift+F11"
    RunToCursor    "Executar"   "Continuar até o cursor"               "F4"              "F4"              "Ctrl+F10"
    Breakpoint     "Executar"   "Ponto de parada"                      "F5"              "F5"              "F9"
    Find           "Código"     "Procurar"                             "Ctrl+F"          "Ctrl+F"          "Ctrl+F"
    FindNext       "Código"     "Procurar o próximo"                   "F3"              "F3"              "F3"
    FindPrevious   "Código"     "Procurar o anterior"                  "Shift+F3"        "Shift+F3"        "Shift+F3"
    Replace        "Código"     "Substituir"                           "Ctrl+R"          "Ctrl+R"          "Ctrl+H"
    FindInProject  "Código"     "Procurar no projeto"                  "Ctrl+Shift+F"    "Ctrl+Shift+F"    "Ctrl+Shift+F"
    Complete       "Código"     "Autocompletar"                        "Ctrl+Space"      "Ctrl+Space"      "Ctrl+Space"
    Template       "Código"     "Inserir um template"                  "Ctrl+J"          "Ctrl+J"          "Ctrl+J"
    Format         "Código"     "Formatar o código"                    "Ctrl+D"          "Ctrl+D"          "Alt+Shift+F"
    Declaration    "Código"     "Ir para a declaração"                 "Alt+Up"          "Alt+Up"          "F12"
    Counterpart    "Código"     "Ir entre a declaração e o corpo"      "Ctrl+Shift+Up"   "Ctrl+Shift+Up"   "Ctrl+Shift+Up"
    FindUnit       "Código"     "Procurar unit"                        "Ctrl+Shift+A"    "Ctrl+Shift+A"    "Ctrl+Shift+A"
    UseUnit        "Código"     "Usar unit do projeto"                 "Alt+F11"         "Alt+F11"         "Alt+F11"
    OrganizeUses   "Código"     "Organizar o uses"                     "Ctrl+Shift+U"    "Ctrl+Shift+U"    "Ctrl+Shift+U"
    Comment        "Código"     "Comentar ou descomentar"              "Ctrl+Slash"      "Ctrl+Slash"      "Ctrl+Slash"
    Fold           "Código"     "Recolher ou abrir a rotina"           "Ctrl+Shift+K"    "Ctrl+Shift+K"    "Ctrl+Shift+OpenBracket"
    FoldAll        "Código"     "Recolher ou abrir todas"              ""                ""                ""
    Back           "Código"     "Voltar"                               "Alt+Left"        "Alt+Left"        "Alt+Left"
    Bigger         "Código"     "Aumentar a letra"                     "Ctrl+Plus"       "Ctrl+Plus"       "Ctrl+Plus"
    Smaller        "Código"     "Diminuir a letra"                     "Ctrl+Minus"      "Ctrl+Minus"      "Ctrl+Minus"
    NormalSize     "Código"     "Tamanho normal da letra"              "Ctrl+0"          "Ctrl+0"          "Ctrl+0"
    PanelProject   "Painéis"    "Projeto"                              "Ctrl+Alt+F11"    "Ctrl+Alt+F11"    "Ctrl+Shift+E"
    PanelStructure "Painéis"    "Estrutura"                            "Alt+Shift+F11"   "Alt+Shift+F11"   "Alt+Shift+F11"
    PanelInspector "Painéis"    "Inspetor"                             "F11"             "F11"             "F4"
    PanelPalette   "Painéis"    "Componentes"                          "Ctrl+Alt+P"      "Ctrl+Alt+P"      "Ctrl+Alt+P"
    PanelMessages  "Painéis"    "Mensagens"                            "Ctrl+Alt+M"      "Ctrl+Alt+M"      "Ctrl+Shift+M"
    PanelSearch    "Painéis"    "Resultados"                           "Ctrl+Alt+F"      "Ctrl+Alt+F"      "Ctrl+Alt+F"
    PanelVariables "Painéis"    "Variáveis locais"                     "Ctrl+Alt+L"      "Ctrl+Alt+L"      "Ctrl+Alt+L"
    PanelStack     "Painéis"    "Pilha de chamadas"                    "Ctrl+Alt+S"      "Ctrl+Alt+S"      "Ctrl+Alt+S"
    PanelWatches   "Painéis"    "Expressões"                           "Ctrl+Alt+W"      "Ctrl+Alt+W"      "Ctrl+Alt+W"
}

/// Os conjuntos prontos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    #[default]
    Delphi,
    Lazarus,
    VsCode,
}

impl Style {
    /// Os conjuntos e o nome deles na tela.
    pub const ALL: [(Self, &str); 3] =
        [(Self::Delphi, "Delphi"), (Self::Lazarus, "Lazarus"), (Self::VsCode, "VS Code")];
}

/// Uma segunda tecla para a mesma ação, enquanto ninguém mais a usa.
const EXTRA: &[(Shortcut, &str)] = &[
    (Shortcut::Counterpart, "Ctrl+Shift+Down"),
    // O PowerToys Peek fica com o Ctrl+Espaço antes de ele chegar aqui
    (Shortcut::Complete, "Ctrl+Shift+Space"),
    // No Delphi e no Lazarus: abrir um projeto
    (Shortcut::Open, "Ctrl+F11"),
    (Shortcut::Close, "Ctrl+W"),
    // O + sem Shift, em muitos teclados
    (Shortcut::Bigger, "Ctrl+Equals"),
];

/// O conjunto escolhido e as mudanças da pessoa. Um nome desconhecido no arquivo é ignorado.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    pub style: Style,
    /// Vazio: a ação ficou sem atalho.
    changed: BTreeMap<String, String>,
}

impl Shortcuts {
    pub fn styled(style: Style) -> Self {
        Self { style, changed: BTreeMap::new() }
    }

    pub fn is_changed(&self) -> bool {
        !self.changed.is_empty()
    }

    pub fn chord(&self, shortcut: Shortcut) -> Option<Chord> {
        let changed = self.changed.get(shortcut.id()).map(String::as_str);
        changed.unwrap_or_else(|| shortcut.default_chord(self.style)).parse().ok()
    }

    /// O atalho para mostrar, ou nada.
    pub fn label(&self, shortcut: Shortcut) -> String {
        self.chord(shortcut).map(|c| c.label()).unwrap_or_default()
    }

    /// A ação de uma combinação. A comparação é exata: Ctrl+Shift+S não é Ctrl+S.
    pub fn find(&self, chord: &Chord) -> Option<Shortcut> {
        let own = Shortcut::ALL.iter().find(|s| self.chord(**s).as_ref() == Some(chord)).copied();
        own.or_else(|| {
            let extra = EXTRA.iter().find(|(_, text)| text.parse().as_ref() == Ok(chord))?.0;
            // Quem trocou o atalho não espera que o antigo ainda funcione
            (!self.changed.contains_key(extra.id())).then_some(extra)
        })
    }

    /// Troca ou remove um atalho. Devolve a ação que usava a mesma combinação, e a perdeu.
    pub fn set(&mut self, shortcut: Shortcut, chord: Option<Chord>) -> Option<Shortcut> {
        let taken = Shortcut::ALL
            .iter()
            .copied()
            .find(|s| *s != shortcut && chord.is_some() && self.chord(*s) == chord);
        if let Some(taken) = taken {
            self.store(taken, String::new());
        }
        self.store(shortcut, chord.map(|c| c.to_string()).unwrap_or_default());
        taken
    }

    /// Só guarda o que é diferente do conjunto.
    fn store(&mut self, shortcut: Shortcut, text: String) {
        if text == shortcut.default_chord(self.style) {
            self.changed.remove(shortcut.id());
        } else {
            self.changed.insert(shortcut.id().to_owned(), text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(text: &str) -> Chord {
        text.parse().unwrap()
    }

    #[test]
    fn defaults_are_valid_and_unique() {
        for (style, _) in Style::ALL {
            let shortcuts = Shortcuts::styled(style);
            for shortcut in Shortcut::ALL {
                let text = shortcut.default_chord(style);
                let Some(chord) = shortcuts.chord(*shortcut) else {
                    assert_eq!(text, "");
                    continue;
                };
                assert_eq!(chord.to_string(), text);
                assert_eq!(chord.problem(), None, "{text}");
                assert_eq!(shortcuts.find(&chord), Some(*shortcut), "{text} repetido");
            }
        }
    }

    #[test]
    fn changes_and_conflicts() {
        let mut shortcuts = Shortcuts::default();
        assert_eq!(shortcuts.find(&chord("Ctrl+Shift+S")), Some(Shortcut::SaveAll));
        assert_eq!(shortcuts.find(&chord("Ctrl+Alt+Q")), None);
        assert_eq!(shortcuts.find(&chord("Ctrl+Equals")), Some(Shortcut::Bigger));
        assert_eq!(shortcuts.set(Shortcut::Run, Some(chord("F9"))), Some(Shortcut::Debug));
        assert_eq!(shortcuts.find(&chord("F9")), Some(Shortcut::Run));
        assert_eq!(shortcuts.chord(Shortcut::Debug), None);
        // Uma tecla extra cede a quem a escolheu
        shortcuts.set(Shortcut::Packages, Some(chord("Ctrl+Equals")));
        assert_eq!(shortcuts.find(&chord("Ctrl+Equals")), Some(Shortcut::Packages));
        // Voltar ao padrão não deixa rastro
        shortcuts.set(Shortcut::Packages, None);
        shortcuts.set(Shortcut::Run, Some(chord("Ctrl+Shift+F9")));
        shortcuts.set(Shortcut::Debug, Some(chord("F9")));
        assert!(!shortcuts.is_changed());
    }

    #[test]
    fn refuses_keys_that_type_or_edit() {
        for bad in ["S", "Shift+S", "Ctrl+C", "Ctrl+Shift+Z", "Ctrl+Left", "Alt+F4", "Space"] {
            assert!(chord(bad).problem().is_some(), "{bad}");
        }
        for good in ["F2", "Shift+F2", "Alt+C", "Ctrl+Alt+C", "Ctrl+Up"] {
            assert!(chord(good).problem().is_none(), "{good}");
        }
        assert_eq!(chord("Ctrl+Plus").label(), "Ctrl++");
    }

    #[test]
    fn ignores_unknown_entries() {
        let text = r#"{"style":"VsCode","changed":{"Futuro":"F1","Save":"Ctrl+","Stop":"F2"}}"#;
        let shortcuts: Shortcuts = serde_json::from_str(text).unwrap();
        assert_eq!(shortcuts.find(&chord("F1")), None);
        assert_eq!(shortcuts.chord(Shortcut::Save), None);
        assert_eq!(shortcuts.find(&chord("F2")), Some(Shortcut::Stop));
        assert_eq!(shortcuts.find(&chord("F5")), Some(Shortcut::Debug));
    }
}
