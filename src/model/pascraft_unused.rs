//! Model: das units que o FPC diz não serem usadas, as que podem sair sem mudar o programa.
//!
//! O FPC já deixa de fora as que têm `initialization`. Aqui ficam de fora as outras que fazem falta
//! mesmo sem aparecer no código: na dúvida, a unit não é acusada.
//!
//! As que têm `initialization` e o código não usa ganham outro aviso: só a pessoa sabe se podem sair.

use std::collections::HashSet;
use std::ops::Range;
use std::path::Path;

use super::pascraft_highlight::{Kind, Language, State, tokens};
use super::pascraft_unit_index::UnitIndex;
use super::pascraft_unit_sync::{Token, code_tokens, unit_name, used_units, uses_lists};

/// Uma unit que traz mais do que isto é grande demais para conferir.
const LIMIT: usize = 80;

/// As que todo formulário novo traz: avisar delas seria avisar sempre.
const USUAL: [&str; 6] = ["classes", "sysutils", "forms", "controls", "graphics", "dialogs"];

/// Do Free Pascal: roda ao iniciar só para preparar o que oferece, e não faz falta a quem não a usa.
/// A unit DB sempre a traz.
const QUIET: &str = "fmtbcd";

/// A unit dos componentes de banco. Ela traz os conectores do SQLdb, que se registram ao iniciar, mas
/// só um programa que usa o SQLdb por conta própria sentiria falta deles.
const DATABASE: [&str; 5] =
    ["craftdac.db", "craftdac.memtable", "craftdac.monitor", "craftdac.script", "craftdac.table"];

pub struct Around<'a> {
    pub index: &'a UnitIndex,
    pub ignored: &'a [String],
    /// O código do programa. Vazio: o arquivo não é de um projeto.
    pub program: &'a str,
    pub read: &'a dyn Fn(&Path) -> Option<String>,
}

/// O que o FPC escreve: `Hint: (5023) Unit "Math" not used in Unit1`.
pub fn named_in(text: &str) -> Option<&str> {
    let (name, _) = text.split_once("Unit \"")?.1.split_once("\" not used in ")?;
    Some(name)
}

/// Os trechos entre um `{$IFDEF}` e o `{$ENDIF}` dele, de todos os lados do `{$ELSE}`.
fn conditionals(source: &str) -> Vec<Range<usize>> {
    let (mut state, mut offset, mut depth, mut start) = (State::Code, 0, 0usize, 0);
    let mut result = Vec::new();
    for line in source.split('\n') {
        let (list, next) = tokens(line, state, Language::Pascal);
        for (part, _) in list.into_iter().filter(|(_, kind)| *kind == Kind::Directive) {
            let text = line[part.clone()].to_lowercase();
            let text = text.trim_start_matches(['{', '(', '*']);
            if text.starts_with("$if") && !text.starts_with("$ifend") {
                if depth == 0 {
                    start = offset + part.start;
                }
                depth += 1;
            } else if (text.starts_with("$endif") || text.starts_with("$ifend")) && depth > 0 {
                depth -= 1;
                if depth == 0 {
                    result.push(start..offset + part.end);
                }
            }
        }
        (state, offset) = (next, offset + line.len() + 1);
    }
    if depth > 0 {
        result.push(start..source.len());
    }
    result
}

fn clean(name: &str) -> String {
    name.trim_start_matches('&').to_lowercase()
}

/// Os nomes escritos no código, em minúsculas.
pub fn names_of(source: &str) -> HashSet<String> {
    code_tokens(source).iter().map(|t| clean(t.text)).collect()
}

/// As diretivas que levam um arquivo para dentro do programa, menos o formulário da unit.
fn links(source: &str) -> bool {
    let source = source.to_lowercase();
    ["{$r ", "{$resource ", "{$l ", "{$link ", "{$linklib ", "{$linkframework "].iter().any(|start| {
        source.split(start).skip(1).filter_map(|rest| rest.split('}').next()).any(|file| {
            let file = file.trim().trim_matches('\'');
            !file.ends_with(".lfm") && !file.ends_with(".dfm")
        })
    })
}

