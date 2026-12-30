//! Model: trechos prontos. Uma palavra e Enter ou Tab viram o bloco inteiro, com campos a preencher.
//! A pessoa também cria os dela, ou traz os do Delphi e do Lazarus.

use serde::{Deserialize, Serialize};

use super::pascraft_blocks::{Blocks, is_code};
use super::pascraft_text::Pos;

/// Um trecho da pessoa. No código, `|Nome|` é um campo e um `|` sozinho é onde o cursor termina.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Template {
    pub name: String,
    pub description: String,
    pub code: String,
}

/// O nome, a descrição e o texto dos que vêm com a IDE. Têm os nomes dos do Lazarus e os
/// equivalentes aos mais usados no Delphi.
/// `\t` é um recuo, `|` é onde o cursor termina, e o que está entre `«»` é um campo.
const TEMPLATES: &[(&str, &str, &str)] = &[
    ("begin", "bloco", "begin\n\t|\nend;"),
    ("try", "try e finally", "try\n\t|\nfinally\n\t\nend;"),
    ("trye", "try e except", "try\n\t|\nexcept\n\ton «E»: «Exception» do\n\t\t\nend;"),
    ("repeat", "repeat e until", "repeat\n\t|\nuntil «True»;"),
    ("if", "if com bloco", "if «True» then\nbegin\n\t|\nend;"),
    ("ife", "if e else com blocos", "if «True» then\nbegin\n\t|\nend\nelse\nbegin\n\t\nend;"),
    ("for", "for com bloco", "for «I» := «0» to «Count - 1» do\nbegin\n\t|\nend;"),
    ("forin", "for em uma lista", "for «Item» in «Lista» do\nbegin\n\t|\nend;"),
    ("while", "while com bloco", "while «True» do\nbegin\n\t|\nend;"),
    ("case", "case", "case «X» of\n\t«0»: |;\nend;"),
    // Blocos
    ("b", "begin e end", "begin\n\t|\nend;"),
    ("be", "begin, end else begin e end", "begin\n\t|\nend else begin\n\t\nend;"),
    ("ifs", "if sem bloco", "if «True» then\n\t|"),
    ("ifb", "if com bloco", "if «True» then\nbegin\n\t|\nend;"),
    ("ifes", "if e else sem blocos", "if «True» then\n\t|\nelse\n\t"),
    ("ifeb", "if e else com blocos, na mesma linha", "if «True» then\nbegin\n\t|\nend else begin\n\t\nend;"),
    ("ifa", "if com Assigned", "if Assigned(«Objeto») then\nbegin\n\t|\nend;"),
    ("fors", "for sem bloco", "for «I» := «0» to «Count - 1» do\n\t|"),
    ("forb", "for com bloco", "for «I» := «0» to «Count - 1» do\nbegin\n\t|\nend;"),
    ("fordown", "for do fim para o começo", "for «I» := «Count - 1» downto «0» do\nbegin\n\t|\nend;"),
    ("whiles", "while sem bloco", "while «True» do\n\t|"),
    ("whileb", "while com bloco", "while «True» do\nbegin\n\t|\nend;"),
    ("whileeof", "while até o fim dos dados", "while not «Query».EOF do\nbegin\n\t|\n\t«Query».Next;\nend;"),
    ("cases", "case com dois valores", "case «X» of\n\t«0»: |;\n\t«1»: ;\nend;"),
    ("casee", "case com else", "case «X» of\n\t«0»: |;\nelse\n\t;\nend;"),
    ("ofall", "os valores de um case", "of\n\t«Valor1»: |;\n\t«Valor2»: ;\nend;"),
    ("withs", "with sem bloco", "with «Objeto» do\n\t|"),
    ("withb", "with com bloco", "with «Objeto» do\nbegin\n\t|\nend;"),
    ("withc", "with que prepara um componente", "with «Componente» do\nbegin\n\tName := «'Nome'»;\n\tParent := Self;\n\tLeft := «0»;\n\tTop := «0»;\n\tWidth := «100»;\n\tHeight := «25»;\n\tCaption := «'Texto'»;\nend;|"),
    // Erros
    ("tryf", "try e finally que libera", "try\n\t|\nfinally\n\t«Objeto.Free;»\nend;"),
    ("trycf", "cria, usa e libera um objeto", "«Objeto» := «TObjeto».Create;\ntry\n\t|\nfinally\n\t«Objeto».Free;\nend;"),
    ("tryef", "try e except dentro de um try e finally", "try\n\ttry\n\t\t|\n\texcept\n\t\ton «E»: «Exception» do\n\t\t\t\n\tend;\nfinally\n\t\nend;"),
    ("raise", "lança um erro", "raise «Exception».Create(«'Mensagem'»);|"),
    // Rotinas
    ("procedure", "procedure com corpo", "procedure «Nome»(«Parametros»);\nbegin\n\t|\nend;"),
    ("function", "function com corpo", "function «Nome»(«Parametros»): «Integer»;\nbegin\n\t|\nend;"),
    ("constructor", "constructor com corpo", "constructor «TClasse».Create;\nbegin\n\tinherited Create;\n\t|\nend;"),
    ("destructor", "destructor com corpo", "destructor «TClasse».Destroy;\nbegin\n\t|\n\tinherited Destroy;\nend;"),
    // Tipos
    ("arrayd", "variável com um array", "«Nome»: array[«0»..«9»] of «Integer»;|"),
    ("arrayc", "constante com um array", "«Nome»: array[«0»..«1»] of «Integer» = («0», «0»);|"),
    ("classd", "classe vazia", "«TClasse» = class(«TObject»)\n\t|\nend;"),
    ("classc", "classe com Create e Destroy", "«TClasse» = class(«TObject»)\nprivate\n\t|\npublic\n\tconstructor Create;\n\tdestructor Destroy; override;\nend;"),
    ("classf", "classe com todas as seções", "«TClasse» = class(«TObject»)\nprivate\n\t|\nprotected\n\t\npublic\n\tconstructor Create;\n\tdestructor Destroy; override;\npublished\n\t\nend;"),
    ("classi", "classe que implementa uma interface", "«TClasse» = class(TInterfacedObject, «IInterface»)\nprivate\n\t\npublic\n\t|\nend;"),
    ("classt", "thread", "«TTarefa» = class(TThread)\nprotected\n\tprocedure Execute; override;\npublic\n\t|\nend;"),
    ("intf", "interface de objetos", "«INome» = interface\n\t|\nend;"),
    ("rec", "record", "«TNome» = record\n\t|\nend;"),
    ("enum", "enumerado", "«TNome» = («Um», «Dois»);|"),
    // Propriedades
    ("prop", "propriedade com o campo dela", "property «Nome»: «string» read F«Nome» write F«Nome»;|"),
    ("props", "propriedade com campo e SetNome", "property «Nome»: «string» read F«Nome» write Set«Nome»;|"),
    ("prws", "propriedade com GetNome e SetNome", "property «Nome»: «Tipo» read Get«Nome» write Set«Nome»;|"),
    ("prwd", "propriedade com Get, Set e valor padrão", "property «Nome»: «Tipo» read Get«Nome» write Set«Nome» default «Valor»;|"),
    ("pirws", "propriedade Integer com Get e Set", "property «Nome»: Integer read Get«Nome» write Set«Nome»;|"),
    ("pirwd", "propriedade Integer com valor padrão", "property «Nome»: Integer read Get«Nome» write Set«Nome» default «0»;|"),
    ("psrw", "propriedade string com Get e Set", "property «Nome»: string read Get«Nome» write Set«Nome»;|"),
    ("pdrws", "propriedade Double com Get e Set", "property «Nome»: Double read Get«Nome» write Set«Nome»;|"),
    ("pdrwd", "propriedade Double, com stored", "property «Nome»: Double read Get«Nome» write Set«Nome» stored «True»;|"),
    // Conversões
    ("is", "IntToStr", "IntToStr(«Valor»)|"),
    ("si", "StrToInt", "StrToInt(«Texto»)|"),
    ("sid", "StrToIntDef", "StrToIntDef(«Texto», «0»)|"),
    ("bs", "BoolToStr", "BoolToStr(«Valor», True)|"),
    ("sb", "StrToBool", "StrToBool(«Texto»)|"),
    ("sbd", "StrToBoolDef", "StrToBoolDef(«Texto», «False»)|"),
    ("ih", "IntToHex", "IntToHex(«Valor», «8»)|"),
    ("hexc", "HexStr de um endereço", "HexStr(PtrUInt(«Valor»), 8)|"),
    // O resto
    ("w", "WriteLn com o nome da rotina", "WriteLn('$ProcedureName() '|);"),
    ("d", "DebugLn com o nome da rotina", "DebugLn(['$ProcedureName() '|]);"),
    ("aviso", "mostra um aviso", "ShowMessage(«'Mensagem'»);|"),
    ("confirma", "pergunta antes de continuar", "if MessageDlg(«'Confirma?'», mtConfirmation, [mbYes, mbNo], 0) = mrYes then\nbegin\n\t|\nend;"),
    ("strlist", "TStringList criada e liberada", "«Lista» := TStringList.Create;\ntry\n\t|\nfinally\n\t«Lista».Free;\nend;"),
    ("todo", "tarefa a fazer", "{ TODO -o«Autor»: «Nota» }|"),
    ("fpc", "opções só para o Free Pascal", "{$IFDEF FPC}\n\t{$mode objfpc}{$H+}\n{$ENDIF}\n|"),
    ("region", "região com nome", "{$REGION «'Nome'»}\n|\n{$ENDREGION}"),
    ("summary", "documentação da rotina", "/// <summary>\n/// |\n/// </summary>"),
    ("unit", "unit inteira", "unit «Nome»;\n\n{$mode objfpc}{$H+}\n\ninterface\n\nuses\n\tClasses, SysUtils;\n\n|\n\nimplementation\n\nend."),
];
/// Só pelo atalho da lista: são curtos demais, ou partes de uma expressão, para trocar com Tab.
const ONLY_LISTED: &[&str] =
    &["b", "be", "is", "si", "sid", "bs", "sb", "sbd", "ih", "hexc", "w", "d", "ofall"];
