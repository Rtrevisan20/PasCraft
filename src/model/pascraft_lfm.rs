//! Model: copiar e colar componentes, no texto do .lfm.
//!
//! O que vai para a área de transferência é o mesmo texto que o Lazarus usa, então dá para
//! copiar de uma IDE e colar na outra.

use std::collections::HashMap;

struct Header<'a> {
    indent: usize,
    name: &'a str,
    class: &'a str,
}

fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// "  object Button1: TButton"
fn header(line: &str) -> Option<Header<'_>> {
    let text = line.trim_start_matches(' ');
    let rest = ["object ", "inherited ", "inline "].iter().find_map(|w| text.strip_prefix(w))?;
    let (name, class) = rest.split_once(':')?;
    let class = class.trim();
    // Em um formulário herdado, a posição vem junto: TButton[0]
    let class = class.split([' ', '[']).next().unwrap_or(class);
    let (name, indent) = (name.trim(), line.len() - text.len());
    (is_name(name) && is_name(class)).then_some(Header { indent, name, class })
}

/// "  Prop = Valor", com o recuo.
fn property(line: &str) -> Option<(usize, &str, &str)> {
    let (prop, value) = line.split_once(" = ")?;
    let name = prop.trim_start_matches(' ');
    let valid = !name.is_empty() && name.split('.').all(is_name);
    valid.then_some((prop.len() - name.len(), name, value.trim()))
}

/// Os outros formulários e data modules que este usa, em minúsculas: "dados" em
/// `Connection = Dados.Conn`.
pub fn linked_forms(lfm: &str) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for (_, _, value) in lfm.lines().filter_map(property) {
        if let Some((root, name)) = value.split_once('.')
            && is_name(root)
            && is_name(name)
        {
            result.push(root.to_lowercase());
        }
    }
    result.sort_unstable();
    result.dedup();
    result
}

/// Onde termina o componente que começa em `start`.
fn end_of(lines: &[&str], start: usize, indent: usize) -> Option<usize> {
    let is_end = |line: &&str| line.trim_start_matches(' ') == "end" && line.len() == indent + 3;
    Some(start + lines[start..].iter().position(is_end)?)
}

/// O nome e a classe de cada componente, sem o formulário e sem os frames, que são do projeto.
pub fn components(lfm: &str) -> Vec<(&str, &str)> {
    let frame = |line: &str| line.trim_start().starts_with("inline ");
    let lines = lfm.lines().skip(1).filter(|line| !frame(line));
    lines.filter_map(header).map(|h| (h.name, h.class)).collect()
}

/// Tira os componentes destas classes, com o que está dentro deles. Devolve o texto e os nomes de
/// todos os que saíram.
pub fn remove_classes(lfm: &str, classes: &[String]) -> (String, Vec<String>) {
    let lines: Vec<&str> = lfm.split_inclusive('\n').collect();
    let bare: Vec<&str> = lines.iter().map(|line| line.trim_end()).collect();
    let (mut text, mut names) = (String::with_capacity(lfm.len()), Vec::new());
    let mut index = 0;
    while index < lines.len() {
        let gone = header(bare[index])
            .filter(|h| index > 0 && classes.iter().any(|c| c.eq_ignore_ascii_case(h.class)))
            .and_then(|h| end_of(&bare, index, h.indent));
        match gone {
            Some(end) => {
                names.extend(bare[index..=end].iter().filter_map(|l| header(l)).map(|h| h.name.to_owned()));
                index = end;
            }
            None => text.push_str(lines[index]),
        }
        index += 1;
    }
    (text, names)
}

/// Tira as propriedades que apontam para estes componentes, como `DataSet = Doce1`.
pub fn unlink(lfm: &str, names: &[String]) -> String {
    let lost = |line: &str| {
        property(line).is_some_and(|(_, _, value)| names.iter().any(|n| n.eq_ignore_ascii_case(value)))
    };
    lfm.split_inclusive('\n').filter(|line| !lost(line)).collect()
}

/// A classe de um formulário herdado de outro. None se ele não é herdado.
pub fn inherited_class(lfm: &str) -> Option<&str> {
    let line = lfm.trim_start_matches('\u{feff}').lines().next()?;
    line.starts_with("inherited ").then(|| header(line))?.map(|h| h.class)
}

/// O nome e a classe do formulário.
pub fn form_name(lfm: &str) -> Option<(&str, &str)> {
    header(lfm.trim_start_matches('\u{feff}').lines().next()?).map(|h| (h.name, h.class))
}

/// O nome antigo e o novo de um formulário. A classe é o nome com um T na frente.
pub struct FormRename<'a> {
    pub name: (&'a str, &'a str),
    pub class: (&'a str, &'a str),
}