/// Está escrito nesta unit que ela roda quando o programa começa ou termina.
fn acts(list: &[Token]) -> bool {
    // Um "class constructor" roda antes do programa
    list.iter().any(|t| t.is("initialization") || t.is("finalization"))
        || list.windows(2).any(|w| w[0].is("class") && (w[1].is("constructor") || w[1].is("destructor")))
}

/// Esta unit faz alguma coisa quando o programa começa ou termina, ou não dá para saber.
fn starts(source: &str) -> bool {
    let list = code_tokens(source);
    if acts(&list) {
        return true;
    }
    // "begin ... end." no lugar de "initialization": sobra um begin
    let Some(body) = list.iter().position(|t| t.is("implementation")) else { return true };
    let mut depth = 0;
    for token in &list[body..] {
        if ["begin", "case", "try", "asm", "record"].iter().any(|word| token.is(word)) {
            depth += 1;
        } else if token.is("end") {
            depth -= 1;
        }
    }
    // Só o "end." da unit não tem par. Qualquer outra conta: não dá para saber
    depth != -1
}

/// Tudo o que entra no programa a partir destas units, sem passar por `own`.
fn reached(first: impl Iterator<Item = String>, own: &str, index: &UnitIndex) -> HashSet<String> {
    let mut left: Vec<String> = first.collect();
    let mut result = HashSet::new();
    while let Some(unit) = left.pop() {
        if unit != own && !result.contains(&unit) {
            left.extend(index.uses(&unit).iter().cloned());
            result.insert(unit);
        }
    }
    result
}

/// Sem esta unit, outra que age sozinha também sairia do programa.
fn brings(unit: &str, others: &HashSet<String>, around: &Around) -> bool {
    if DATABASE.contains(&unit.to_lowercase().as_str()) && !others.contains("sqldb") {
        return false;
    }
    let mut left = vec![unit.to_lowercase()];
    let mut seen: HashSet<String> = left.iter().cloned().collect();
    while let Some(name) = left.pop() {
        // O que não existe neste sistema é de um {$IFDEF}
        let Some(path) = around.index.path(&name) else { continue };
        let Some(source) = (around.read)(path) else { return true };
        let alone = if name == unit.to_lowercase() { acts(&code_tokens(&source)) } else { name != QUIET && starts(&source) };
        if links(&source) || alone || seen.len() > LIMIT {
            return true;
        }
        for (used, _) in used_units(&source) {
            let used = used.to_lowercase();
            if !others.contains(&used) && seen.insert(used.clone()) {
                left.push(used);
            }
        }
    }
    false
}

/// Destas, as que podem sair: o nome como está no código e onde ele está.
pub fn removable(source: &str, names: &[String], around: &Around) -> Vec<(String, usize)> {
    if names.is_empty() {
        return Vec::new();
    }
    let blocks = conditionals(source);
    let list = code_tokens(source);
    let inside = |at: usize| blocks.iter().any(|b| b.contains(&at));
    let conditional: HashSet<String> =
        list.iter().filter(|t| inside(t.range.start)).map(|t| clean(t.text)).collect();
    let accused = |unit: &str| names.iter().any(|n| n.eq_ignore_ascii_case(unit));
    let kept = used_units(source).into_iter().chain(used_units(around.program));
    let kept = kept.map(|(unit, _)| unit.to_lowercase());
    // No programa, a unit continua mesmo que saia daqui
    let in_program = used_units(around.program);
    let stays = |unit: &str| in_program.iter().any(|(u, _)| u.eq_ignore_ascii_case(unit));
    let own = unit_name(source).unwrap_or_default().to_lowercase();
    let others = reached(kept.filter(|u| !accused(u) || stays(u)), &own, around.index);

    let mut result = listed(source, &list, &blocks, around);
    result.retain(|(unit, _)| {
        accused(unit)
            && !around.index.mentioned(unit, &conditional)
            && (others.contains(&unit.to_lowercase()) || !brings(unit, &others, around))
    });
    result
}

