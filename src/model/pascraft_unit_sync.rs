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

/// De quem esta classe herda. None se ela não está nesta unit.
pub fn parent_class(source: &str, class: &str) -> Option<String> {
    let tokens = code_tokens(source);
    let start = tokens.windows(4).position(|w| {
        w[0].is(class) && w[1].text == "=" && w[2].is("class") && w[3].text == "("
    })?;
    // "Unit1.TForm1", e as interfaces vêm depois de uma vírgula
    let end = |t: &&Token| t.text != ")" && t.text != ",";
    Some(tokens[start + 4..].iter().take_while(end).last()?.text.to_owned())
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

/// O nome que está depois de "unit".
pub fn unit_name(source: &str) -> Option<String> {
    let tokens = code_tokens(source);
    let name = tokens.first().filter(|t| t.is("unit")).and(tokens.get(1..))?;
    Some(name.iter().take_while(|t| t.text != ";").map(|t| t.text).collect())
}

/// Põe uma unit no "uses" do programa e, se pedido, cria o formulário dela antes do Run.
pub fn add_to_program(source: &str, unit: &str, form: Option<&str>) -> Result<String, String> {
    let tokens = code_tokens(source);
    let end = |from: usize| tokens[from..].iter().position(|t| t.text == ";").map(|at| from + at);
    let body = tokens.iter().position(|t| t.is("begin")).unwrap_or(tokens.len());
    let mut changes = Vec::new();
    if let Some(uses) = tokens[..body].iter().position(|t| t.is("uses")) {
        let end = end(uses).ok_or("O \"uses\" do programa não termina.")?;
        if !tokens[uses..end].iter().any(|t| t.is(unit)) {
            let at = tokens[end].range.start;
            changes.push((at..at, format!(", {unit}")));
        }
    } else {
        let head = tokens.first().filter(|t| t.is("program")).and_then(|_| end(0));
        let at = tokens[head.ok_or("O programa não tem \"uses\".")?].range.end;
        changes.push((at..at, format!("\n\nuses\n  {unit};")));
    }
    if let Some(form) = form {
        let run = tokens
            .windows(3)
            .rposition(|w| w[0].is("Application") && w[1].text == "." && w[2].is("Run"))
            .ok_or("O programa não tem Application.Run. Desmarque \"Criar ao iniciar o programa\".")?;
        let at = tokens[run].range.start;
        let line = source[..at].rfind('\n').map_or(0, |line| line + 1);
        let indent: String = source[line..at].chars().take_while(|c| c.is_whitespace()).collect();
        changes.push((at..at, format!("Application.CreateForm(T{form}, {form});\n{indent}")));
    }
    Ok(apply(source, changes))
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

/// Um método publicado sem nada dentro, e os trechos dele no código.
#[derive(Debug, PartialEq)]
pub struct EmptyMethod {
    pub name: String,
    pub declaration: Range<usize>,
    pub body: Range<usize>,
}

/// O ponto e vírgula que fecha um cabeçalho, fora dos parênteses.
fn header_end(tokens: &[Token], start: usize) -> Option<usize> {
    let mut depth = 0;
    tokens[start..].iter().position(|t| {
        match t.text {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        depth == 0 && t.text == ";"
    })
    .map(|at| start + at)
}

/// Métodos publicados do formulário sem código nem comentário, como os que o Lazarus e o
/// Delphi apagam ao salvar. Os citados em outro lugar, ou com diretivas como `override`,
/// ficam.
pub fn empty_methods(source: &str, form_class: &str) -> Vec<EmptyMethod> {
    let tokens = code_tokens(source);
    let Some(class) = find_class(&tokens, form_class) else { return Vec::new() };
    let place = declaration_place(source, &tokens, &class);
    let is_method = |t: &Token| t.is("procedure") || t.is("function");
    let blank = |from: usize, to: usize| source[from..to].trim().is_empty();
    let mut result = Vec::new();
    for at in 1..tokens.len().saturating_sub(1) {
        let (token, name) = (&tokens[at], &tokens[at + 1]);
        let published = token.range.start >= class.header_end && name.range.end <= place;
        if !published || !is_method(token) || tokens[at - 1].is("class") {
            continue;
        }
        let Some(end) = header_end(&tokens, at) else { continue };
        let follows = [
            "procedure", "function", "constructor", "destructor", "property", "class", "private",
            "protected", "public", "published", "strict", "end",
        ];
        if !tokens.get(end + 1).is_some_and(|t| follows.iter().any(|word| t.is(word))) {
            continue;
        }
        // Só a declaração e o corpo
        if tokens.iter().filter(|t| t.is(name.text)).count() != 2 {
            continue;
        }
        let body = tokens.windows(4).position(|w| {
            is_method(&w[0]) && w[1].is(form_class) && w[2].text == "." && w[3].is(name.text)
        });
        let Some(body) = body.filter(|b| !tokens[b.saturating_sub(1)].is("class")) else {
            continue;
        };
        let Some(header) = header_end(&tokens, body) else { continue };
        let [Some(begin), Some(finish), Some(last)] = [1, 2, 3].map(|i| tokens.get(header + i))
        else {
            continue;
        };
        let empty = begin.is("begin")
            && finish.is("end")
            && last.text == ";"
            && blank(tokens[header].range.end, begin.range.start)
            && blank(begin.range.end, finish.range.start);
        if !empty {
            continue;
        }
        let declaration = whole_line(source, &(token.range.start..tokens[end].range.end));
        let mut lines = whole_line(source, &(tokens[body].range.start..last.range.end));
        // Uma das linhas em branco em volta sai junto
        if source[lines.end..].starts_with('\n') {
            lines.end += 1;
        }
        result.push(EmptyMethod { name: name.text.to_owned(), declaration, body: lines });
    }
    result
}

/// Dos métodos que os eventos chamam, os que não existem mais no código.
/// Na dúvida devolve menos: a classe pode herdar o método ou recebê-lo de um arquivo incluído.
pub fn missing_methods(source: &str, form_class: &str, linked: &[String]) -> Vec<String> {
    let tokens = code_tokens(source);
    let parent = tokens.windows(5).find(|w| {
        w[0].is(form_class) && w[1].text == "=" && w[2].is("class") && w[3].text == "("
    });
    let known = ["TForm", "TFrame", "TDataModule"];
    if !parent.is_some_and(|w| known.iter().any(|class| w[4].is(class))) {
        return Vec::new();
    }
    let lower = source.to_ascii_lowercase();
    if ["{$i ", "{$include", "(*$i ", "(*$include"].iter().any(|text| lower.contains(text)) {
        return Vec::new();
    }
    let exists = |name: &str| {
        tokens.windows(2).any(|w| (w[0].is("procedure") || w[0].is("function")) && w[1].is(name))
    };
    let mut result: Vec<String> = Vec::new();
    for name in linked {
        if !exists(name) && !result.iter().any(|r| r.eq_ignore_ascii_case(name)) {
            result.push(name.clone());
        }
    }
    result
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
    fn adds_a_form_to_the_program() {
        let source = "program demo;\n\nuses\n  Interfaces, // Forms;\n  Forms, Unit1;\n\nbegin\n  \
                      Application.Initialize;\n  Application.Run;\nend.\n";
        let result = add_to_program(source, "Unit2", Some("Form2")).unwrap();
        assert!(result.contains("Forms, Unit1, Unit2;\n"), "{result}");
        let created = "  Application.CreateForm(TForm2, Form2);\n  Application.Run;\n";
        assert!(result.contains(created), "{result}");
        // Já está lá
        assert_eq!(add_to_program(source, "unit1", None).unwrap(), source);
        let console = "program demo;\nbegin\nend.\n";
        let result = add_to_program(console, "Unit2", None).unwrap();
        assert!(result.starts_with("program demo;\n\nuses\n  Unit2;\nbegin"), "{result}");
        assert!(add_to_program(console, "Unit2", Some("Form2")).is_err());
        assert_eq!(unit_name("// oi\nunit A.B;\n").as_deref(), Some("A.B"));
    }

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
    fn finds_only_methods_that_can_go() {
        let names = |source: &str| -> Vec<String> {
            empty_methods(source, "TForm1").into_iter().map(|m| m.name).collect()
        };
        let (empty, _) = add_method(UNIT, "TForm1", "Novo", "Sender: TObject", "").unwrap();
        assert_eq!(names(&empty), ["Novo"]);
        // Tirar o método devolve o código de antes
        let method = &empty_methods(&empty, "TForm1")[0];
        let clean = apply(
            &empty,
            vec![(method.declaration.clone(), String::new()), (method.body.clone(), String::new())],
        );
        assert_eq!(clean.replace("\n\n", "\n"), UNIT.replace("\n\n", "\n"));

        for code in ["X;", "// nada", "{$IFDEF A}{$ENDIF}"] {
            assert!(names(&empty.replace("begin\n  \n", &format!("begin\n  {code}\n"))).is_empty());
        }
        let kept = [
            empty.replace("Novo(Sender: TObject);\n  private", "Novo(Sender: TObject); virtual;\n  private"),
            empty.replace("\nbegin\n  \n", "\nvar\n  I: Integer;\nbegin\n  \n"),
            empty.replace("\nend.", "\ninitialization\n  Form1.Novo(nil);\nend."),
        ];
        for source in kept {
            assert_ne!(source, empty);
            assert!(names(&source).is_empty(), "{source}");
        }
    }

    #[test]
    fn finds_missing_methods_only_when_sure() {
        let linked = ["button1click".to_owned(), "Sumiu".to_owned(), "sumiu".to_owned()];
        assert_eq!(missing_methods(UNIT, "TForm1", &linked), ["Sumiu"]);
        let child = UNIT.replace("class(TForm)", "class(TBase)");
        assert_ne!(child, UNIT);
        assert!(missing_methods(&child, "TForm1", &linked).is_empty());
        let include = UNIT.replace("implementation", "implementation\n{$I corpo.inc}");
        assert!(missing_methods(&include, "TForm1", &linked).is_empty());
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
