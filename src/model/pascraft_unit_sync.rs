//! Model: mantém a declaração do formulário no .pas igual aos componentes do .lfm.
//!
//! Só mexe nos campos dos componentes que mudaram e na lista de units; o resto do código
//! fica como está.

use std::ops::Range;

use super::pascraft_design::Component;
use super::pascraft_highlight::{Kind, Language, State, tokens};

pub(super) struct Token<'a> {
    pub(super) text: &'a str,
    pub(super) range: Range<usize>,
}

impl Token<'_> {
    pub(super) fn is(&self, word: &str) -> bool {
        self.text.eq_ignore_ascii_case(word)
    }
}

pub(super) fn code_tokens(source: &str) -> Vec<Token<'_>> {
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

/// Os campos publicados do formulário: o nome, o tipo e onde o nome está.
pub(super) fn form_fields(source: &str, class: &str) -> Vec<(String, String, usize)> {
    let fields = find_class(&code_tokens(source), class).map(|c| c.fields).unwrap_or_default();
    let names = |field: Field| {
        let class = field.class;
        field.names.into_iter().map(move |r| (source[r.clone()].to_owned(), class.clone(), r.start))
    };
    fields.into_iter().flat_map(names).collect()
}

/// Aplica as trocas de trás para a frente, para as posições continuarem valendo.
pub(super) fn apply(source: &str, mut changes: Vec<(Range<usize>, String)>) -> String {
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
    // Pelo nome inteiro: em "uses CraftDAC.DB", a DB ainda falta
    let own = uses.and_then(|_| uses_lists(&tokens[interface..]).into_iter().next()).unwrap_or_default();
    let listed = |unit: &str| own.iter().any(|(name, _)| name.eq_ignore_ascii_case(unit));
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
        if !uses_unit(source, unit) {
            let at = tokens[end].range.start;
            changes.push((at..at, format!(", {unit}")));
        }
    } else {
        let head = tokens.first().filter(|t| t.is("program")).and_then(|_| end(0));
        let at = tokens[head.ok_or("O programa não tem \"uses\".")?].range.end;
        changes.push((at..at, format!("\n\nuses\n  {unit};")));
    }
    let class = form.map(|form| format!("T{form}"));
    let created = |class: &String| tokens.windows(9).any(|w| creates(w, class));
    if let Some(form) = form.filter(|_| !class.as_ref().is_some_and(created)) {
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

/// Põe o título do projeto no programa, antes do Application.Initialize. Vazio: tira.
pub fn set_program_title(source: &str, title: &str) -> String {
    let tokens = code_tokens(source);
    let find = |member: &str| {
        let call = |w: &[Token]| w[0].is("Application") && w[1].text == "." && w[2].is(member);
        tokens.windows(3).position(call)
    };
    let text = format!("Application.Title:='{}';", title.replace('\'', "''"));
    if let Some(at) = find("Title") {
        let Some(end) = tokens[at..].iter().position(|t| t.text == ";") else { return source.to_owned() };
        let range = tokens[at].range.start..tokens[at + end].range.end;
        return apply(source, vec![(range, if title.is_empty() { String::new() } else { text })]);
    }
    let Some(at) = find("Initialize").filter(|_| !title.is_empty()) else { return source.to_owned() };
    let at = tokens[at].range.start;
    let line = source[..at].rfind('\n').map_or(0, |line| line + 1);
    let indent: String = source[line..at].chars().take_while(|c| c.is_whitespace()).collect();
    apply(source, vec![(at..at, format!("{text}\n{indent}"))])
}

/// O programa leva o .res do projeto dentro dele. `name`: o do programa, sem a extensão.
pub fn has_resource(source: &str, name: &str) -> bool {
    let source = source.to_lowercase();
    let name = format!("{}.res", name.to_lowercase());
    source.split("{$r ").skip(1).filter_map(|rest| rest.split('}').next()).any(|file| {
        let file = file.trim().trim_matches('\'');
        file == "*.res" || file == name
    })
}

/// Garante o `{$R *.res}`, que leva o ícone e a versão para dentro do programa.
pub fn add_resource(source: &str, name: &str) -> String {
    if has_resource(source, name) {
        return source.to_owned();
    }
    let tokens = code_tokens(source);
    let begin = tokens.iter().position(|t| t.is("begin")).unwrap_or(tokens.len());
    // Depois do "uses", ou do cabeçalho se não houver um
    let uses = tokens[..begin].iter().position(|t| t.is("uses")).unwrap_or(0);
    match tokens[uses..].iter().position(|t| t.text == ";") {
        Some(end) => {
            let at = tokens[uses + end].range.end;
            apply(source, vec![(at..at, "\n\n{$R *.res}".to_owned())])
        }
        None => source.to_owned(),
    }
}

/// Os itens de cada "uses": o nome da unit e onde o item está, com o `in 'arquivo'`.
pub(super) fn uses_lists(tokens: &[Token]) -> Vec<Vec<(String, Range<usize>)>> {
    let mut lists = Vec::new();
    for start in (0..tokens.len()).filter(|i| tokens[*i].is("uses")) {
        let rest = &tokens[start + 1..];
        let Some(end) = rest.iter().position(|t| t.text == ";") else { break };
        let items = rest[..end].split(|t| t.text == ",").filter(|item| !item.is_empty());
        let name = |item: &[Token]| -> String {
            item.iter().take_while(|t| !t.is("in")).map(|t| t.text).collect()
        };
        let range = |item: &[Token]| item[0].range.start..item[item.len() - 1].range.end;
        lists.push(items.map(|item| (name(item), range(item))).collect());
    }
    lists
}

/// O que o arquivo usa: o nome da unit e onde ele está.
pub fn used_units(source: &str) -> Vec<(String, usize)> {
    let lists = uses_lists(&code_tokens(source));
    lists.into_iter().flatten().map(|(name, range)| (name, range.start)).collect()
}

pub fn uses_unit(source: &str, unit: &str) -> bool {
    uses_lists(&code_tokens(source)).iter().flatten().any(|(u, _)| u.eq_ignore_ascii_case(unit))
}

/// Tira uma unit do "uses" do programa, e a criação do formulário dela.
pub fn remove_from_program(source: &str, unit: &str, form_class: Option<&str>) -> String {
    let tokens = code_tokens(source);
    let mut changes: Vec<(Range<usize>, String)> = Vec::new();
    for list in uses_lists(&tokens) {
        let Some(at) = list.iter().position(|(u, _)| u.eq_ignore_ascii_case(unit)) else { continue };
        let item = list[at].1.clone();
        if list.len() == 1 {
            let uses = tokens.iter().rposition(|t| t.is("uses") && t.range.end <= item.start);
            let end = tokens.iter().find(|t| t.text == ";" && t.range.start >= item.end);
            if let (Some(uses), Some(end)) = (uses, end) {
                changes.push((whole_line(source, &(tokens[uses].range.start..end.range.end)), String::new()));
            }
            continue;
        }
        // O que vai embora com o item: a vírgula e os espaços até o vizinho
        let last = at + 1 == list.len();
        let gap = if last { list[at - 1].1.end..item.start } else { item.end..list[at + 1].1.start };
        let between = &source[gap.clone()];
        if between.chars().all(|c| c == ',' || c.is_whitespace()) {
            let range = if last { gap.start..item.end } else { item.start..gap.end };
            changes.push((range, String::new()));
        } else {
            // Há um comentário ou uma diretiva no meio, que fica
            let comma = tokens.iter().find(|t| t.text == "," && gap.contains(&t.range.start));
            changes.extend(comma.map(|t| (t.range.clone(), String::new())));
            changes.push((item, String::new()));
        }
    }
    if let Some(class) = form_class {
        for w in tokens.windows(9).filter(|w| creates(w, class) && w[8].text == ";") {
            let range = whole_line(source, &(w[0].range.start..w[8].range.end));
            changes.push((range, String::new()));
        }
    }
    apply(source, changes)
}

/// `Application.CreateForm(TForm1, ...`
fn creates(tokens: &[Token], class: &str) -> bool {
    tokens[0].is("Application") && tokens[2].is("CreateForm") && tokens[4].is(class)
}

/// Os formulários que o programa cria ao iniciar, na ordem: a classe e a variável.
pub fn created_forms(source: &str) -> Vec<(String, String)> {
    let tokens = code_tokens(source);
    let calls = tokens.windows(9).filter(|w| is_creation(w));
    calls.map(|w| (w[4].text.to_owned(), w[6].text.to_owned())).collect()
}

fn is_creation(w: &[Token]) -> bool {
    creates(w, w[4].text) && w[5].text == "," && w[7].text == ")" && w[8].text == ";"
}

/// Troca a lista dos que o programa cria. O que houver entre eles fica onde está.
pub fn set_created_forms(source: &str, forms: &[(String, String)]) -> Result<String, String> {
    let tokens = code_tokens(source);
    let calls: Vec<&[Token]> = tokens.windows(9).filter(|w| is_creation(w)).collect();
    let mut changes = Vec::new();
    for (index, w) in calls.iter().enumerate() {
        match forms.get(index) {
            Some((class, name)) => {
                changes.push((w[4].range.start..w[6].range.end, format!("{class}, {name}")));
            }
            None => {
                let range = w[0].range.start..w[8].range.end;
                changes.push((whole_line(source, &range), String::new()));
            }
        }
    }
    let new = forms.get(calls.len()..).unwrap_or_default();
    if !new.is_empty() {
        let run = tokens
            .windows(3)
            .rposition(|w| w[0].is("Application") && w[1].text == "." && w[2].is("Run"));
        let at = match (calls.last(), run) {
            (Some(w), _) => w[0].range.start,
            (None, Some(run)) => tokens[run].range.start,
            _ => return Err("O programa não tem Application.Run para criar formulários.".into()),
        };
        let line = source[..at].rfind('\n').map_or(0, |line| line + 1);
        let indent: String = source[line..at].chars().take_while(|c| c.is_whitespace()).collect();
        let call = |(class, name): &(String, String)| format!("Application.CreateForm({class}, {name});");
        let text: Vec<String> = new.iter().map(call).collect();
        let text = text.join(&format!("\n{indent}"));
        changes.push(match calls.last() {
            Some(w) => (w[8].range.end..w[8].range.end, format!("\n{indent}{text}")),
            None => (at..at, format!("{text}\n{indent}")),
        });
    }
    Ok(apply(source, changes))
}

/// A unit tem uma variável com esta classe: `Form1: TForm1`.
pub fn declares(source: &str, name: &str, class: &str) -> bool {
    code_tokens(source).windows(3).any(|w| w[0].is(name) && w[1].text == ":" && w[2].is(class))
}

pub fn mentions(source: &str, name: &str) -> bool {
    code_tokens(source).iter().any(|t| t.is(name))
}

/// Troca nomes no código. Depois de um ponto, só se antes vier a unit que os declara:
/// `Unit1.Form1` é o formulário, mas `Outro.Form1` é outra coisa.
pub fn rename_names(source: &str, unit: &str, names: &[(&str, &str)]) -> String {
    let tokens = code_tokens(source);
    let mut changes = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let Some((_, new)) = names.iter().find(|(old, _)| token.is(old)) else { continue };
        let member = index > 0 && tokens[index - 1].text == ".";
        if !member || index > 1 && tokens[index - 2].is(unit) {
            changes.push((token.range.clone(), (*new).to_owned()));
        }
    }
    apply(source, changes)
}