/// Os que também saem com Enter: nada mais se escreve depois deles na linha.
const WITH_ENTER: &[&str] = &["begin", "try", "trye", "repeat"];
/// Os que podem vir depois de outra coisa, como em `if A then begin`.
const AFTER_CODE: &[&str] = &["begin", "try", "repeat"];

/// Vira o nome da rotina, como no Lazarus.
const ROUTINE: &str = "$ProcedureName()";

#[derive(Debug, PartialEq)]
pub struct Expansion {
    /// A palavra que sai.
    pub start: Pos,
    pub end: Pos,
    pub text: String,
    /// Os campos, onde ficam depois de trocar.
    pub fields: Vec<(Pos, Pos)>,
    pub last: Pos,
}

/// Os que vêm com a IDE, escritos como a pessoa escreve os dela.
pub fn built_in() -> Vec<Template> {
    let plain = |(name, description, body): &(&str, &str, &str)| Template {
        name: (*name).to_owned(),
        description: (*description).to_owned(),
        code: body.replace(['«', '»'], "|").replace('\t', "  "),
    };
    TEMPLATES.iter().map(plain).collect()
}

/// Os da pessoa e os da IDE que ela não trocou, na ordem do nome.
pub fn all(own: &[Template]) -> Vec<Template> {
    let mut list = own.to_vec();
    list.extend(built_in().into_iter().filter(|t| find(own, &t.name).is_none()));
    list.sort_by_key(|t| t.name.to_lowercase());
    list
}

