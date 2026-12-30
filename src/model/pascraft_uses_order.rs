//! Model: põe em ordem as units de um `uses`.
//!
//! A ordem tem efeito em Pascal: quando duas units têm o mesmo nome, vale o da última. As que
//! dividem um nome usado no código continuam na ordem em que estavam.

use std::collections::HashSet;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::pascraft_highlight::{Kind, Language, State, tokens};
use super::pascraft_unit_index::{Origin, UnitIndex};
use super::pascraft_unit_sync::{Token, apply, code_tokens};
use super::pascraft_uses::{Section, clause, has_sections};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UsesOrder {
    /// FPC, Lazarus, outros pacotes e projeto; em ordem alfabética dentro de cada um.
    #[default]
    Level,
    Alphabetical,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsesOptions {
    pub order: UsesOrder,
    pub one_per_line: bool,
    /// Uma linha em branco entre os níveis.
    pub blank_line: bool,
    /// Organiza também depois de adicionar uma unit.
    pub after_adding: bool,
    /// Não sublinha as units que sobram.
    pub hide_unused: bool,
    /// As que a pessoa quer manter sem aviso, em todos os projetos.
    pub ignored: Vec<String>,
}

/// Duas units que não puderam trocar de ordem, e o nome que as duas têm.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub first: String,
    pub second: String,
    /// Vazio: uma delas não foi achada, e não dá para saber.
    pub shared: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Organized {
    pub code: String,
    pub kept: Vec<Kept>,
}

struct Item {
    name: String,
    /// Como está escrito, com o `in 'arquivo'`.
    text: String,
    range: Range<usize>,
    /// Comentários antes do nome; verdadeiro para o que tinha uma linha só dele.
    lead: Vec<(String, bool)>,
    trail: Vec<String>,
    /// Muda a cada diretiva: um item não passa para o outro lado de um `{$IFDEF}`.
    run: usize,
}

enum Piece {
    Code(Range<usize>),
    Comment(Range<usize>),
    Directive(Range<usize>),
}

impl Piece {
    fn range(&self) -> &Range<usize> {
        match self {
            Self::Code(range) | Self::Comment(range) | Self::Directive(range) => range,
        }
    }
}

/// Tudo o que há neste trecho, na ordem. O erro diz por que ele não pode ser reescrito.
fn pieces(source: &str, range: &Range<usize>) -> Result<Vec<Piece>, String> {
    let (mut state, mut offset, mut result) = (State::Code, 0, Vec::new());
    for line in source.split('\n') {
        let (list, next) = tokens(line, state, Language::Pascal);
        let open = !matches!(state, State::Code) || !matches!(next, State::Code);
        for (part, kind) in list {
            let part = offset + part.start..offset + part.end;
            if part.end <= range.start || part.start >= range.end {
                continue;
            }
            result.push(match kind {
                Kind::Comment | Kind::Directive if open => {
                    return Err("O uses tem um comentário de várias linhas: organize à mão.".into());
                }
                Kind::Comment => Piece::Comment(part),
                Kind::Directive => Piece::Directive(part),
                _ => Piece::Code(part),
            });
        }
        (state, offset) = (next, offset + line.len() + 1);
    }
    Ok(result)
}

fn items(source: &str, pieces: &[Piece]) -> Result<Vec<Item>, String> {
    let mut items: Vec<Item> = Vec::new();
    // O item que ainda não terminou em uma vírgula
    let mut open: Option<Item> = None;
    let mut lead: Vec<(String, bool)> = Vec::new();
    let mut run = 0;
    let mut last_end = pieces.first().map_or(0, |p| p.range().start);
    let mut words = 0;
    for (number, piece) in pieces.iter().enumerate() {
        let range = piece.range().clone();
        let text = &source[range.clone()];
        let new_line = source[last_end..range.start].contains('\n') || number == 0;
        match piece {
            Piece::Directive(_) => run += 1,
            Piece::Comment(_) => {
                let next = pieces.get(number + 1).map_or(range.end, |p| p.range().start);
                let ends_line = source[range.end..next].contains('\n') || number + 1 == pieces.len();
                if let Some(item) = &mut open {
                    item.trail.push(text.to_owned());
                } else if let Some(item) = items.last_mut().filter(|_| !new_line && ends_line) {
                    // "Forms, // a tela"
                    item.trail.push(text.to_owned());
                } else {
                    lead.push((text.to_owned(), new_line && ends_line));
                }
            }
            Piece::Code(_) if text == "," => {
                items.push(open.take().ok_or("Falta um nome no uses.")?);
                words = 0;
            }
            Piece::Code(_) => {
                let item = open.get_or_insert_with(|| Item {
                    name: String::new(),
                    text: String::new(),
                    range: range.clone(),
                    lead: std::mem::take(&mut lead),
                    trail: Vec::new(),
                    run,
                });
                let dot = text == "." || item.name.ends_with('.');
                let named = words > 0 && !dot;
                if named && !text.eq_ignore_ascii_case("in") && !item.text.to_lowercase().contains(" in") {
                    // "{$IFDEF X} A {$ELSE} B {$ENDIF}"
                    return Err("O uses tem dois nomes sem vírgula entre eles: organize à mão.".into());
                }
                if !item.trail.is_empty() && !dot && named {
                    return Err("O uses tem um comentário no meio de um nome: organize à mão.".into());
                }
                if !named {
                    item.name.push_str(text);
                }
                words += 1;
                item.range.end = range.end;
                item.text = source[item.range.clone()].to_owned();
            }
        }
        last_end = range.end;
    }
    let mut last = open.ok_or("Falta um nome no uses.")?;
    last.trail.extend(lead.into_iter().map(|(text, _)| text));
    items.push(last);
    Ok(items)
}

fn level(index: &UnitIndex, name: &str) -> u8 {
    match index.origin(name) {
        Some(Origin::Fpc) => 0,
        Some(Origin::Lazarus) => 1,
        Some(Origin::Library) | None => 2,
        Some(Origin::Project) => 3,
    }
}

/// A nova ordem, pelas posições em `items`, sem trocar o que daria outro sentido ao código.
fn sort(
    items: &[Item],
    used: Option<&HashSet<String>>,
    index: &UnitIndex,
    order: UsesOrder,
    kept: &mut Vec<Kept>,
) -> Vec<usize> {
    let key = |at: usize| {
        let item = &items[at];
        let level = if order == UsesOrder::Level { level(index, &item.name) } else { 0 };
        (item.run, level, item.name.to_lowercase(), at)
    };
    // Os pares que a ordem nova inverteria e não podem
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    for second in 0..items.len() {
        for first in 0..second {
            if items[first].run != items[second].run {
                continue;
            }
            let Some(shared) = index.shared(&items[first].name, &items[second].name, used) else { continue };
            before[second].push(first);
            if key(second) < key(first) {
                let (first, second) = (items[first].name.clone(), items[second].name.clone());
                kept.push(Kept { first, second, shared });
            }
        }
    }
    let mut left: Vec<usize> = (0..items.len()).collect();
    left.sort_by_key(|at| key(*at));
    let mut result = Vec::with_capacity(items.len());
    while !left.is_empty() {
        let free = |at: &usize| before[*at].iter().all(|b| result.contains(b));
        // Sempre há um livre: quem precisa vir antes já vinha antes
        let next = left.iter().position(free).unwrap_or(0);
        result.push(left.remove(next));
    }
    result
}

/// Escreve o `uses` de novo, com cada comentário junto da unit dele.
fn write(items: &[Item], order: &[usize], levels: &[u8], options: &UsesOptions, margin: usize) -> String {
    const INDENT: &str = "  ";
    let is_line = |text: &String| text.starts_with("//");
    let by_line = options.one_per_line
        || items.iter().any(|i| i.lead.iter().any(|(text, own)| *own || is_line(text)) || i.trail.iter().any(is_line));
    let mut text = String::from("uses\n");
    let mut line = String::from(INDENT);
    for (place, at) in order.iter().enumerate() {
        let item = &items[*at];
        let last = place + 1 == order.len();
        let mark = if last { ";" } else { "," };
        let new_level = place > 0 && options.blank_line && levels[order[place - 1]] != levels[*at];
        let mut own = String::new();
        let mut word = String::new();
        for (comment, alone) in &item.lead {
            if *alone || is_line(comment) {
                own.push_str(&format!("{INDENT}{comment}\n"));
            } else {
                word.push_str(&format!("{comment} "));
            }
        }
        word.push_str(&item.text);
        word.push_str(mark);
        for comment in &item.trail {
            word.push_str(&format!(" {comment}"));
        }
        let long = line.chars().count() + word.chars().count() + 1 > margin.max(40);
        if place > 0 && (by_line || new_level || long) {
            text.push_str(line.trim_end());
            text.push_str(if new_level { "\n\n" } else { "\n" });
            line = INDENT.to_owned();
        }
        text.push_str(&own);
        if line != INDENT {
            line.push(' ');
        }
        line.push_str(&word);
    }
    text + line.trim_end()
}

fn organize_clause(
    source: &str,
    list: &[Token],
    clause: Range<usize>,
    index: &UnitIndex,
    options: &UsesOptions,
    margin: usize,
    kept: &mut Vec<Kept>,
) -> Result<Vec<(Range<usize>, String)>, String> {
    let (start, end) = (&list[clause.start].range, &list[clause.end].range);
    let mut inside = pieces(source, &(start.end..end.start))?;
    // "Forms; // a tela": este comentário também é da última unit
    let line_end = source[end.end..].find('\n').map_or(source.len(), |at| end.end + at);
    let after = pieces(source, &(end.end..line_end)).unwrap_or_default();
    let mut whole = start.start..end.end;
    if let [Piece::Comment(range)] = &after[..] {
        whole.end = range.end;
        inside.push(Piece::Comment(range.clone()));
    }
    let items = items(source, &inside)?;
    // Com um arquivo incluído, não dá para saber só por este texto quais nomes são usados
    let include = |t: &str| t.contains("{$i ") || t.contains("{$include") || t.contains("(*$i");
    let used: HashSet<String> = list.iter().map(|t| t.text.to_lowercase()).collect();
    let used = (!include(&source.to_lowercase())).then_some(&used);
    let order = sort(&items, used, index, options.order, kept);
    if inside.iter().any(|p| matches!(p, Piece::Directive(_))) {
        // As vírgulas e as diretivas ficam onde estão, e só os nomes trocam de lugar
        if inside.iter().any(|p| matches!(p, Piece::Comment(_))) {
            return Err("O uses tem {$IFDEF} e comentários: organize à mão.".into());
        }
        let swap = |(place, at): (usize, &usize)| (items[place].range.clone(), items[*at].text.clone());
        return Ok(order.iter().enumerate().map(swap).collect());
    }
    let levels: Vec<u8> = items.iter().map(|i| level(index, &i.name)).collect();
    let mut text = write(&items, &order, &levels, options, margin);
    // Um código na mesma linha não pode virar comentário
    if !source[whole.end..line_end.max(whole.end)].trim().is_empty() {
        text.push('\n');
    }
    Ok(vec![(whole, text)])
}

/// Organiza os dois `uses` de uma unit. O erro diz por que não dá.
pub fn organize(source: &str, index: &UnitIndex, options: &UsesOptions, margin: usize) -> Result<Organized, String> {
    if !has_sections(source) {
        return Err("Em um programa a ordem do uses importa (Interfaces, cthreads): ela não muda.".into());
    }
    let list = code_tokens(source);
    let (mut changes, mut kept) = (Vec::new(), Vec::new());
    for section in [Section::Interface, Section::Implementation] {
        if let Some(clause) = clause(&list, section) {
            changes.extend(organize_clause(source, &list, clause, index, options, margin, &mut kept)?);
        }
    }
    Ok(Organized { code: apply(source, changes), kept })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::pascraft_unit_index::tests::{index, unit};

    fn sample() -> UnitIndex {
        index(&[
            (unit("SysUtils", &[], &["RFormat", "TException"]), Origin::Fpc),
            (unit("Classes", &[], &["TTList"]), Origin::Fpc),
            (unit("Windows", &[], &["TTBitmap", "TTPoint"]), Origin::Fpc),
            (unit("Graphics", &[], &["TTBitmap", "Hstring"]), Origin::Lazarus),
            (unit("Forms", &[], &["TTForm"]), Origin::Lazarus),
            (unit("Terceiro", &[], &["Hstring"]), Origin::Library),
            (unit("Unit2", &[], &[]), Origin::Project),
            (unit("Dados", &[], &[]), Origin::Project),
        ])
    }

    fn code(uses: &str, body: &str) -> String {
        format!("unit Unit1;\n\ninterface\n\n{uses}\n\n{body}\n\nimplementation\n\nend.\n")
    }

    fn run(uses: &str, body: &str, options: &UsesOptions) -> (String, Vec<Kept>) {
        let result = organize(&code(uses, body), &sample(), options, 100).unwrap();
        let text = result.code.split("interface\n\n").nth(1).unwrap().split("\n\nimplementation").next().unwrap();
        (text.strip_suffix(body).unwrap().trim_end().to_owned(), result.kept)
    }

    #[test]
    fn sorts_by_level_or_by_name() {
        let messy = "uses Unit2, Forms,Dados,\n SysUtils, Terceiro,  Classes;";
        let level = UsesOptions::default();
        assert_eq!(run(messy, "", &level).0, "uses\n  Classes, SysUtils, Forms, Terceiro, Dados, Unit2;");
        let names = UsesOptions { order: UsesOrder::Alphabetical, ..Default::default() };
        assert_eq!(run(messy, "", &names).0, "uses\n  Classes, Dados, Forms, SysUtils, Terceiro, Unit2;");
        let lines = UsesOptions { one_per_line: true, blank_line: true, ..Default::default() };
        assert_eq!(run("uses Unit2, Forms, Classes;", "", &lines).0, "uses\n  Classes,\n\n  Forms,\n\n  Unit2;");
        // Organizar de novo não muda nada
        let once = organize(&code(messy, ""), &sample(), &level, 30).unwrap().code;
        assert!(once.lines().all(|l| l.len() <= 40) && once.contains("Terceiro,\n  Dados, Unit2;"), "{once}");
        assert_eq!(organize(&once, &sample(), &level, 30).unwrap().code, once);
    }

    #[test]
    fn keeps_the_meaning_of_the_code() {
        let names = UsesOptions { order: UsesOrder::Alphabetical, ..Default::default() };
        let (uses, kept) = run("uses Windows, Forms, Graphics, Classes;", "var B: TBitmap;", &names);
        assert_eq!(uses, "uses\n  Classes, Forms, Windows, Graphics;");
        let kept_pair = Kept { first: "Windows".into(), second: "Graphics".into(), shared: "TBitmap".into() };
        assert_eq!(kept, [kept_pair]);
        // Sem usar o nome, a ordem é livre
        assert_eq!(run("uses Windows, Graphics;", "", &names), ("uses\n  Graphics, Windows;".into(), vec![]));
        // Mas em um arquivo incluído ele pode estar sendo usado
        assert_eq!(run("uses Windows, Graphics;", "{$I resto.inc}", &names).0, "uses\n  Windows, Graphics;");
        // Dois helpers do mesmo tipo: só o da última vale, mesmo sem aparecer no código
        assert_eq!(run("uses Terceiro, Graphics;", "", &names).0, "uses\n  Terceiro, Graphics;");
        // De uma unit que não foi achada não se sabe nada
        let (uses, kept) = run("uses Misteriosa, Classes;", "", &names);
        assert_eq!((uses.as_str(), kept[0].shared.as_str()), ("uses\n  Misteriosa, Classes;", ""));
    }

    #[test]
    fn comments_go_with_their_units() {
        let level = UsesOptions::default();
        let uses = "uses\n  Unit2, // a outra tela\n  // Do sistema\n  SysUtils, {o básico} Classes; // listas";
        let expected = "uses\n  {o básico} Classes, // listas\n  // Do sistema\n  SysUtils,\n  Unit2; // a outra tela";
        assert_eq!(run(uses, "", &level).0, expected);
        assert_eq!(run(expected, "", &level).0, expected, "de novo, igual");
        let long = code("uses Unit2, {um\ncomentário} Classes;", "");
        assert!(organize(&long, &sample(), &level, 100).unwrap_err().contains("várias linhas"));
        assert_eq!(run("uses Unit2 {b}, Classes;", "", &level).0, "uses\n  Classes, Unit2; {b}");
    }

    #[test]
    fn directives_stay_in_place() {
        let level = UsesOptions::default();
        let uses = "uses\n  Unit2, Classes, {$IFDEF WINDOWS} Windows, SysUtils, {$ENDIF}\n  Dados, Forms;";
        let expected = "uses\n  Classes, Unit2, {$IFDEF WINDOWS} SysUtils, Windows, {$ENDIF}\n  Forms, Dados;";
        assert_eq!(run(uses, "", &level).0, expected);
        for strange in ["uses {$IFDEF X} Forms {$ELSE} Classes {$ENDIF};", "uses {$IFDEF X} Forms, {$ENDIF} {c} Classes;"] {
            assert!(organize(&code(strange, ""), &sample(), &level, 100).is_err(), "{strange}");
        }
        assert!(organize("program P;\nuses Forms, Interfaces;\nbegin\nend.", &sample(), &level, 100).is_err());
    }
}