/// Troca o nome de uma unit onde ele é o nome dela: no cabeçalho, nos "uses" e antes de um
/// ponto, como em `Unit1.Form1`. `files`: as extensões dos arquivos que mudam de nome junto.
pub fn rename_unit(source: &str, old: &str, new: &str, files: &[&str]) -> String {
    let tokens = code_tokens(source);
    let parts: Vec<&str> = old.split('.').collect();
    let size = parts.len() * 2 - 1;
    let mut changes = Vec::new();
    let mut in_uses = false;
    for (index, window) in tokens.windows(size).enumerate() {
        if window[0].is("uses") {
            in_uses = true;
        } else if window[0].text == ";" {
            in_uses = false;
        }
        let same = window.iter().enumerate().all(|(at, token)| match at % 2 {
            0 => token.is(parts[at / 2]),
            _ => token.text == ".",
        });
        let before = index.checked_sub(1).map(|at| &tokens[at]);
        if !same || before.is_some_and(|t| t.text == ".") {
            continue;
        }
        let after = tokens.get(index + size);
        let dot = after.is_some_and(|t| t.text == ".");
        let header = index == 1 && before.is_some_and(|t| t.is("unit"));
        if (in_uses || header) == dot {
            continue;
        }
        changes.push((window[0].range.start..window[size - 1].range.end, new.to_owned()));
        // Unit1 in 'pasta\unit1.pas'
        if let (true, Some(file)) = (in_uses && after.is_some_and(|t| t.is("in")), tokens.get(index + size + 1)) {
            let inner = file.text.trim_end_matches('\'');
            let start = inner.rfind(['/', '\\', '\'']).map_or(0, |at| at + 1);
            if file.text[start..].to_lowercase().starts_with(&format!("{}.", old.to_lowercase())) {
                let at = file.range.start + start;
                changes.push((at..at + old.len(), new.to_owned()));
            }
        }
    }
    // {$R unit1.lfm} e {$I unit1.lrs}
    let mut from = 0;
    while let Some(start) = source[from..].find("{$").map(|at| from + at) {
        let end = source[start..].find('}').map_or(source.len(), |at| start + at);
        let text = source[start..end].to_ascii_lowercase();
        for extension in files {
            let name = format!("{}.{extension}", old.to_ascii_lowercase());
            if let Some(at) = text.find(&name)
                && text[..at].ends_with([' ', '\'', '/', '\\'])
                && text[at + name.len()..].trim_matches([' ', '\'']).is_empty()
            {
                changes.push((start + at..start + at + old.len(), new.to_owned()));
            }
        }
        from = end;
    }
    apply(source, changes)
}