fn find<'a>(own: &'a [Template], name: &str) -> Option<&'a Template> {
    own.iter().find(|t| !t.name.is_empty() && t.name.eq_ignore_ascii_case(name))
}

pub fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_word)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Da escrita da pessoa para a nossa. Um `|` que não fecha um campo na linha é o cursor.
fn marked(code: &str) -> String {
    let code = code.replace("\r\n", "\n");
    let mut result = String::new();
    let mut rest = code.trim_end_matches('\n');
    let mut has_cursor = false;
    while let Some(at) = rest.find('|') {
        result.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let field = rest.split('\n').next().and_then(|line| line.split_once('|')).map(|(field, _)| field);
        let field = field.filter(|f| {
            f.starts_with(|c| is_word(c) || c == '\'' || c == '$') && !f.ends_with(char::is_whitespace)
        });
        if let Some(field) = field {
            result.extend(["«", field, "»"]);
            rest = &rest[field.len() + 1..];
        } else if !std::mem::replace(&mut has_cursor, true) {
            result.push('|');
        }
    }
    result.push_str(rest);
    if !has_cursor {
        result.push('|');
    }
    result
}

/// O começo da palavra que termina no cursor.
pub fn word_start(line: &str, byte: usize) -> usize {
    line[..byte].trim_end_matches(is_word).len()
}