/// As que o código não usa, mas que rodam ao iniciar o programa. O FPC não fala delas.
pub fn acting(source: &str, around: &Around) -> Vec<(String, usize)> {
    let list = code_tokens(source);
    // No programa, estar no "uses" só para rodar é o normal
    if !list.first().is_some_and(|t| t.is("unit")) {
        return Vec::new();
    }
    let written = names_of(source);
    let mut result = listed(source, &list, &conditionals(source), around);
    result.retain(|(unit, _)| {
        !USUAL.contains(&unit.to_lowercase().as_str())
            && around.index.offers(unit)
            && !around.index.mentioned(unit, &written)
            && around.index.path(unit).and_then(|path| (around.read)(path)).is_some_and(|unit| {
                let list = code_tokens(&unit);
                // Um operador ou um helper é usado sem o nome dele aparecer
                acts(&list) && !list.iter().any(|t| t.is("operator") || t.is("helper"))
            })
    });
    result
}

/// Os itens dos `uses` de que dá para falar: os conhecidos, não ignorados e longe de um `{$IFDEF}`.
fn listed(source: &str, list: &[Token], blocks: &[Range<usize>], around: &Around) -> Vec<(String, usize)> {
    let mut result = Vec::new();
    for uses in uses_lists(list) {
        for (at, (unit, range)) in uses.iter().enumerate() {
            let from = if at > 0 { uses[at - 1].1.end } else { range.start };
            let to = match uses.get(at + 1) {
                Some((_, next)) => next.start,
                None => source[range.end..].find(';').map_or(source.len(), |end| range.end + end),
            };
            // Ao lado de uma diretiva, a vírgula pode ser de um lado só dela
            let mixed = blocks.iter().any(|b| b.start < to && b.end > from);
            let ignored = around.ignored.iter().any(|i| i.eq_ignore_ascii_case(unit));
            if !ignored && !mixed && around.index.path(unit).is_some() {
                result.push((unit.clone(), range.start));
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::pascraft_unit_index::{Origin, tests as index};

    /// O código de cada unit do ensaio.
    fn read(path: &Path) -> Option<String> {
        let body = match path.file_stem()?.to_str()? {
            "Icones" => "{$R icones.res} end.",
            "Tela" => "{$R *.lfm} procedure X; begin case 1 of 1: end; end; end.",
            "Drivers" => "uses Motor; end.",
            "Motor" => "initialization Registra; end.",
            "Antiga" => "uses Velha; end.",
            "Nova" => "uses Classe; end.",
            "Classe" => "type T = class class constructor Create; end; end.",
            "Pronta" | "Forms" | "Muda" => "procedure X; begin end; initialization X; end.",
            "Propria" => "type T = class class constructor Create; end; end.",
            "CraftDAC.DB" => "uses PQConnection; end.",
            "PQConnection" => "uses SQLdb; initialization Registra; end.",
            "Dados" => "uses FmtBCD; end.",
            "SQLdb" | "FmtBCD" => "initialization Prepara; end.",
            "Soma" => "operator + (a, b: T): T; begin end; initialization X; end.",
            "Velha" => "procedure X; begin end; begin Registra; end.",
            _ => "procedure X; begin end; end.",
        };
        Some(format!("unit U; interface implementation {body}"))
    }

    fn check(source: &str, program: &str, ignored: &[&str]) -> Vec<String> {
        let units = ["Icones", "Tela", "Drivers", "Motor", "Antiga", "Velha", "Nova", "Classe", "Limpa", "Dados", "FmtBCD", "PQConnection", "SQLdb"];
        let mut list: Vec<_> = units.iter().map(|u| (index::unit(u, &[], &[]), Origin::Project)).collect();
        list.push((index::unit("Contas", &[], &["RSoma"]), Origin::Project));
        list.push((index::unit("Usa", &["motor"], &[]), Origin::Project));
        list.push((index::unit("CraftDAC.DB", &["pqconnection"], &[]), Origin::Project));
        let index = index::index(&list);
        let ignored: Vec<String> = ignored.iter().map(|i| i.to_string()).collect();
        let around = Around { index: &index, ignored: &ignored, program, read: &read };
        // O FPC acusou todas, menos a Usa
        let names: Vec<String> = used_units(source).into_iter().map(|(u, _)| u).filter(|u| u != "Usa").collect();
        removable(source, &names, &around).into_iter().map(|(name, _)| name).collect()
    }

    fn unit(uses: &str, body: &str) -> String {
        format!("unit U; interface uses {uses}; implementation {body} end.")
    }

    #[test]
    fn reads_the_compiler() {
        assert_eq!(named_in("Hint: (5023) Unit \"Math\" not used in Unit1"), Some("Math"));
        assert_eq!(named_in("Hint: Parameter \"Key\" not used"), None);
    }

    #[test]
    fn keeps_units_that_act_alone() {
        assert_eq!(check(&unit("Limpa, Icones, Tela, Drivers, Antiga, Nova", ""), "", &[]), ["Limpa", "Tela"]);
        // O Motor entra por outro caminho: a Drivers não faz falta
        assert_eq!(check(&unit("Drivers, Usa", ""), "", &[]), ["Drivers"]);
        assert_eq!(check(&unit("Drivers, Icones", ""), "program P; uses Motor, Icones; begin end.", &[]), ["Drivers", "Icones"]);
        assert_eq!(check(&unit("CraftDAC.DB, Dados", ""), "", &[]), ["CraftDAC.DB", "Dados"]);
        // O TSQLConnector acha os conectores pelo nome: ali eles podem fazer falta
        assert_eq!(check(&unit("CraftDAC.DB", ""), "program P; uses SQLdb; begin end.", &[]), [""; 0]);
        assert_eq!(check(&unit("Limpa, Tela, Desconhecida", ""), "", &["limpa"]), ["Tela"]);
    }

    #[test]
    fn tells_the_ones_that_only_run() {
        let list: Vec<_> = ["Pronta", "Forms", "Propria", "Soma", "Limpa"]
            .iter().map(|u| (index::unit(u, &[], &["TTCoisa", "RFaz"]), Origin::Project))
            // Quem não oferece nada só existe para rodar
            .chain([(index::unit("Muda", &[], &[]), Origin::Project)]).collect();
        let index = index::index(&list);
        let run = |source: &str, ignored: &[String]| -> Vec<String> {
            let around = Around { index: &index, ignored, program: "", read: &read };
            acting(source, &around).into_iter().map(|(name, _)| name).collect()
        };
        let all = "Pronta, Forms, Propria, Soma, Limpa, Muda, Desconhecida";
        assert_eq!(run(&unit(all, ""), &[]), ["Pronta", "Propria"]);
        assert_eq!(run(&unit(all, ""), &["pronta".into()]), ["Propria"]);
        assert_eq!(run(&unit(all, "procedure Y; begin Faz; end;"), &[]), [""; 0]);
        assert_eq!(run(&unit(all, "// Faz"), &[]), ["Pronta", "Propria"], "um comentário não usa nada");
        assert_eq!(run(&unit("Limpa {$IFDEF X}, Pronta{$ENDIF}", ""), &[]), [""; 0]);
        assert_eq!(run("program P; uses Pronta; begin end.", &[]), [""; 0]);
        // Mesmo que o FPC acuse, a que roda ao iniciar não sai com as outras
        let around = Around { index: &index, ignored: &[], program: "", read: &read };
        let names = ["Propria".to_owned(), "Limpa".to_owned()];
        let gone = removable(&unit(all, ""), &names, &around);
        assert_eq!(gone.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["Limpa"]);
    }

    #[test]
    fn keeps_what_another_system_uses() {
        assert_eq!(check(&unit("Contas, Limpa", ""), "", &[]), ["Contas", "Limpa"]);
        let body = "{$IFDEF UNIX} procedure X; begin Soma; end; {$ENDIF}";
        assert_eq!(check(&unit("Contas, Limpa", body), "", &[]), ["Limpa"]);
        assert_eq!(check(&unit("Limpa, Tela {$IFDEF UNIX}, Contas{$ENDIF}", ""), "", &[]), ["Limpa"]);
        assert_eq!(check(&unit("{$IFDEF X} Limpa, Tela, Contas, {$ENDIF} Usa", ""), "", &[]), [""; 0]);
    }
}
