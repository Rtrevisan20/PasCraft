//! Model: o que muda no texto dos arquivos quando o projeto troca de nome.

use super::pascraft_lpi::escape;
use super::pascraft_project::parse_xml;
use super::pascraft_unit_sync::{apply, code_tokens, rename_unit, set_program_title};

/// Os arquivos que têm o nome do projeto, na pasta dele.
pub const PROJECT_FILES: [&str; 6] = ["lpi", "lpr", "dpr", "res", "ico", "lps"];

/// O título e o executável de cada modo, quando ainda são os do nome antigo. Um que a pessoa
/// escolheu fica. O programa na lista de units é com `rename_unit_file`.
pub fn rename_in_lpi(text: &str, old: &str, new: &str) -> Option<String> {
    let xml = parse_xml(text).ok()?;
    let mut changes = Vec::new();
    for node in xml.descendants() {
        let parent = node.parent().map(|p| p.tag_name().name()).unwrap_or_default();
        let Some(value) = node.attribute_node("Value") else { continue };
        let range = value.range_value();
        match (parent, node.tag_name().name()) {
            ("General", "Title") if value.value() == old => changes.push((range, escape(new))),
            ("Target", "Filename") => {
                let raw = &text[range.clone()];
                let start = raw.rfind(['/', '\\']).map_or(0, |at| at + 1);
                let name = &raw[start..];
                let stem = match name.to_ascii_lowercase().strip_suffix(".exe") {
                    Some(stem) => &name[..stem.len()],
                    None => name,
                };
                if stem.eq_ignore_ascii_case(&escape(old)) {
                    let start = range.start + start;
                    changes.push((start..start + stem.len(), escape(new)));
                }
            }
            _ => {}
        }
    }
    Some(apply(text, changes))
}

/// O `program`, o .res e o título, se ele era o nome antigo.
pub fn rename_in_program(source: &str, old: &str, new: &str) -> String {
    let source = rename_unit(source, old, new, &["res"]);
    let header = match code_tokens(&source).get(..2) {
        Some([kind, name]) if (kind.is("program") || kind.is("library")) && name.is(old) => {
            Some(name.range.clone())
        }
        _ => None,
    };
    let source = apply(&source, header.map(|range| (range, new.to_owned())).into_iter().collect());
    let plain = |text: &str| text.split_whitespace().collect::<String>();
    if plain(&set_program_title(&source, old)) == plain(&source) {
        return set_program_title(&source, new);
    }
    source
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_what_had_the_old_name() {
        let lpi = |title: &str, a: &str, b: &str| {
            format!(
                "<CONFIG><ProjectOptions><General><Title Value=\"{title}\"/></General><BuildModes><Item>\
                 <CompilerOptions><Target><Filename Value=\"{a}\"/></Target></CompilerOptions></Item></BuildModes>\
                 </ProjectOptions><CompilerOptions><Target><Filename Value=\"{b}\"/></Target></CompilerOptions></CONFIG>"
            )
        };
        let new = rename_in_lpi(&lpi("demo", "bin/demo", r"demo\Demo.exe"), "demo", "loja").unwrap();
        assert_eq!(new, lpi("loja", "bin/loja", r"demo\loja.exe"));
        let own = lpi("Minha loja", "bin/demo2", "caixa.exe");
        assert_eq!(rename_in_lpi(&own, "demo", "loja").unwrap(), own);
    }

    #[test]
    fn changes_the_program() {
        let source = |name: &str, title: &str| {
            format!(
                "program {name}; // demo\nuses Forms, demos;\n{{$R {name}.res}}\nbegin\n  \
                 Application.Title := '{title}';\n  Application.Initialize;\n  {name}.Rodar('demo');\nend."
            )
        };
        let new = rename_in_program(&source("demo", "Meu título"), "demo", "loja");
        assert_eq!(new, source("loja", "Meu título"));
        let new = rename_in_program(&source("demo", "demo"), "demo", "loja");
        assert!(new.contains("Application.Title:='loja';"), "{new}");
        // Sem título, não ganha um
        let plain = "program demo;\nbegin\n  Application.Initialize;\nend.";
        assert_eq!(rename_in_program(plain, "demo", "loja"), plain.replace("demo", "loja"));
    }
}