/// Troca o nome de um formulário no .lfm dele (`own`) ou em outro que o usa: um frame dentro
/// do formulário, ou um componente dele, como em `DataSource = Dados.Source1`.
pub fn rename_form(lfm: &str, rename: &FormRename, own: bool) -> String {
    let (old, new) = rename.name;
    let mut result = String::with_capacity(lfm.len());
    for (index, whole) in lfm.split_inclusive('\n').enumerate() {
        let line = whole.trim_end_matches(['\r', '\n']);
        let mark = if line.starts_with('\u{feff}') { '\u{feff}'.len_utf8() } else { 0 };
        let changed = if let Some(h) = header(&line[mark..]) {
            let root = own && index == 0;
            let class = h.class.eq_ignore_ascii_case(rename.class.0);
            (root || class).then(|| {
                let (start, _) = line.split_at(line.find(h.name).unwrap_or(0));
                let name = if root { new } else { h.name };
                let class = if class { rename.class.1 } else { h.class };
                let rest = line.split_once(':').map_or("", |(_, rest)| rest.trim_start());
                format!("{start}{name}: {class}{}", &rest[h.class.len()..])
            })
        } else if let Some((indent, prop, value)) = property(line) {
            let start = &line[..line.len() - line.split_once(" = ").map_or("", |p| p.1).len()];
            // O LCL muda o título junto, quando ele ainda é o nome
            let caption = own && indent == 2 && prop == "Caption" && value == format!("'{old}'");
            let head = value.get(..old.len()).filter(|h| h.eq_ignore_ascii_case(old));
            let rest = head.map(|_| &value[old.len()..]);
            if caption {
                Some(format!("{start}'{new}'"))
            } else {
                let rest = rest.filter(|r| r.is_empty() || r.starts_with('.'));
                rest.map(|rest| format!("{start}{new}{rest}"))
            }
        } else {
            None
        };
        result.push_str(changed.as_deref().unwrap_or(line));
        result.push_str(&whole[line.len()..]);
    }
    result
}

/// O texto destes componentes, com o que está dentro deles. Um componente que vem do formulário
/// de origem fica de fora: aqui só está a diferença.
pub fn copy(lfm: &str, names: &[String]) -> String {
    let lines: Vec<&str> = lfm.lines().collect();
    let mut result = String::new();
    // A primeira linha é o formulário
    let mut index = 1;
    while index < lines.len() {
        if let Some(header) = header(lines[index])
            && names.iter().any(|n| n == header.name)
            && !lines[index].trim_start().starts_with("inherited ")
            && let Some(end) = end_of(&lines, index, header.indent)
        {
            for line in &lines[index..=end] {
                result += line.get(header.indent..).unwrap_or(line);
                result += "\r\n";
            }
            index = end;
        }
        index += 1;
    }
    result
}

/// As classes e os nomes dos componentes de fora. None se o texto não é de componentes.
pub fn blocks(text: &str) -> Option<Vec<(&str, &str)>> {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut result = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if !lines[index].is_empty() {
            let header = header(lines[index])?;
            index = end_of(&lines, index, header.indent)?;
            result.push((header.class, header.name));
        }
        index += 1;
    }
    (!result.is_empty()).then_some(result)
}

/// O evento e o método de uma linha como `OnClick = Button1Click`.
fn link(line: &str) -> Option<(&str, &str)> {
    let (_, name, value) = property(line)?;
    let event = name.rsplit('.').next().unwrap_or(name);
    let is_event = event.strip_prefix("On").is_some_and(|e| e.starts_with(char::is_uppercase));
    (is_event && is_name(value)).then_some((event, value))
}

/// Todos os eventos ligados, na ordem do texto.
pub fn links(lfm: &str) -> Vec<(&str, &str)> {
    lfm.lines().filter_map(link).collect()
}

/// Tira os eventos que chamam métodos que não existem no código de destino.
pub fn keep_links(text: &str, exists: impl Fn(&str) -> bool) -> String {
    let lost = |line: &str| link(line).is_some_and(|(_, method)| !exists(method));
    text.lines().filter(|line| !lost(line)).map(|line| format!("{line}\r\n")).collect()
}

