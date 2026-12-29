//! Model: lê e troca um valor de cada vez em um .lpi, sem mexer no resto do arquivo.

use roxmltree::Node;

use super::pascraft_project::parse_xml;

pub fn escape(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    // Dentro de um atributo, a quebra de linha viraria um espaço
    text.replace('\r', "").replace('\n', "&#xA;")
}

fn walk<'a>(root: Node<'a, 'a>, path: &[&str]) -> (Node<'a, 'a>, usize) {
    let mut node = root;
    for (depth, tag) in path.iter().enumerate() {
        match node.children().find(|n| n.has_tag_name(*tag)) {
            Some(child) => node = child,
            None => return (node, depth),
        }
    }
    (node, path.len())
}

/// O atributo de um elemento. `path` começa dentro de `<CONFIG>`.
pub fn attribute(text: &str, path: &[&str], name: &str) -> Option<String> {
    let xml = parse_xml(text).ok()?;
    let (node, depth) = walk(xml.root_element(), path);
    (depth == path.len()).then(|| node.attribute(name).map(str::to_owned))?
}

/// O `Value` de um elemento, como quase tudo no .lpi.
pub fn value(text: &str, path: &[&str]) -> Option<String> {
    attribute(text, path, "Value")
}

pub fn set_value(text: &str, path: &[&str], value: &str) -> Option<String> {
    set_attribute(text, path, "Value", value)
}

/// Troca o atributo, criando os elementos que faltarem. None se o arquivo não é um XML.
pub fn set_attribute(text: &str, path: &[&str], name: &str, value: &str) -> Option<String> {
    let xml = parse_xml(text).ok()?;
    // As posições não contam a marca do começo do arquivo
    let skip = text.len() - text.trim_start_matches('\u{feff}').len();
    let (node, depth) = walk(xml.root_element(), path);
    let mut result = text.to_owned();
    let start = skip + node.range().start;
    // Onde termina a etiqueta de abertura
    let (mut quoted, mut end) = (false, None);
    for (at, c) in text[start..].char_indices() {
        match c {
            '"' => quoted = !quoted,
            '>' if !quoted => {
                end = Some(start + at);
                break;
            }
            _ => {}
        }
    }
    let end = end?;
    let closed = text[..end].ends_with('/');
    if depth == path.len() {
        let new = escape(value);
        if let Some(old) = node.attribute_node(name) {
            let range = old.range_value();
            result.replace_range(skip + range.start..skip + range.end, &new);
        } else {
            result.insert_str(if closed { end - 1 } else { end }, &format!(" {name}=\"{new}\""));
        }
        return Some(result);
    }
    let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let indent = |level: usize| format!("{line}{}", "  ".repeat(level + 1));
    let mut block = String::new();
    let last = path.len() - 1;
    for (level, tag) in path.iter().enumerate().take(last).skip(depth) {
        block += &format!("{}<{tag}>", indent(level));
    }
    block += &format!("{}<{} {name}=\"{}\"/>", indent(last), path[last], escape(value));
    for (level, tag) in path.iter().enumerate().take(last).skip(depth).rev() {
        block += &format!("{}</{tag}>", indent(level));
    }
    let empty = closed || text[end + 1..].starts_with("</");
    if empty {
        block += &format!("{line}{}", "  ".repeat(depth));
    }
    if closed {
        let tag = node.tag_name().name();
        result.replace_range(end - 1..=end, &format!(">{block}</{tag}>"));
    } else {
        result.insert_str(end + 1, &block);
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_what_was_asked() {
        let text = "<CONFIG>\n  <A x=\"1 > 0\">\n    <B Value=\"1\"/>\n  </A>\n  <C k=\"/\"/>\n</CONFIG>\n";
        let text = set_value(text, &["A", "B"], "a \"b\" & c\nd").unwrap();
        assert_eq!(value(&text, &["A", "B"]).as_deref(), Some("a \"b\" & c\nd"));
        let text = set_value(&text, &["A", "D", "E"], "2").unwrap();
        let text = set_attribute(&text, &["A", "D", "E"], "Other", "3").unwrap();
        let text = set_value(&text, &["C", "F"], "4").unwrap();
        assert_eq!(
            text,
            "<CONFIG>\n  <A x=\"1 > 0\">\n    <D>\n      <E Value=\"2\" Other=\"3\"/>\n    </D>\n    \
             <B Value=\"a &quot;b&quot; &amp; c&#xA;d\"/>\n  </A>\n  <C k=\"/\">\n    \
             <F Value=\"4\"/>\n  </C>\n</CONFIG>\n"
        );
        assert_eq!(value(&text, &["A", "Z"]), None);
        assert_eq!(set_value("nada", &["A"], "1"), None);
        let marked = set_value("\u{feff}<CONFIG><A Value=\"1\"/></CONFIG>", &["A"], "22").unwrap();
        assert_eq!(marked, "\u{feff}<CONFIG><A Value=\"22\"/></CONFIG>");
    }
}
