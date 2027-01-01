//! Model: o que se mostra de um nome quando o mouse para nele, e o comentário escrito acima dele.

use std::path::PathBuf;

/// Um comentário maior do que isso é cortado.
const MAX_LINES: usize = 14;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NameInfo {
    /// Como `procedure TForm1.Button1Click(Sender: TObject)`.
    pub declaration: String,
    pub comment: String,
    /// Onde foi declarado. None: faz parte do compilador.
    pub file: Option<PathBuf>,
    /// A partir de 1. Zero: a unit inteira.
    pub line: usize,
}

/// O comentário que acaba na linha logo acima de `line`, sem as marcas dele.
pub fn comment_above(lines: &[&str], line: usize) -> String {
    let Some(last) = line.checked_sub(1).filter(|i| *i < lines.len()) else { return String::new() };
    let text = |index: usize| lines[index].trim();
    let mut first = last;
    if text(last).starts_with("//") {
        while first > 0 && text(first - 1).starts_with("//") {
            first -= 1;
        }
        let lines = (first..=last).map(|i| text(i).trim_start_matches('/'));
        return clean(&lines.collect::<Vec<_>>().join("\n"));
    }
    let (open, close) = match text(last) {
        t if t.ends_with('}') => ("{", "}"),
        t if t.ends_with("*)") => ("(*", "*)"),
        _ => return String::new(),
    };
    while !text(first).contains(open) {
        if first == 0 {
            return String::new();
        }
        first -= 1;
    }
    let whole = (first..=last).map(text).collect::<Vec<_>>().join("\n");
    // Depois de um código na mesma linha, ele fala desse código; {$...} é uma ordem ao compilador
    let inside = whole.strip_prefix(open).and_then(|t| t.strip_suffix(close));
    let inside = inside.filter(|t| !t.starts_with('$') && !t.contains(close));
    inside.map(clean).unwrap_or_default()
}

fn clean(text: &str) -> String {
    let text = if text.contains("</") || text.contains("/>") { without_tags(text) } else { text.to_owned() };
    let lines = text.lines().map(|line| line.trim().trim_start_matches('*').trim());
    // Uma linha só de traços é enfeite
    let mut lines: Vec<&str> = lines.filter(|line| line.chars().any(char::is_alphanumeric)).collect();
    if lines.len() > MAX_LINES {
        lines.truncate(MAX_LINES);
        lines.push("...");
    }
    lines.join("\n")
}

/// Os comentários em XML do Delphi, como `<summary>` e `<param name="X">`, em texto comum.
fn without_tags(text: &str) -> String {
    // Uma quebra de linha no meio do texto não quer dizer nada: só as marcas separam
    let text = text.replace('\n', " ");
    let mut result = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find('<') {
        result.push_str(&rest[..at]);
        rest = &rest[at..];
        let is_tag = rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
        let Some(end) = rest.find('>').filter(|_| is_tag) else {
            result.push('<');
            rest = &rest[1..];
            continue;
        };
        let tag = &rest[1..end];
        // O valor do primeiro atributo: name="X" ou cref="X"
        let value = tag.split('"').nth(1).unwrap_or("");
        match tag.split([' ', '/']).next().unwrap_or("") {
            "param" | "typeparam" => result += &format!("\n{value}: "),
            "returns" => result += "\nRetorna: ",
            "exception" => result += &format!("\nErro {value}: "),
            "see" | "seealso" | "paramref" | "typeparamref" => result += value,
            "summary" | "remarks" | "para" | "br" | "example" => result.push('\n'),
            _ => {}
        }
        rest = &rest[end + 1..];
    }
    result.push_str(rest);
    let lines = result.lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "));
    let joined = lines.collect::<Vec<_>>().join("\n");
    [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&amp;", "&")]
        .iter()
        .fold(joined, |text, (from, to)| text.replace(from, to))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn above(text: &str) -> String {
        let lines: Vec<&str> = text.split('\n').collect();
        comment_above(&lines, lines.len() - 1)
    }

    #[test]
    fn reads_the_comment_above() {
        assert_eq!(above("x;\n  // Um\r\n  // dois\r\nprocedure A;"), "Um\ndois");
        assert_eq!(above("{ Soma\n  tudo }\nprocedure A;"), "Soma\ntudo");
        assert_eq!(above("(*\n * Soma\n * tudo\n *)\nprocedure A;"), "Soma\ntudo");
        assert_eq!(above("//-------\n// Soma\n//-------\nprocedure A;"), "Soma");
        for text in [
            "procedure A;",
            "// Longe\n\nprocedure A;",
            "{$IFDEF X}\nprocedure A;",
            "B: Integer; // do B\nA: Integer;",
            "B: Integer; { do B }\nA: Integer;",
            "{ a } B: Integer; { do B }\nA: Integer;",
            "sem abrir }\nA: Integer;",
        ] {
            assert_eq!(above(text), "", "{text}");
        }
        let long = "// linha\n".repeat(30) + "procedure A;";
        assert_eq!(above(&long).lines().count(), MAX_LINES + 1);
    }

    #[test]
    fn reads_the_xml_comments() {
        let text = "/// <summary>\n///   Soma <c>A</c> e <paramref name=\"B\"/>, se A &lt; B\n/// </summary>\n\
                    /// <param name=\"A\">O primeiro</param>\n/// <returns>\n///   O total\n/// </returns>\nfunction S;";
        assert_eq!(above(text), "Soma A e B, se A < B\nA: O primeiro\nRetorna: O total");
        assert_eq!(above("/// <summary>Uma frase\n/// em duas linhas</summary>\nx;"), "Uma frase em duas linhas");
        assert_eq!(above("// se A < B e B > 0\nx"), "se A < B e B > 0");
    }
}
