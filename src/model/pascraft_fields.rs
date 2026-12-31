//! Model: os campos de uma tabela, que são componentes do formulário.

use serde::{Deserialize, Serialize};

/// Um campo que a tabela já tem. Sem componente, só existe a definição dele, em `FieldDefs`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FieldInfo {
    pub field: String,
    pub component: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub size: i32,
}

/// Um campo a criar.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewField {
    pub field: String,
    pub component: String,
    #[serde(rename = "type")]
    pub data_type: String,
    pub size: i32,
    /// Um de `KINDS`.
    pub kind: String,
    /// Só em um campo que vem de outra tabela: o campo desta que tem o código, a outra tabela, o
    /// campo dela que tem o mesmo código e o que aparece.
    pub keys: String,
    pub source: String,
    pub source_keys: String,
    pub result: String,
}

pub const DATA: &str = "fkData";
pub const LOOKUP: &str = "fkLookup";
/// O nome no FPC, o que aparece e o que quer dizer.
pub const KINDS: &[(&str, &str, &str)] = &[
    (DATA, "Dados", "Uma coluna da tabela."),
    ("fkCalculated", "Calculado", "O evento OnCalcFields da tabela dá o valor. Não é guardado."),
    (LOOKUP, "De outra tabela", "Mostra um campo de outra tabela, achado por um código."),
    (
        "fkInternalCalc",
        "Calculado e guardado",
        "O evento OnCalcFields dá o valor, que fica na tabela: serve para ordenar.",
    ),
];

/// O tipo no FPC, o que aparece e o tamanho inicial, que é zero onde não há um.
pub const TYPES: &[(&str, &str, i32)] = &[
    ("ftString", "Texto (String)", 50),
    ("ftInteger", "Número inteiro (Integer)", 0),
    ("ftLargeint", "Inteiro grande (Largeint)", 0),
    ("ftSmallint", "Inteiro pequeno (Smallint)", 0),
    ("ftCurrency", "Dinheiro (Currency)", 0),
    ("ftFloat", "Número com casas (Float)", 0),
    ("ftBCD", "Decimal exato (BCD)", 2),
    ("ftFMTBcd", "Decimal exato grande (FMTBcd)", 2),
    ("ftDate", "Data (Date)", 0),
    ("ftDateTime", "Data e hora (DateTime)", 0),
    ("ftTime", "Hora (Time)", 0),
    ("ftBoolean", "Sim ou não (Boolean)", 0),
    ("ftAutoInc", "Numeração automática (AutoInc)", 0),
    ("ftMemo", "Texto longo (Memo)", 0),
    ("ftBlob", "Arquivo ou imagem (Blob)", 0),
    ("ftWideString", "Texto Unicode (WideString)", 50),
];

/// O tamanho inicial de um tipo. Zero: ele não tem tamanho.
pub fn default_size(data_type: &str) -> i32 {
    TYPES.iter().find(|t| t.0 == data_type).map_or(0, |t| t.2)
}

/// `TStringField`, `TIntegerField`...
pub fn is_field(class: &str) -> bool {
    class.len() > 6 && class.starts_with('T') && class.ends_with("Field")
}

/// O que sobra de um texto em um identificador do Pascal, sem os acentos.
fn identifier(text: &str) -> String {
    const PLAIN: &[(&str, char)] =
        &[("áàâãä", 'a'), ("éèêë", 'e'), ("íìîï", 'i'), ("óòôõö", 'o'), ("úùûü", 'u'), ("ç", 'c'), ("ñ", 'n')];
    let plain = |c: char| {
        let low = c.to_lowercase().next().unwrap_or(c);
        let found = PLAIN.iter().find(|(from, _)| from.contains(low)).map_or(c, |(_, to)| *to);
        if c.is_uppercase() { found.to_ascii_uppercase() } else { found }
    };
    text.chars().map(plain).filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect()
}

/// O nome do componente de um campo: o da tabela e o do campo juntos, com um número se já existe.
pub fn component_name(table: &str, field: &str, taken: impl Fn(&str) -> bool) -> String {
    free_name(&format!("{table}{}", identifier(field)), taken)
}

fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let numbered = (2..).map(|n| format!("{name}{n}"));
    std::iter::once(name.to_owned()).chain(numbered).find(|n| !taken(n)).unwrap_or_default()
}

/// O que impede de criar o campo. `taken`: os nomes dos componentes do formulário.
pub fn problem(new: &NewField, fields: &[FieldInfo], taken: impl Fn(&str) -> bool) -> Option<String> {
    let name = new.field.trim();
    let same = |f: &&FieldInfo| f.field.to_lowercase() == name.to_lowercase() && !f.component.is_empty();
    let component = new.component.trim();
    let valid = identifier(component) == component && !component.starts_with(|c: char| c.is_ascii_digit());
    let text = if name.is_empty() {
        "Diga o nome do campo.".to_owned()
    } else if fields.iter().any(|f| same(&f)) {
        format!("Esta tabela já tem o campo {name}.")
    } else if component.is_empty() || !valid {
        "O nome do componente só pode ter letras sem acento, números e _, e não começa com número.".to_owned()
    } else if taken(component) {
        format!("Já existe um componente com o nome {component}.")
    } else if new.data_type.is_empty() {
        "Escolha o tipo do campo.".to_owned()
    } else if default_size(&new.data_type) > 0 && new.size <= 0 {
        "Diga o tamanho do campo.".to_owned()
    } else if new.kind == LOOKUP
        && [&new.keys, &new.source, &new.source_keys, &new.result].iter().any(|text| text.is_empty())
    {
        "Preencha as quatro ligações com a outra tabela.".to_owned()
    } else {
        return None;
    };
    Some(text)
}