/// O nome de antes e o de agora, se a única mudança foi a troca do nome de um componente. Os campos
/// de uma tabela trocam junto com ela. Vazio se houve outra mudança.
pub fn renamed<'a>(old: &'a [Component], new: &'a [Component]) -> Vec<(&'a str, &'a str)> {
    let gone = |list: &'a [Component], other: &[Component]| -> Vec<&'a Component> {
        list.iter().filter(|c| !other.iter().any(|o| o.name.eq_ignore_ascii_case(&c.name))).collect()
    };
    let (before, after) = (gone(old, new), gone(new, old));
    if before.len() != after.len() || before.iter().zip(&after).any(|(b, a)| b.class != a.class) {
        return Vec::new();
    }
    let pairs = || before.iter().zip(&after);
    // Com vários, todos menos um são campos dele, e só o começo do nome mudou
    let follows = |table: (&Component, &Component), (b, a): (&Component, &Component)| {
        b.parent.eq_ignore_ascii_case(&table.0.name)
            && b.name.get(table.0.name.len()..).is_some_and(|rest| a.name == format!("{}{rest}", table.1.name))
    };
    let table = pairs().find(|(b, _)| b.fields.is_some());
    let together = table.is_some_and(|t| pairs().all(|p| p.0.name == t.0.name || follows((t.0, t.1), (p.0, p.1))));
    if before.len() > 1 && !together {
        return Vec::new();
    }
    pairs().map(|(b, a)| (b.name.as_str(), a.name.as_str())).collect()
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
    for (before, after) in renamed(old, new) {
        if let Some((field, index)) = find(before) {
            changes.push((field.names[index].clone(), after.to_owned()));
            added.retain(|c| c.name != after);
            removed.retain(|c| c.name != before);
        }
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
        // Um formulário do LMX não pode usar a LCL
        let lmx = tokens.windows(3).any(|w| w[0].is("LMX") && w[1].text == "." && w[2].is("Forms"));
        units.push(if lmx { "LMX.Controls" } else { "LCLType" });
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
    let known = ["TForm", "TLMXForm", "TFrame", "TDataModule"];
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

    #[test]
    fn a_unit_with_dots_counts_whole() {
        let source = "unit U;\ninterface\nuses Classes, CraftDAC.DB;\nimplementation\nend.\n";
        assert_eq!(add_units(source, &["craftdac.db", "Classes"]), source);
        let new = add_units(source, &["CraftDAC.DB", "DB", "CraftDAC"]);
        assert!(new.contains("uses Classes, CraftDAC.DB, DB, CraftDAC;"), "{new}");
    }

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
    fn takes_a_unit_out_of_the_program() {
        let source = "program p;\n\nuses\n  {$IFDEF UNIX}\n  cthreads,\n  {$ENDIF}\n  Interfaces, // LCL\n  \
                      Forms, Unit1, Unit2 in 'a\\unit2.pas';\n\nbegin\n  Application.Initialize;\n  \
                      Application.CreateForm(TForm1, Form1);\n  Application.CreateForm(TForm2, Form2);\n  \
                      Application.Run;\nend.\n";
        let result = remove_from_program(source, "UNIT2", Some("TForm2"));
        assert_eq!(result, source.replace(", Unit2 in 'a\\unit2.pas'", "")
            .replace("  Application.CreateForm(TForm2, Form2);\n", ""));
        let result = remove_from_program(source, "Unit1", None);
        assert_eq!(result, source.replace("Unit1, ", ""));
        // O comentário e as diretivas ficam
        let result = remove_from_program(source, "Interfaces", None);
        assert!(result.contains("// LCL") && uses_unit(&result, "Forms"), "{result}");
        let result = remove_from_program(source, "cthreads", None);
        assert!(result.contains("{$ENDIF}\n  Interfaces,"), "{result}");
        assert_eq!(remove_from_program("program p;\nuses A;\nbegin\nend.", "a", None), "program p;\nbegin\nend.");
        assert_eq!(remove_from_program(source, "Unit9", Some("TForm9")), source);
        // Volta a entrar uma vez só
        assert_eq!(add_to_program(source, "Unit1", Some("Form1")).unwrap(), source);
    }

    #[test]
    fn writes_the_title_in_the_program() {
        let old = "program p;\nuses Forms;\nbegin\n  Application.Initialize;\n  Application.Run;\nend.\n";
        let new = set_program_title(old, "Loja d'Água");
        assert!(new.contains("begin\n  Application.Title:='Loja d''Água';\n  Application.Initialize;"), "{new}");
        let again = set_program_title(&new, "Outro; nome");
        assert!(again.contains("begin\n  Application.Title:='Outro; nome';\n  Application.Init"), "{again}");
        assert!(!set_program_title(&again, "").contains("Title"));
        assert_eq!(set_program_title("begin\nend.", "x"), "begin\nend.");
        assert!(has_resource("{$R 'P.res'}", "p") && !has_resource("{$R q.res} {$R *.lfm}", "p"));
        let with = add_resource(old, "p");
        assert!(with.starts_with("program p;\nuses Forms;\n\n{$R *.res}\nbegin"), "{with}");
        assert_eq!(add_resource(&with, "p"), with);
    }

    #[test]
    fn renames_the_unit() {
        let own = "unit Unit1;\ninterface\nuses A;\nvar X: Integer;\nimplementation\n{$R unit1.lfm}\n{$R *.lfm}\n\
                   begin\n  unit1.X := 1;\nend.";
        let result = rename_unit(own, "Unit1", "UMain", &["lfm", "lrs"]);
        assert_eq!(result, "unit UMain;\ninterface\nuses A;\nvar X: Integer;\nimplementation\n{$R UMain.lfm}\n\
                            {$R *.lfm}\nbegin\n  UMain.X := 1;\nend.");
        let other = "program p;\nuses Unit1 in 'sub\\unit1.pas', Unit1.Sub, Unit11;\nbegin\n  A.Unit1.B := 'unit1';\n  \
                     Unit1.Go(Unit1); // Unit1\nend.";
        assert_eq!(
            rename_unit(other, "unit1", "UMain", &[]),
            "program p;\nuses UMain in 'sub\\UMain.pas', Unit1.Sub, Unit11;\nbegin\n  A.Unit1.B := 'unit1';\n  \
             UMain.Go(Unit1); // Unit1\nend."
        );
        assert_eq!(rename_unit("uses A.B, A;\nvar x: A.B.C;", "A.B", "D", &[]), "uses D, A;\nvar x: D.C;");
    }

    #[test]
    fn renames_only_the_names() {
        let source = "uses Unit1;\n// Form1\nvar Form1: TForm1;\nbegin\n  form1.Caption := 'Form1';\n  \
                      Unit1.Form1.Show;\n  Outro.Form1.Show;\n  Form11.Show;\nend.";
        let result = rename_names(source, "Unit1", &[("Form1", "FMain"), ("TForm1", "TFMain")]);
        assert_eq!(result, "uses Unit1;\n// Form1\nvar FMain: TFMain;\nbegin\n  FMain.Caption := 'Form1';\n  \
                            Unit1.FMain.Show;\n  Outro.Form1.Show;\n  Form11.Show;\nend.");
        assert!(declares(source, "Form1", "TForm1") && mentions(&result, "form1"));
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
        for uses in ["LMX.Forms", "LMX.Forms, LMX.Controls"] {
            let lmx = source.replacen("Forms", uses, 1);
            let (text, _) = add_method(&lmx, "TForm1", "F", "var K: TUTF8Char", "").unwrap();
            assert!(text.contains("LMX.Forms, LMX.Controls;") && !text.contains("LCLType"), "{text}");
        }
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

    #[test]
    fn changes_the_created_forms() {
        let source = "program P;\nuses\n  Forms, A.B;\nbegin\n  Application.Initialize;\n  \
                      Application.CreateForm(TA, A);\n  Prepara; // fica\n  \
                      Application.CreateForm(TB, B);\n  Application.Run;\nend.\n";
        let list = |text: &str| -> Vec<(String, String)> {
            text.split_whitespace().map(|n| (format!("T{n}"), n.to_owned())).collect()
        };
        assert_eq!(created_forms(source), list("A B"));
        for wanted in ["B A", "B", "A B C D", "", "C"] {
            let new = set_created_forms(source, &list(wanted)).unwrap();
            assert_eq!(created_forms(&new), list(wanted), "{new}");
            assert!(new.contains("  Prepara; // fica\n"), "{new}");
            assert!(!new.contains("\n\n"), "{new}");
            // E de volta, mesmo sem nenhum para servir de lugar
            let back = set_created_forms(&new, &list("A B")).unwrap();
            assert_eq!(created_forms(&back), list("A B"));
        }
        assert_eq!(set_created_forms(source, &list("A B")).unwrap(), source);
        assert!(set_created_forms("program P;\nbegin\nend.", &list("A")).is_err());
        // Um nome com pontos que já está no uses não entra de novo
        assert_eq!(add_to_program(source, "A.B", None).unwrap(), source);
    }
}
