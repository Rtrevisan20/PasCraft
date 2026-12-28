//! Model: mantém a declaração do formulário no .pas igual aos componentes do .lfm.
//!
//! Só mexe nos campos dos componentes que mudaram e na lista de units; o resto do código
//! fica como está.

use std::ops::Range;

use super::pascraft_design::Component;
use super::pascraft_highlight::{Kind, Language, State, tokens};

struct Token<'a> {
    text: &'a str,
    range: Range<usize>,
}

impl Token<'_> {
    fn is(&self, word: &str) -> bool {
        self.text.eq_ignore_ascii_case(word)
    }
}

fn code_tokens(source: &str) -> Vec<Token<'_>> {
    let mut result = Vec::new();
    let mut state = State::Code;
    let mut offset = 0;
    for line in source.split('\n') {
        let (list, next) = tokens(line, state, Language::Pascal);
        for (range, kind) in list {
            if !matches!(kind, Kind::Comment | Kind::Directive) {
                let range = offset + range.start..offset + range.end;
                result.push(Token { text: &source[range.clone()], range });
            }
        }
        state = next;
        offset += line.len() + 1;
    }
    result
}

struct Field {
    names: Vec<Range<usize>>,
    class: String,
    /// Da primeira letra ao ponto e vírgula.
    range: Range<usize>,
}

struct FormClass {
    /// Fim do cabeçalho `TForm1 = class(TForm)`.
    header_end: usize,
    fields: Vec<Field>,
}

/// Campos publicados: os que vêm antes de qualquer método ou seção.
fn find_class(tokens: &[Token], class: &str) -> Option<FormClass> {
    let start = tokens.windows(4).position(|w| {
        w[0].is(class) && w[1].text == "=" && w[2].is("class") && w[3].text == "("
    })?;
    let mut at = start + 4 + tokens[start + 4..].iter().position(|t| t.text == ")")? + 1;
    let header_end = tokens[at - 1].range.end;
    let mut fields = Vec::new();
    while let Some(first) = tokens.get(at) {
        let end = tokens[at..].iter().position(|t| t.text == ";").map(|end| at + end);
        let Some(end) = end else { break };
        let colon = tokens[at..end].iter().position(|t| t.text == ":").map(|c| at + c);
        let Some(colon) = colon else { break };
        let names: Vec<_> = tokens[at..colon].iter().filter(|t| t.text != ",").collect();
        // "procedure X(Sender: TObject);" também tem dois pontos
        let plain = names.len() * 2 - 1 == colon - at
            && names.iter().all(|t| t.text.starts_with(|c: char| c.is_alphabetic() || c == '_'));
        if !plain {
            break;
        }
        fields.push(Field {
            names: names.iter().map(|t| t.range.clone()).collect(),
            class: tokens[colon + 1..end].iter().map(|t| t.text).collect(),
            range: first.range.start..tokens[end].range.end,
        });
        at = end + 1;
    }
    Some(FormClass { header_end, fields })
}

/// Aplica as trocas de trás para a frente, para as posições continuarem valendo.
fn apply(source: &str, mut changes: Vec<(Range<usize>, String)>) -> String {
    changes.sort_by_key(|(range, _)| std::cmp::Reverse((range.start, range.end)));
    let mut result = source.to_owned();
    for (range, text) in changes {
        result.replace_range(range, &text);
    }
    result
}

/// A linha inteira, se só houver espaços em volta do trecho.
fn whole_line(source: &str, range: &Range<usize>) -> Range<usize> {
    let start = source[..range.start].rfind('\n').map_or(0, |at| at + 1);
    let end = source[range.end..].find('\n').map_or(source.len(), |at| range.end + at + 1);
    let alone = source[start..range.start].trim().is_empty()
        && source[range.end..end].trim().is_empty();
    if alone { start..end } else { range.clone() }
}