/// O texto entre aspas de uma linha do .lfm, como `'Pre'#231'o'`.
fn unquote(value: &str) -> String {
    let mut result = String::new();
    let mut rest = value.trim();
    while let Some(first) = rest.chars().next() {
        if first == '\'' {
            let Some(end) = rest[1..].find('\'') else { break };
            result += &rest[1..=end];
            rest = &rest[end + 2..];
            // Duas aspas seguidas são uma aspa do texto
            if rest.starts_with('\'') {
                result.push('\'');
            }
        } else if first == '#' {
            let digits = rest[1..].find(|c: char| !c.is_ascii_digit()).map_or(rest.len(), |n| n + 1);
            result.extend(rest[1..digits].parse().ok().and_then(char::from_u32));
            rest = &rest[digits..];
        } else {
            break;
        }
    }
    result
}

fn quote(text: &str) -> String {
    let mut result = String::from("'");
    for c in text.chars() {
        match c {
            '\'' => result += "''",
            c if c.is_ascii() => result.push(c),
            c => result += &format!("'#{}'", c as u32),
        }
    }
    result.push('\'');
    // Sem pedaços vazios no começo e no fim
    let result = result.strip_prefix("''#").map(|r| format!("#{r}")).unwrap_or(result);
    result.strip_suffix("''").filter(|r| r.ends_with(|c: char| c.is_ascii_digit())).map(str::to_owned).unwrap_or(result)
}

/// Campos copiados, prontos para entrar em `table`: o nome dela vem antes do de cada um, e um nome
/// repetido ganha um número. None se o texto não é só de campos.
pub fn adapt(text: &str, table: &str, fields: &[FieldInfo], taken: impl Fn(&str) -> bool) -> Option<String> {
    let blocks = super::pascraft_lfm::blocks(text)?;
    if !blocks.iter().all(|(class, _)| is_field(class)) {
        return None;
    }
    let mut names: Vec<String> = fields.iter().map(|f| f.field.to_lowercase()).collect();
    let mut components: Vec<String> = Vec::new();
    let mut result = String::new();
    let mut lines = text.lines().map(str::trim_end).filter(|l| !l.is_empty()).peekable();
    for (class, _) in blocks {
        let mut block = Vec::new();
        for line in lines.by_ref() {
            block.push(line.to_owned());
            if line == "end" {
                break;
            }
        }
        let at = block.iter().position(|l| l.trim_start().starts_with("FieldName = "));
        let old = at.map(|at| unquote(block[at].split_once(" = ").unwrap_or_default().1)).unwrap_or_default();
        let name = free_name(&old, |n| names.contains(&n.to_lowercase()));
        let used = |n: &str| taken(n) || components.contains(&n.to_lowercase());
        let component = component_name(table, &name, used);
        names.push(name.to_lowercase());
        components.push(component.to_lowercase());
        block[0] = format!("object {component}: {class}");
        if let Some(at) = at {
            block[at] = format!("  FieldName = {}", quote(&name));
        }
        result += &block.join("\r\n");
        result += "\r\n";
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_component_after_the_table() {
        let taken = |n: &str| n.eq_ignore_ascii_case("ItensNome");
        assert_eq!(component_name("Itens", "teste", taken), "Itensteste");
        assert_eq!(component_name("Itens", "Preço de Custo", taken), "ItensPrecodeCusto");
        assert_eq!(component_name("Itens", "nome", taken), "Itensnome2");
    }

    #[test]
    fn says_what_is_missing() {
        let fields = [FieldInfo { field: "Preço".into(), component: "TPreco".into(), ..Default::default() }];
        let mut new = NewField { kind: DATA.into(), ..Default::default() };
        let mut check = |change: fn(&mut NewField), text: &str| {
            change(&mut new);
            let found = problem(&new, &fields, |n| n == "Form1").unwrap_or_default();
            assert!(found.contains(text) && found.is_empty() == text.is_empty(), "{found}");
        };
        check(|_| {}, "nome do campo");
        check(|n| n.field = "PREÇO".into(), "já tem o campo");
        check(|n| (n.field, n.component) = ("Nome".into(), "1x".into()), "não começa");
        check(|n| n.component = "Form1".into(), "Já existe");
        check(|n| n.component = "TNome".into(), "tipo");
        check(|n| n.data_type = "ftString".into(), "tamanho");
        check(|n| n.size = 5, "");
        check(|n| n.kind = LOOKUP.into(), "ligações");
    }

    #[test]
    fn copied_fields_take_the_new_table() {
        let text = "object ATeste: TStringField\r\n  DisplayLabel = 'x'\r\n  FieldName = 'Pre'#231'o'\r\nend\r\n\
                    object AOutro: TIntegerField\r\n  FieldName = 'Id'\r\nend\r\n";
        let fields = [FieldInfo { field: "Preço".into(), ..Default::default() }];
        let new = adapt(text, "B", &fields, |n| n == "BId").unwrap();
        assert_eq!(
            new,
            "object BPreco2: TStringField\r\n  DisplayLabel = 'x'\r\n  FieldName = 'Pre'#231'o2'\r\nend\r\n\
             object BId2: TIntegerField\r\n  FieldName = 'Id'\r\nend\r\n"
        );
        assert_eq!(adapt("object B: TButton\r\nend\r\n", "B", &[], |_| false), None);
        for text in ["é", "a'b", "çã", "aço", ""] {
            assert_eq!(unquote(&quote(text)), text, "{}", quote(text));
        }
    }
}