/// O que a palavra antes do cursor vira, se for uma destas e nada vier depois dela.
pub fn expand(lines: &[String], cursor: Pos, indent: usize, enter: bool, own: &[Template]) -> Option<Expansion> {
    let line = &lines[cursor.line];
    let start = Pos::new(cursor.line, word_start(line, cursor.byte));
    let (head, word, after) = (&line[..start.byte], &line[start.byte..cursor.byte], &line[cursor.byte..]);
    let end = Pos::new(cursor.line, line.len());
    let alone = head.trim().is_empty();
    if word.is_empty() || !after.trim().is_empty() || !is_code(lines, start) {
        return None;
    }
    if let Some(template) = find(own, word) {
        // Com Enter só os da IDE: quem escreveu o nome pode querer só quebrar a linha
        let usual = enter && WITH_ENTER.iter().any(|name| name.eq_ignore_ascii_case(word));
        return (alone && (!enter || usual)).then(|| fill(lines, start, end, &marked(&template.code), indent));
    }
    let (name, _, body) = TEMPLATES.iter().find(|(name, ..)| name.eq_ignore_ascii_case(word))?;
    if ONLY_LISTED.contains(name) {
        return None;
    }
    if !alone && !(AFTER_CODE.contains(name) && head.ends_with(char::is_whitespace)) {
        return None;
    }
    if enter && !WITH_ENTER.contains(name) {
        return None;
    }
    // O bloco pode já ter o fim dele
    if AFTER_CODE.contains(name) && !Blocks::new(lines).lacks_end(start, lines) {
        return None;
    }
    Some(fill(lines, start, end, body, indent))
}

/// O trecho pedido pelo nome, no lugar da palavra que já estava escrita. Vale em qualquer lugar.
pub fn insert(lines: &[String], cursor: Pos, name: &str, indent: usize, own: &[Template]) -> Option<Expansion> {
    let start = Pos::new(cursor.line, word_start(&lines[cursor.line], cursor.byte));
    let body = match find(own, name) {
        Some(template) => marked(&template.code),
        None => TEMPLATES.iter().find(|(own, ..)| own.eq_ignore_ascii_case(name))?.2.to_owned(),
    };
    Some(fill(lines, start, cursor, &body, indent))
}

/// O nome da rotina em volta desta linha, como `TForm1.Button1Click`.
fn routine_at(lines: &[String], line: usize) -> String {
    let words = ["procedure", "function", "constructor", "destructor"];
    let name = |line: &String| {
        let line = line.trim_start();
        let line = line.get(..6).filter(|w| w.eq_ignore_ascii_case("class ")).map_or(line, |_| &line[6..]);
        let (word, rest) = line.split_once(' ')?;
        let name = rest.trim_start().split(|c| !is_word(c) && c != '.').next()?;
        (words.iter().any(|w| w.eq_ignore_ascii_case(word)) && !name.is_empty()).then(|| name.to_owned())
    };
    lines[..line].iter().rev().find_map(name).unwrap_or_default()
}