fn add_units(source: &str, units: &[&str]) -> String {
    let tokens = code_tokens(source);
    let Some(interface) = tokens.iter().position(|t| t.is("interface")) else {
        return source.to_owned();
    };
    let uses = tokens.get(interface + 1).filter(|t| t.is("uses"));
    let end = tokens[interface..].iter().find(|t| t.text == ";");
    let listed = |unit: &str| {
        end.is_some_and(|end| {
            tokens[interface..]
                .iter()
                .take_while(|t| t.range.start < end.range.start)
                .any(|t| t.is(unit))
        })
    };
    let mut missing: Vec<&str> = Vec::new();
    for unit in units {
        if !unit.is_empty() && !(uses.is_some() && listed(unit)) && !missing.contains(unit) {
            missing.push(unit);
        }
    }
    if missing.is_empty() {
        return source.to_owned();
    }
    let list = missing.join(", ");
    match (uses, end) {
        (Some(_), Some(end)) => {
            apply(source, vec![(end.range.start..end.range.start, format!(", {list}"))])
        }
        _ => {
            let at = tokens[interface].range.end;
            apply(source, vec![(at..at, format!("\n\nuses\n  {list};"))])
        }
    }
}

/// Leva para o código a diferença entre os componentes de antes e de agora.
/// Devolve None se a classe do formulário não está nesta unit.
pub fn sync_fields(
    source: &str,
    form_class: &str,
    old: &[Component],
    new: &[Component],
) -> Option<String> {
    let named = |list: &[Component], c: &Component| {
        list.iter().any(|o| o.name.eq_ignore_ascii_case(&c.name))
    };
    let mut added: Vec<&Component> = new.iter().filter(|c| !named(old, c)).collect();
    let mut removed: Vec<&Component> = old.iter().filter(|c| !named(new, c)).collect();

    let tokens = code_tokens(source);
    let class = find_class(&tokens, form_class)?;
    let find = |name: &str| {
        class.fields.iter().find_map(|field| {
            let index =
                field.names.iter().position(|r| source[r.clone()].eq_ignore_ascii_case(name));
            index.map(|index| (field, index))
        })
    };
    let mut changes = Vec::new();

    // Trocar o nome mantém a declaração no lugar
    if let ([before], [after]) = (removed.as_slice(), added.as_slice())
        && before.class == after.class
        && let Some((field, index)) = find(&before.name)
    {
        changes.push((field.names[index].clone(), after.name.clone()));
        added.clear();
        removed.clear();
    }

    let gone = |range: &Range<usize>| {
        removed.iter().any(|c| source[range.clone()].eq_ignore_ascii_case(&c.name))
    };
    for field in &class.fields {
        let left: Vec<&str> =
            field.names.iter().filter(|r| !gone(r)).map(|r| &source[r.clone()]).collect();
        if left.is_empty() {
            changes.push((whole_line(source, &field.range), String::new()));
        } else if left.len() < field.names.len() {
            changes.push((field.range.clone(), format!("{}: {};", left.join(", "), field.class)));
        }
    }
    let lines: String = added
        .iter()
        .filter(|c| find(&c.name).is_none())
        .map(|c| format!("\n    {}: {};", c.name, c.class))
        .collect();
    if !lines.is_empty() {
        // Depois do último campo que fica, para não cair dentro de um trecho apagado
        let at = class
            .fields
            .iter()
            .rfind(|f| f.names.iter().any(|r| !gone(r)))
            .map_or(class.header_end, |f| f.range.end);
        changes.push((at..at, lines));
    }
    let result = apply(source, changes);
    let units: Vec<&str> = added.iter().map(|c| c.unit.as_str()).collect();
    Some(add_units(&result, &units))
}