/// Põe os componentes de `text` no formulário e devolve o novo texto e os nomes deles.
///
/// `parent`: quem recebe; vazio é o formulário. `is_icon`: classes que só aparecem no
/// designer, e ficam sempre no formulário. `taken`: posições já ocupadas no destino.
pub fn paste(
    lfm: &str,
    parent: &str,
    text: &str,
    is_icon: impl Fn(&str) -> bool,
    taken: &[(i32, i32)],
) -> Option<(String, Vec<String>)> {
    blocks(text)?;
    let clip: Vec<&str> = text.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect();
    let target: Vec<&str> = lfm.lines().collect();

    // Um nome já usado ganha um número novo
    let mut used: Vec<String> =
        target.iter().filter_map(|l| header(l)).map(|h| h.name.to_lowercase()).collect();
    let mut names: HashMap<String, String> = HashMap::new();
    for header in clip.iter().filter_map(|line| header(line)) {
        let mut name = header.name.to_owned();
        if used.contains(&name.to_lowercase()) {
            let base = header.class.strip_prefix(['T', 't']).unwrap_or(header.class);
            let free = (1..).map(|n| format!("{base}{n}"));
            name = free.into_iter().find(|n| !used.contains(&n.to_lowercase()))?;
        }
        used.push(name.to_lowercase());
        names.insert(header.name.to_lowercase(), name);
    }
    let renamed = |name: &str| names.get(&name.to_lowercase());

    // Os componentes de fora, cada um com as suas linhas
    let mut tops = Vec::new();
    let mut index = 0;
    while index < clip.len() {
        let header = header(clip[index])?;
        let end = end_of(&clip, index, header.indent)?;
        tops.push((header, &clip[index..=end]));
        index = end + 1;
    }
    let position = |(top, lines): &(Header, &[&str])| {
        let read = |wanted: &str| {
            let own = lines.iter().filter_map(|line| property(line));
            let mut own = own.filter(|(indent, ..)| *indent == top.indent + 2);
            own.find(|(_, name, _)| *name == wanted).and_then(|(.., v)| v.parse::<i32>().ok())
        };
        Some((read("Left")?, read("Top")?))
    };
    // Em cima do original não daria para ver que colou
    let places: Vec<_> = tops.iter().filter_map(position).collect();
    let shift = (0..100).map(|n| n * 8).find(|shift| {
        places.iter().all(|(x, y)| !taken.contains(&(x + shift, y + shift)))
    })?;

    let (mut inside, mut root) = (Vec::new(), Vec::new());
    let start = match parent {
        "" => 0,
        name => target.iter().position(|l| header(l).is_some_and(|h| h.name == name))?,
    };
    let parent_indent = header(target[start])?.indent;
    let mut selected = Vec::new();
    for (top, lines) in &tops {
        let icon = is_icon(top.class);
        let (list, indent) =
            if icon { (&mut root, 2) } else { (&mut inside, parent_indent + 2) };
        selected.extend(renamed(top.name).cloned());
        for line in *lines {
            let mut text = line.get(top.indent..).unwrap_or(line).to_owned();
            if let Some(header) = header(line) {
                let new = renamed(header.name)?;
                text = text.replacen(&format!(" {}:", header.name), &format!(" {new}:"), 1);
            } else if let Some((at, name, value)) = property(line) {
                let new = match (name, value.parse::<i32>()) {
                    ("Left" | "Top", Ok(value)) if at == top.indent + 2 => {
                        Some((value + shift).to_string())
                    }
                    _ => renamed(value).cloned(),
                };
                if let Some(new) = new {
                    text = format!("{}{name} = {new}", " ".repeat(at - top.indent));
                }
            }
            list.push(format!("{}{text}", " ".repeat(indent)));
        }
    }

    let inside_at = end_of(&target, start, parent_indent)?;
    let root_at = end_of(&target, 0, 0)?;
    let mut result = String::with_capacity(lfm.len() + text.len());
    for (index, line) in target.iter().enumerate() {
        let new = (index == inside_at).then_some(&inside).into_iter().flatten();
        for line in new.chain((index == root_at).then_some(&root).into_iter().flatten()) {
            result += line;
            result += "\r\n";
        }
        result += line;
        result += "\r\n";
    }
    Some((result, selected))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORM: &str = "object Form1: TForm1\r\n  Left = 300\r\n  Caption = 'object X: TX'\r\n\
        \x20 object Panel1: TPanel\r\n    Left = 8\r\n    Top = 16\r\n    PopupMenu = PopupMenu1\r\n\
        \x20   object Button1: TButton\r\n      Left = 4\r\n      Top = 4\r\n      OnClick = Button1Click\r\n    end\r\n\
        \x20   object Grid1: TGrid\r\n      Columns = <      \r\n        item\r\n          Width = 50\r\n        end>\r\n    end\r\n  end\r\n\
        \x20 object PopupMenu1: TPopupMenu\r\n    Left = 90\r\n    Top = 90\r\n  end\r\nend\r\n";

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn removes_a_class_with_what_is_inside() {
        let classes = ["tpanel".to_owned(), "TForm1".to_owned()];
        let (text, names) = remove_classes(FORM, &classes);
        assert_eq!(names, ["Panel1", "Button1", "Grid1"]);
        assert_eq!(
            text,
            "object Form1: TForm1\r\n  Left = 300\r\n  Caption = 'object X: TX'\r\n\
             \x20 object PopupMenu1: TPopupMenu\r\n    Left = 90\r\n    Top = 90\r\n  end\r\nend\r\n"
        );
        let (text, names) = remove_classes(FORM, &["TPopupMenu".to_owned()]);
        assert_eq!(names, ["PopupMenu1"]);
        let text = unlink(&text, &names);
        assert!(!text.contains("PopupMenu1") && text.contains("OnClick = Button1Click"), "{text}");
        assert_eq!(remove_classes(FORM, &["TX".to_owned()]), (FORM.to_owned(), Vec::new()));
        let all: Vec<_> = components(FORM).into_iter().map(|(name, _)| name).collect();
        assert_eq!(all, ["Panel1", "Button1", "Grid1", "PopupMenu1"]);
    }

    #[test]
    fn copies_with_the_children() {
        let text = copy(FORM, &names(&["Panel1", "Button1", "PopupMenu1"]));
        assert_eq!(blocks(&text).unwrap(), [("TPanel", "Panel1"), ("TPopupMenu", "PopupMenu1")]);
        assert!(text.starts_with("object Panel1: TPanel\r\n  Left = 8\r\n"));
        assert_eq!(text.matches("Button1: TButton").count(), 1);
        assert!(text.contains("    item\r\n") || text.contains("      item\r\n"), "{text}");
        assert!(copy(FORM, &names(&["Form1"])).is_empty());
        for bad in ["", "ola", "object A: TA\r\n", "object A: TA\r\nend\r\nx", "object A\r\nend"] {
            assert!(blocks(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn pastes_with_new_names() {
        let text = copy(FORM, &names(&["Panel1", "PopupMenu1"]));
        let icon = |class: &str| class == "TPopupMenu";
        let (result, selected) = paste(FORM, "", &text, icon, &[(8, 16), (16, 24)]).unwrap();
        assert_eq!(selected, ["Panel2", "PopupMenu2"]);
        let pasted = copy(&result, &selected);
        assert!(pasted.contains("Left = 24\r\n  Top = 32\r\n  PopupMenu = PopupMenu2"), "{pasted}");
        assert!(pasted.contains("object Button2: TButton\r\n    Left = 4\r\n"), "{pasted}");
        assert!(pasted.contains("OnClick = Button1Click"), "o método continua o mesmo");
        assert_eq!(copy(&result, &names(&["Panel1"])), copy(FORM, &names(&["Panel1"])));

        // Dentro de outro, o ícone continua no formulário
        let (result, selected) = paste(FORM, "Panel1", &text, icon, &[]).unwrap();
        assert!(result.contains("\r\n    object Panel2: TPanel\r\n"), "{result}");
        assert!(result.contains("\r\n  object PopupMenu2: TPopupMenu\r\n"));
        assert_eq!(blocks(&copy(&result, &selected)).unwrap().len(), 2);
        // Recortar e colar mantém o nome
        let other = "object Form2: TForm2\r\nend\r\n";
        assert_eq!(paste(other, "", &text, icon, &[]).unwrap().1, ["Panel1", "PopupMenu1"]);
        assert!(paste(FORM, "Nada", &text, icon, &[]).is_none());
    }

    #[test]
    fn renames_the_form() {
        let rename = FormRename { name: ("Dados", "Base"), class: ("TDados", "TBase") };
        let own = "object Dados: TDados\r\n  Caption = 'Dados'\r\n  object A: TEdit\r\n    \
                   Caption = 'Dados'\r\n    X = Dados\r\n  end\r\nend\r\n";
        assert_eq!(
            rename_form(own, &rename, true),
            "object Base: TBase\r\n  Caption = 'Base'\r\n  object A: TEdit\r\n    \
             Caption = 'Dados'\r\n    X = Base\r\n  end\r\nend\r\n"
        );
        let other = "inherited F: TF\n  Caption = 'Dados'\n  inline Dados1: TDados[2]\n    \
                     S = Dados.Source1\n    T = Dados2.S\n  end\nend\n";
        assert_eq!(
            rename_form(other, &rename, false),
            other.replace("TDados[2]", "TBase[2]").replace("Dados.S", "Base.S")
        );
        assert_eq!(form_name(own), Some(("Dados", "TDados")));
    }

    #[test]
    fn drops_links_to_missing_methods() {
        let text = copy(FORM, &names(&["Button1"]));
        assert!(!keep_links(&text, |_| false).contains("OnClick"));
        assert_eq!(keep_links(&text, |m| m == "Button1Click"), text);
    }
}