fn fill(lines: &[String], start: Pos, end: Pos, body: &str, indent: usize) -> Expansion {
    let body = &body.replace(ROUTINE, &routine_at(lines, start.line));
    let line = &lines[start.line];
    let word = &line[start.byte..end.byte].trim_end();
    let next = lines[start.line + 1..].iter().find(|l| !l.trim().is_empty());
    let next = next.and_then(|l| l.trim_start().split(|c: char| !c.is_alphanumeric()).next());
    let body = match next.is_some_and(|w| w.eq_ignore_ascii_case("else")) {
        true => body.trim_end_matches(';'),
        false => body,
    };

    let margin = &line[..(line.len() - line.trim_start().len()).min(start.byte)];
    let (mut text, mut at) = (String::new(), start);
    let (mut fields, mut last, mut open) = (Vec::new(), start, start);
    for c in body.chars() {
        let piece = match c {
            '|' => {
                last = at;
                continue;
            }
            '«' => {
                open = at;
                continue;
            }
            '»' => {
                fields.push((open, at));
                continue;
            }
            '\n' => {
                text.push('\n');
                at = Pos::new(at.line + 1, 0);
                margin.to_owned()
            }
            '\t' => " ".repeat(indent),
            c => c.to_string(),
        };
        at.byte += piece.len();
        text.push_str(&piece);
    }
    // A palavra fica como a pessoa escreveu
    let whole = |t: &str| t.eq_ignore_ascii_case(word) && !text[t.len()..].starts_with(is_word);
    if text.get(..word.len()).is_some_and(whole) {
        text.replace_range(..word.len(), word);
    }
    Expansion { start, end, text, fields, last }
}

/// Lê os templates de um arquivo do Delphi (`.xml`) ou do Lazarus (`.dci`).
pub fn import(text: &str) -> Result<Vec<Template>, String> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let found = if text.trim_start().starts_with('<') { from_delphi(&text)? } else { from_lazarus(&text) };
    let found: Vec<Template> = found.into_iter().filter(|t| is_name(&t.name) && !t.code.trim().is_empty()).collect();
    if found.is_empty() {
        return Err("Não há templates neste arquivo. Use um .xml do Delphi ou um .dci do Lazarus.".into());
    }
    Ok(found)
}

fn from_delphi(text: &str) -> Result<Vec<Template>, String> {
    let document = roxmltree::Document::parse(text).map_err(|e| format!("O arquivo tem um erro: {e}"))?;
    let nodes = |name: &'static str| document.descendants().filter(move |n| n.tag_name().name() == name);
    let mut result = Vec::new();
    for node in nodes("template") {
        let inside = |name: &str| node.descendants().find(|n| n.tag_name().name() == name);
        let Some(code) = inside("code") else { continue };
        let sign = code.attribute("delimiter").unwrap_or("|");
        let mut body = String::new();
        for (index, part) in code.text().unwrap_or_default().split(sign).enumerate() {
            // Os pedaços ímpares estão entre dois sinais
            match part {
                _ if index % 2 == 0 => body.push_str(part),
                "end" => body.push('|'),
                "*" => body.push_str("  "),
                "selected" | "surround" => {}
                name => {
                    let point = node.descendants().find(|n| {
                        n.tag_name().name() == "point" && n.attribute("name") == Some(name)
                    });
                    let text = point.and_then(|p| p.children().find(|n| n.tag_name().name() == "text"));
                    let text = text.and_then(|n| n.text()).map(str::trim).filter(|t| !t.is_empty());
                    body.push_str(&format!("|{}|", text.unwrap_or(name)));
                }
            }
        }
        result.push(Template {
            name: node.attribute("name").unwrap_or_default().to_owned(),
            description: inside("description").and_then(|n| n.text()).unwrap_or_default().trim().to_owned(),
            code: body.trim_matches('\n').to_owned(),
        });
    }
    Ok(result)
}