/// Depois do último campo ou método publicado.
fn declaration_place(source: &str, tokens: &[Token], class: &FormClass) -> usize {
    let start = class.fields.last().map_or(class.header_end, |f| f.range.end);
    let mut place = start;
    let mut depth = 0;
    for token in tokens.iter().filter(|t| t.range.start >= start) {
        let stops = ["private", "protected", "public", "published", "strict", "end"];
        if depth == 0 && stops.iter().any(|word| token.is(word)) {
            break;
        }
        match token.text {
            "(" => depth += 1,
            ")" => depth -= 1,
            ";" if depth == 0 => place = token.range.end,
            _ => {}
        }
    }
    debug_assert!(source.is_char_boundary(place));
    place
}

/// Garante que o método de um evento existe. Devolve o código e a linha do corpo.
/// None se a classe do formulário ou a parte de implementação não estão nesta unit.
pub fn add_method(
    source: &str,
    form_class: &str,
    name: &str,
    params: &str,
    result: &str,
) -> Option<(String, usize)> {
    let tokens = code_tokens(source);
    let class = find_class(&tokens, form_class)?;
    let implementation = tokens.iter().position(|t| t.is("implementation"))?;
    let line_of = |text: &str, offset: usize| text[..offset].matches('\n').count();
    let is_method = |t: &Token| t.is("procedure") || t.is("function");

    let body = tokens[implementation..].windows(4).position(|w| {
        is_method(&w[0]) && w[1].is(form_class) && w[2].text == "." && w[3].is(name)
    });
    if let Some(at) = body {
        // Já existe: vai para a primeira linha depois do begin
        let begin = tokens[implementation + at..].iter().find(|t| t.is("begin"));
        let offset = begin.unwrap_or(&tokens[implementation + at]).range.end;
        let last = source.matches('\n').count();
        return Some((source.to_owned(), (line_of(source, offset) + 1).min(last)));
    }

    let kind = if result.is_empty() { "procedure" } else { "function" };
    let params = if params.is_empty() { String::new() } else { format!("({params})") };
    let result = if result.is_empty() { String::new() } else { format!(": {result}") };
    let mut changes = Vec::new();

    let place = declaration_place(source, &tokens, &class);
    let declared = tokens
        .windows(2)
        .any(|w| w[0].range.start >= class.header_end && w[1].range.end <= place
            && is_method(&w[0]) && w[1].is(name));
    if !declared {
        changes.push((place..place, format!("\n    {kind} {name}{params}{result};")));
    }

    // Antes da inicialização da unit ou do "end." final
    let last = tokens[implementation..]
        .iter()
        .position(|t| t.is("initialization") || t.is("finalization"))
        .map(|at| implementation + at)
        .or_else(|| tokens.windows(2).rposition(|w| w[0].is("end") && w[1].text == "."))?;
    let end = tokens[last].range.start;
    let gap = if source[..end].ends_with("\n\n") { "" } else { "\n" };
    let text =
        format!("{gap}{kind} {form_class}.{name}{params}{result};\nbegin\n  \nend;\n\n");
    changes.push((end..end, text));
    let code = apply(source, changes);

    let tail = source[end..].matches('\n').count();
    // Depois do corpo vêm "end;", uma linha em branco e o que já havia
    let line = code.matches('\n').count() - tail - 3;
    let mut units = Vec::new();
    if params.contains("TUTF8Char") {
        units.push("LCLType");
    }
    let with_units = add_units(&code, &units);
    let line = line + with_units.matches('\n').count() - code.matches('\n').count();
    Some((with_units, line))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn component(name: &str, class: &str, unit: &str) -> Component {
        Component {
            name: name.into(),
            class: class.into(),
            unit: unit.into(),
            ..Default::default()
        }
    }

    const UNIT: &str = "unit Unit1;\n\ninterface\n\nuses\n  Classes, Forms;\n\ntype\n  { TForm1 = class(TForm) }\n  TForm1 = class(TForm)\n    Button1: TButton; // meu\n    A, B: TEdit;\n    procedure Button1Click(Sender: TObject);\n  private\n    X: Integer;\n  end;\n\nimplementation\nend.";

    #[test]
    fn adds_after_the_last_field_and_lists_the_unit() {
        let new = [component("Memo1", "TMemo", "StdCtrls")];
        let text = sync_fields(UNIT, "TForm1", &[], &new).unwrap();
        assert!(text.contains("    A, B: TEdit;\n    Memo1: TMemo;\n    procedure"), "{text}");
        assert!(text.contains("Classes, Forms, StdCtrls;"));
        assert_eq!(sync_fields(&text, "TForm1", &[], &new).unwrap(), text, "não repete");
    }

    #[test]
    fn removes_and_renames() {
        let old = [
            component("Button1", "TButton", ""),
            component("A", "TEdit", ""),
            component("B", "TEdit", ""),
        ];
        let text = sync_fields(UNIT, "TForm1", &old, &old[2..]).unwrap();
        assert!(!text.contains("Button1: TButton") && text.contains("    B: TEdit;"), "{text}");
        assert!(text.contains("X: Integer;") && text.contains("Button1Click"));
        let new = [component("Ok", "TButton", ""), old[1].clone(), old[2].clone()];
        let text = sync_fields(UNIT, "TForm1", &old, &new).unwrap();
        assert!(text.contains("    Ok: TButton; // meu"), "{text}");
    }

    #[test]
    fn creates_a_method_once() {
        let (text, line) =
            add_method(UNIT, "TForm1", "AChange", "Sender: TObject", "").unwrap();
        assert!(
            text.contains(
                "Button1Click(Sender: TObject);\n    procedure AChange(Sender: TObject);\n  private"
            ),
            "{text}"
        );
        assert!(text.ends_with(
            "implementation\n\nprocedure TForm1.AChange(Sender: TObject);\nbegin\n  \nend;\n\nend."
        ), "{text}");
        assert_eq!(text.split('\n').nth(line), Some("  "));
        let again = add_method(&text, "TForm1", "achange", "Sender: TObject", "").unwrap();
        assert_eq!(again, (text.clone(), line));

        // Já declarado na classe, mas sem corpo
        let (text, line) =
            add_method(&text, "TForm1", "Button1Click", "Sender: TObject", "").unwrap();
        assert_eq!(text.matches("Button1Click(").count(), 2);
        assert_eq!(text.split('\n').nth(line), Some("  "));
    }

    #[test]
    fn methods_go_before_initialization() {
        let source = UNIT.replace("implementation\nend.", "implementation\n\ninitialization\n  X;\nend.");
        let (text, line) =
            add_method(&source, "TForm1", "F", "var K: TUTF8Char", "Boolean").unwrap();
        assert!(text.contains(
            "function TForm1.F(var K: TUTF8Char): Boolean;\nbegin\n  \nend;\n\ninitialization"
        ), "{text}");
        assert!(text.contains("Forms, LCLType;"));
        assert_eq!(text.split('\n').nth(line), Some("  "));
        assert!(add_method(&source, "TForm9", "F", "", "").is_none());
    }

    #[test]
    fn works_without_fields_or_uses() {
        let source = "unit U;\ninterface\ntype\n  TForm1 = class(TForm)\n  private\n  end;\nimplementation\nend.";
        let new = [component("B", "TButton", "StdCtrls")];
        let text = sync_fields(source, "TForm1", &[], &new).unwrap();
        assert!(text.contains("class(TForm)\n    B: TButton;\n  private"), "{text}");
        assert!(text.contains("interface\n\nuses\n  StdCtrls;\ntype"), "{text}");
        assert!(sync_fields(source, "TForm2", &[], &new).is_none());
        // Substituir todos os campos por outros
        let text = sync_fields(&text, "TForm1", &new, &[component("C", "TMemo", "")]).unwrap();
        assert!(text.contains("class(TForm)\n    C: TMemo;\n  private"), "{text}");
    }
}