fn from_lazarus(text: &str) -> Vec<Template> {
    let mut result: Vec<Template> = Vec::new();
    let mut in_attributes = false;
    for line in text.lines() {
        let header = line.strip_prefix('[').and_then(|l| l.trim_end().strip_suffix(']'));
        if let Some((name, description)) = header.and_then(|h| h.split_once('|')) {
            let (name, description) = (name.trim().to_owned(), description.trim().to_owned());
            result.push(Template { name, description, code: String::new() });
        } else if line.starts_with("$(AttributesStart)") || line.starts_with("$(AttributesEnd)") {
            in_attributes = line.starts_with("$(AttributesStart)");
        } else if !in_attributes && let Some(template) = result.last_mut() {
            template.code.push_str(&without_macros(line));
            template.code.push('\n');
        }
    }
    for template in &mut result {
        template.code.truncate(template.code.trim_end().len());
    }
    result
}

/// `$Param(Nome)` vira um campo. As outras macros do Lazarus não existem aqui.
fn without_macros(line: &str) -> String {
    let mut result = String::new();
    let mut rest = line;
    while let Some(at) = rest.find('$') {
        result.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let name = &rest[..rest.len() - rest.trim_start_matches(char::is_alphanumeric).len()];
        let call = rest[name.len()..].strip_prefix('(').and_then(|r| r.split_once(')'));
        match call.filter(|_| name.starts_with(char::is_alphabetic)) {
            Some((value, after)) => {
                let value = value.split(',').next().unwrap_or_default().trim();
                if name.eq_ignore_ascii_case("Param") {
                    result.push_str(&format!("|{}|", if value.is_empty() { "Valor" } else { value }));
                } else if name.eq_ignore_ascii_case("AddSemicolon") {
                    result.push(';');
                } else if name.eq_ignore_ascii_case("ProcedureName") {
                    result.push_str(ROUTINE);
                }
                rest = after;
            }
            None => result.push('$'),
        }
    }
    result + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(code: &str, enter: bool) -> Option<Expansion> {
        let (left, right) = code.split_once('|').unwrap();
        let lines: Vec<String> = format!("{left}{right}").split('\n').map(str::to_owned).collect();
        let byte = left.len() - left.rfind('\n').map_or(0, |n| n + 1);
        expand(&lines, Pos::new(left.matches('\n').count(), byte), 2, enter, &[])
    }

    #[test]
    fn expands_a_word() {
        let found = of("begin\n  Try|\nend;", true).unwrap();
        assert_eq!(found.text, "Try\n    \n  finally\n    \n  end;");
        assert_eq!((found.start, found.last), (Pos::new(1, 2), Pos::new(2, 4)));
        let found = of("begin\n  trye|\nend;", false).unwrap();
        assert_eq!(found.fields, [(Pos::new(4, 7), Pos::new(4, 8)), (Pos::new(4, 10), Pos::new(4, 19))]);
        assert_eq!(of("  if A then begin|\n  else B;", true).unwrap().text, "begin\n    \n  end");
        let found = of("begin\n  case|\nend;", false).unwrap();
        assert_eq!((found.text.as_str(), found.last), ("case X of\n    0: ;\n  end;", Pos::new(2, 7)));
    }

    #[test]
    fn leaves_other_code_alone() {
        for code in ["  if|", "  for|", "  entry|", "  A.try|", "  try| A", "{\n  try|\n}", "  // begin|"] {
            assert_eq!(of(code, true), None, "{code}");
        }
        for code in ["  x := if|", "  try|;", "begin|\nend;"] {
            assert_eq!(of(code, false), None, "{code}");
        }
    }

    #[test]
    fn uses_the_ones_of_the_person() {
        let own = [
            Template { name: "msg".into(), code: "ShowMessage(|'texto'|);".into(), ..Default::default() },
            Template { name: "se".into(), code: "if |A| then\n  |;".into(), ..Default::default() },
        ];
        let lines = ["  msg".to_owned(), "  X := msg".to_owned()];
        let found = expand(&lines, Pos::new(0, 5), 2, false, &own).unwrap();
        assert_eq!((found.text.as_str(), found.last), ("ShowMessage('texto');", Pos::new(0, 23)));
        assert_eq!(found.fields, [(Pos::new(0, 14), Pos::new(0, 21))]);
        assert!(expand(&lines, Pos::new(0, 5), 2, true, &own).is_none(), "com Enter não");
        assert!(expand(&lines, Pos::new(1, 10), 2, false, &own).is_none());
        // Pelo nome, vale em qualquer lugar, e troca o que já foi escrito dele
        let found = insert(&lines, Pos::new(1, 8), "SE", 2, &own).unwrap();
        assert_eq!((found.text.as_str(), found.last), ("if A then\n    ;", Pos::new(2, 4)));
        assert_eq!((found.start, found.end), (Pos::new(1, 7), Pos::new(1, 8)));
        let names: Vec<String> = all(&own).into_iter().map(|t| t.name).collect();
        assert!(names.is_sorted() && names.len() == TEMPLATES.len() + 2, "{names:?}");
        for template in built_in() {
            let body = TEMPLATES.iter().find(|(name, ..)| *name == template.name).unwrap().2;
            assert_eq!(marked(&template.code), body.replace('\t', "  "));
        }
    }

    #[test]
    fn brings_the_ones_of_lazarus() {
        // Os nomes do codetemplates.dci do Lazarus 4
        let lazarus = "arrayd arrayc cases be casee classf classd classc d fors forb function hexc ifs ifb ife \
            ifeb procedure ofall trye tryf trycf whileb whiles withb b withs withc fpc todo w prws prwd pirws \
            pirwd psrw pdrwd pdrws is si sid bs sb sbd ih";
        let mut seen = std::collections::HashSet::new();
        assert!(TEMPLATES.iter().all(|(name, about, _)| is_name(name) && !about.is_empty() && seen.insert(name)));
        for name in lazarus.split_whitespace() {
            assert!(seen.contains(&name), "{name}");
        }
        let lines = ["procedure TForm1.Abrir(A: Integer);", "begin", "  w", "  X := is"].map(str::to_owned);
        let found = insert(&lines, Pos::new(2, 3), "w", 2, &[]).unwrap();
        assert_eq!((found.text.as_str(), found.last), ("WriteLn('TForm1.Abrir ');", Pos::new(2, 25)));
        let found = insert(&lines, Pos::new(3, 9), "is", 2, &[]).unwrap();
        assert_eq!((found.text.as_str(), found.fields.len()), ("IntToStr(Valor)", 1));
        assert!(expand(&lines, Pos::new(2, 3), 2, false, &[]).is_none(), "curto demais para o Tab");
        assert!(of("  trycf|", false).unwrap().text.ends_with("Objeto.Free;\n  end;"));
        assert!(of("procedure|", true).is_none() && of("procedure|", false).is_some());
    }

    #[test]
    fn imports_from_delphi_and_lazarus() {
        let xml = r#"<?xml version="1.0" encoding="utf-8" ?>
<codetemplate xmlns="http://schemas.borland.com/Delphi/2005/codetemplates" version="1.0.0">
<template name="fori" invoke="manual"><point name="ctrlvar"><text>I</text></point>
<point name="fim"><hint>x</hint></point><description>for com begin</description>
<code language="Delphi" delimiter="|"><![CDATA[for |ctrlvar| := 0 to |fim| do
begin
|*||selected||end|
end;
]]></code></template></codetemplate>"#;
        let found = import(xml).unwrap();
        assert_eq!((found[0].name.as_str(), found[0].description.as_str()), ("fori", "for com begin"));
        assert_eq!(found[0].code, "for |I| := 0 to |fim| do\nbegin\n  |\nend;");
        let dci = "[casee | case com else]\r\n$(AttributesStart)\r\nEnableMakros=true\r\n$(AttributesEnd)\r\n\
                   case $Param(var) of\r\n  : |;\r\nend$AddSemicolon()\r\n[x y | não é um nome]\r\nA\r\n\
                   [cor | cor]\r\n$FF00\r\n";
        let found = import(dci).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].code, "case |var| of\n  : |;\nend;");
        assert_eq!(found[1].code, "$FF00");
        let found = import("[w | x]\nwriteln('$ProcedureName() '|)$AddSemicolon()\n").unwrap();
        assert_eq!(found[0].code, "writeln('$ProcedureName() '|);");
        assert!(import("nada").is_err() && import("<a>").is_err());
    }
}
