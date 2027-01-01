//! Model: entende o código em volta do cursor. Completa nomes e acha declarações.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::pascraft_highlight::{KEYWORDS, Kind, Language, State, tokens as line_tokens};
use super::pascraft_lexer::{Place, Token, TokenKind};
use super::pascraft_library::Library;
use super::pascraft_name_info::{NameInfo, comment_above};
use super::pascraft_parser::{
    Routine, Struct, StructKind, Symbol, SymbolKind, TypeExpr, Unit, Visibility, is_name,
};
use super::pascraft_text::Pos;

/// O que o compilador conhece sem nenhuma unit.
const INTRINSIC_ROUTINES: &[(&str, &str)] = &[
    ("Assert", "(Condition: Boolean; Message: string)"),
    ("Assigned", "(P): Boolean"),
    ("Break", ""),
    ("Concat", "(S1, S2, ...): string"),
    ("Continue", ""),
    ("Copy", "(S; Index, Count: SizeInt)"),
    ("Dec", "(var X; Decrement)"),
    ("Delete", "(var S; Index, Count: SizeInt)"),
    ("Dispose", "(P: Pointer)"),
    ("Exclude", "(var S: set; Element)"),
    ("Exit", "(Result)"),
    ("Finalize", "(var X)"),
    ("High", "(X)"),
    ("Inc", "(var X; Increment)"),
    ("Include", "(var S: set; Element)"),
    ("Initialize", "(var X)"),
    ("Insert", "(Source; var S; Index: SizeInt)"),
    ("Length", "(S): SizeInt"),
    ("Low", "(X)"),
    ("New", "(var P: Pointer)"),
    ("Ord", "(X): LongInt"),
    ("Pred", "(X)"),
    ("Read", "(var X, ...)"),
    ("ReadLn", "(var X, ...)"),
    ("SetLength", "(var S; Length: SizeInt)"),
    ("SizeOf", "(X): SizeInt"),
    ("Str", "(X; var S: string)"),
    ("Succ", "(X)"),
    ("TypeInfo", "(T): Pointer"),
    ("Val", "(S: string; var V; var Code: Word)"),
    ("Write", "(X, ...)"),
    ("WriteLn", "(X, ...)"),
];
const INTRINSIC_TYPES: &[&str] = &[
    "AnsiChar", "AnsiString", "Boolean", "Boolean16", "Boolean32", "Boolean64", "Byte", "ByteBool",
    "Cardinal", "Char", "Comp", "Currency", "Double", "Extended", "Int64", "LongBool", "LongInt",
    "LongWord", "Pointer", "QWord", "Real", "ShortInt", "ShortString", "Single", "SmallInt",
    "Text", "UnicodeChar", "UnicodeString", "Variant", "WideChar", "WideString", "Word",
    "WordBool",
];
const INTRINSIC_VALUES: &[&str] = &["False", "True"];
const MAX_STEPS: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub detail: String,
    pub kind: SymbolKind,
    /// Quanto menor, mais perto do cursor o nome foi declarado.
    pub rank: u8,
    /// Uma propriedade que costuma receber um valor inteiro.
    pub assigns: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Completion {
    /// Começo da palavra que está sendo escrita.
    pub start: Pos,
    pub items: Vec<Item>,
    /// Por que não há o que mostrar. Vazio: há.
    pub reason: String,
}

/// Onde uma declaração está.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub file: PathBuf,
    pub pos: Pos,
}

#[derive(Clone)]
struct Found {
    unit: Arc<Unit>,
    symbol: Arc<Symbol>,
}

#[derive(Clone)]
struct Type {
    /// A unit onde os nomes dentro do tipo são procurados.
    unit: Arc<Unit>,
    expr: TypeExpr,
    name: String,
}

#[derive(Clone)]
enum Value {
    Unknown,
    Of(Type),
    /// O próprio tipo: `TForm.Create`.
    Name(Type),
    Unit(Arc<Unit>),
}

pub struct Analysis<'a> {
    library: &'a mut Library,
    unit: Arc<Unit>,
    tokens: Vec<Token>,
    lines: Vec<&'a str>,
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || (!a.is_ascii() && a.to_lowercase() == b.to_lowercase())
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn pos(place: Place) -> Pos {
    Pos::new(place.line, place.byte)
}

fn matching(tokens: &[Token], open: usize, end: usize) -> usize {
    let mut level = 0usize;
    for (at, token) in tokens.iter().enumerate().take(end).skip(open) {
        if token.is_any(&["(", "["]) {
            level += 1;
        } else if token.is_any(&[")", "]"]) {
            level = level.saturating_sub(1);
            if level == 0 {
                return at;
            }
        }
    }
    end
}

impl<'a> Analysis<'a> {
    pub fn new(library: &'a mut Library, path: &Path, text: &'a str) -> Self {
        let (unit, tokens) = library.parse(path, text, false);
        Self { library, unit: Arc::new(unit), tokens, lines: text.split('\n').collect() }
    }

    /// Lê as units usadas, para a primeira pergunta de verdade já ser rápida.
    pub fn warm_up(&mut self) {
        for unit in self.used_units() {
            for name in &unit.uses {
                self.library.unit(name);
            }
        }
    }

    // ---- perguntas ----

    pub fn complete(&mut self, cursor: Pos) -> Completion {
        let Some(line) = self.lines.get(cursor.line).copied() else { return Completion::default() };
        let Some(before) = line.get(..cursor.byte) else { return Completion::default() };
        let start = Pos::new(cursor.line, before.trim_end_matches(is_word).len());
        let mut result = Completion { start, ..Default::default() };
        if self.in_comment(cursor) || before[start.byte..].starts_with(|c: char| c.is_ascii_digit())
        {
            result.reason = "Em comentários, textos e números não há o que completar.".into();
            return result;
        }
        // As partes antes da palavra
        let end = self.first_after(start).unwrap_or(self.tokens.len());
        let mut list = List::default();
        let previous = end.checked_sub(1).map(|i| self.tokens[i].clone());
        let dotted = previous.as_ref().is_some_and(|t| t.is("."));
        if dotted && self.in_uses(end) {
            // Em "uses CraftDAC.", o resto do nome das units que começam assim
            let first = self.chain_start(end - 1);
            let written: String = self.tokens[first..end].iter().map(|t| &*t.text).collect();
            for name in self.library.unit_names() {
                if name.get(..written.len()).is_some_and(|start| same(start, &written)) {
                    list.add(&name[written.len()..], "", SymbolKind::Unit, 0);
                }
            }
            if list.items.is_empty() {
                result.reason = format!("Nenhuma unit começa com \"{written}\".");
            }
        } else if dotted {
            let dot = end - 1;
            self.after_dot(dot, &mut list);
            // O ponto ficou em uma linha pela metade: aqui pode começar outra coisa
            if self.tokens[dot].place.line != cursor.line {
                self.visible(end, cursor, false, &mut list);
            }
            if list.items.is_empty() {
                let start = self.chain_start(dot);
                let text: String = self.tokens[start..dot].iter().map(|t| &*t.text).collect();
                result.reason = format!("Não encontrei o que é \"{text}\" aqui.");
            }
        } else if self.in_uses(end) {
            for name in self.library.unit_names() {
                list.add(name, "", SymbolKind::Unit, 0);
            }
        } else {
            let only_types = previous.as_ref().is_some_and(|t| {
                t.is_any(&["is", "as"]) || t.is(":") && !self.in_body(cursor)
            });
            self.visible(end, cursor, only_types, &mut list);
        }
        result.items = list.items;
        result.items.sort_by_cached_key(|i| (i.rank, i.name.to_lowercase()));
        let typed = &before[start.byte..];
        let fits = |item: &Item| item.name.to_lowercase().contains(&typed.to_lowercase());
        if result.reason.is_empty() && !result.items.iter().any(fits) {
            result.reason = format!("Nenhum nome daqui contém \"{typed}\".");
        }
        result
    }

    /// Onde o nome sob o cursor foi declarado. Em um cabeçalho, vai para a outra metade.
    pub fn declaration(&mut self, cursor: Pos) -> Result<Target, String> {
        let at = self.word_index(cursor).ok_or("O cursor não está sobre um nome.")?;
        let name = self.tokens[at].text.to_string();
        if self.in_uses(at) {
            // Uma unit com pontos conta inteira
            let (mut from, mut to) = (at, at + 1);
            while from >= 2 && self.tokens[from - 1].is(".") {
                from -= 2;
            }
            while self.tokens.get(to).is_some_and(|t| t.is(".")) {
                to += 2;
            }
            let to = to.min(self.tokens.len());
            let full: String = self.tokens[from..to].iter().map(|t| &*t.text).collect();
            return self.unit_target(&full);
        }
        if let Some(target) = self.other_half(self.tokens[at].place) {
            return Ok(target);
        }
        let start = self.chain_start(at + 1);
        let (value, found) = self.evaluate(start, at + 1);
        if let Some(found) = found {
            let found = self.overload_at(at, found);
            return target(&found.unit, found.symbol.place);
        }
        if let Value::Unit(unit) = value {
            return self.unit_target(&unit.name);
        }
        let intrinsic = INTRINSIC_ROUTINES.iter().any(|(n, _)| same(n, &name))
            || INTRINSIC_TYPES.iter().chain(INTRINSIC_VALUES).any(|n| same(n, &name));
        Err(match intrinsic {
            true => format!("{name} faz parte do compilador."),
            false => format!("A declaração de {name} não foi encontrada."),
        })
    }

    /// O que o nome sob o cursor é, com o comentário escrito acima da declaração dele.
    pub fn info(&mut self, cursor: Pos) -> Option<NameInfo> {
        let at = self.word_index(cursor)?;
        let name = self.tokens[at].text.to_string();
        if self.in_uses(at) {
            let target = self.declaration(cursor).ok()?;
            let name = target.file.file_stem()?.to_string_lossy().into_owned();
            return Some(unit_info(&name, target.file));
        }
        let found = match self.declared_at(self.tokens[at].place) {
            Some(found) => found,
            None => {
                let start = self.chain_start(at + 1);
                match self.evaluate(start, at + 1) {
                    (_, Some(found)) => self.overload_at(at, found),
                    (Value::Unit(unit), None) => {
                        let file = self.unit_target(&unit.name).ok()?.file;
                        return Some(unit_info(&unit.name, file));
                    }
                    _ => return intrinsic_info(&name),
                }
            }
        };
        let Found { unit, symbol } = &found;
        let owner = owner_of(unit, symbol.place);
        let file = unit.files.get(symbol.place.file)?.clone();
        let own = Arc::ptr_eq(unit, &self.unit);
        let text = if own && symbol.place.file == 0 { None } else { self.library.text(&file) };
        let lines: Vec<&str> = match &text {
            Some(text) => text.split('\n').collect(),
            None if own => self.lines.clone(),
            None => Vec::new(),
        };
        // `{ TForm1 }` só separa as classes
        let comment = |line: usize| {
            let text = comment_above(&lines, line);
            if owner.as_ref().is_some_and(|o| same(o, &text)) { String::new() } else { text }
        };
        // O que está acima de um parâmetro fala da rotina
        let before = lines.get(symbol.place.line).and_then(|line| line.get(..symbol.place.byte));
        let parameter = before.is_some_and(|text| text.contains('('));
        let mut above = if parameter { String::new() } else { comment(symbol.place.line) };
        if above.is_empty() && symbol.kind.is_routine() && symbol.place.file == 0 {
            // Muita gente escreve o comentário só junto do corpo, ou só na declaração
            let other = match &text {
                None => self.other_half(symbol.place).map(|t| t.pos.line),
                Some(text) => {
                    let whole = self.library.parse(&file, text, false).0;
                    body_of(&whole, owner.as_deref(), symbol).filter(|p| p.file == 0).map(|p| p.line)
                }
            };
            above = other.map(comment).unwrap_or_default();
        }
        let owner = owner.map(|o| o + ".").unwrap_or_default();
        let space = if symbol.detail.starts_with('=') { " " } else { "" };
        Some(NameInfo {
            declaration: format!("{} {owner}{}{space}{}", symbol.kind.word(), symbol.name, symbol.detail),
            comment: above,
            file: Some(file),
            line: symbol.place.line + 1,
        })
    }

    /// De várias rotinas com o mesmo nome, a que combina com os valores passados em `at`.
    fn overload_at(&mut self, at: usize, found: Found) -> Found {
        if !found.symbol.overload {
            return found;
        }
        let same_name = |list: &[Arc<Symbol>], unit: &Arc<Unit>| -> Vec<Found> {
            let list = list.iter().filter(|s| s.kind.is_routine() && same(&s.name, &found.symbol.name));
            list.map(|symbol| Found { unit: unit.clone(), symbol: symbol.clone() }).collect()
        };
        let all: Vec<Found> = match owner_of(&found.unit, found.symbol.place) {
            Some(name) => {
                let Some(ty) = class_named(&found.unit, &name).map(|(symbol, _)| symbol.ty.clone()) else {
                    return found;
                };
                let ty = Type { unit: found.unit.clone(), expr: ty, name };
                let classes = self.ancestors(&ty);
                classes.iter().flat_map(|(owner, s)| same_name(&s.members, &owner.unit)).collect()
            }
            None => same_name(&found.unit.symbols, &found.unit),
        };
        let (count, list_first) = self.arguments(at + 1);
        let accepts = |f: &&Found| f.symbol.params.len() == count;
        // Open([1, 2]) e Open('select...') têm um valor cada
        let fits = |f: &&Found| {
            let first = f.symbol.params.first();
            first.is_none_or(|p| matches!(p.ty, TypeExpr::Array(_)) == list_first)
        };
        let chosen = all.iter().filter(accepts).find(fits).or_else(|| all.iter().find(accepts));
        // Com menos valores, os últimos têm um padrão
        let chosen = chosen.or_else(|| all.iter().find(|f| f.symbol.params.len() > count));
        chosen.cloned().unwrap_or(found)
    }

    /// Quantos valores há entre os parênteses que abrem em `open`, e se o primeiro é uma lista.
    fn arguments(&self, open: usize) -> (usize, bool) {
        let tokens = &self.tokens;
        if !tokens.get(open).is_some_and(|t| t.is("(")) {
            return (0, false);
        }
        let end = matching(tokens, open, tokens.len());
        if end == open + 1 {
            return (0, false);
        }
        let (mut count, mut at) = (1, open + 1);
        while at < end {
            if tokens[at].is_any(&["(", "["]) {
                at = matching(tokens, at, end);
            } else if tokens[at].is(",") {
                count += 1;
            }
            at += 1;
        }
        (count, tokens[open + 1].is("["))
    }

    /// O que é declarado exatamente neste lugar do código.
    fn declared_at(&self, place: Place) -> Option<Found> {
        let unit = &self.unit;
        let routines = unit.routines.iter();
        let mut all = routines.flat_map(|r| [&r.symbol].into_iter().chain(&r.symbol.params).chain(&r.locals)).chain(
            unit.symbols.iter().chain(&unit.implementation).flat_map(|symbol| {
                let members: &[Arc<Symbol>] = match &symbol.ty {
                    TypeExpr::Struct(s) if symbol.kind == SymbolKind::Type => &s.members,
                    _ => &[],
                };
                [symbol].into_iter().chain(members)
            }),
        );
        let symbol = all.find(|s| s.place == place)?.clone();
        Some(Found { unit: unit.clone(), symbol })
    }

    /// Alterna entre a declaração e o corpo da rotina onde o cursor está.
    pub fn counterpart(&mut self, cursor: Pos) -> Result<Target, String> {
        if let Some(routine) = self.routine_at(cursor) {
            let place = self.unit.routines[routine].symbol.place;
            if let Some(target) = self.other_half(place) {
                return Ok(target);
            }
        }
        // Na declaração: a rotina que começa nesta linha
        let line = self.tokens.iter().filter(|t| t.place.file == 0 && t.place.line == cursor.line);
        let places: Vec<Place> = line.map(|t| t.place).collect();
        places
            .into_iter()
            .find_map(|place| self.other_half(place))
            .ok_or_else(|| "O cursor não está em uma rotina com declaração e corpo.".to_owned())
    }

    fn unit_target(&self, name: &str) -> Result<Target, String> {
        let file = self.library.path(name);
        let file = file.ok_or_else(|| format!("O código da unit {name} não foi encontrado."))?;
        Ok(Target { file: file.clone(), pos: Pos::default() })
    }

    // ---- posições ----

    fn first_after(&self, at: Pos) -> Option<usize> {
        self.tokens.iter().position(|t| t.place.file == 0 && pos(t.place) >= at)
    }

    fn word_index(&self, cursor: Pos) -> Option<usize> {
        self.tokens.iter().position(|t| {
            t.kind == TokenKind::Word
                && t.place.file == 0
                && t.place.line == cursor.line
                && t.place.byte <= cursor.byte
                && cursor.byte <= t.place.byte + t.text.len() + usize::from(t.escaped)
        })
    }

    fn in_comment(&self, cursor: Pos) -> bool {
        let mut state = State::Code;
        for line in &self.lines[..cursor.line] {
            state = line_tokens(line, state, Language::Pascal).1;
        }
        let (list, after) = line_tokens(self.lines[cursor.line], state, Language::Pascal);
        list.iter().any(|(range, kind)| {
            let text = &self.lines[cursor.line][range.clone()];
            let open = match kind {
                Kind::String => text.starts_with('\'') && (text.len() == 1 || !text.ends_with('\'')),
                Kind::Comment => text.starts_with("//"),
                _ => false,
            } || after != State::Code && range.end == self.lines[cursor.line].len();
            matches!(kind, Kind::String | Kind::Comment | Kind::Directive)
                && range.start < cursor.byte
                && (cursor.byte < range.end || cursor.byte == range.end && open)
        }) || state != State::Code && list.is_empty()
    }

    fn in_uses(&self, end: usize) -> bool {
        let before = self.tokens[..end].iter().rev();
        before.take_while(|t| !t.is(";")).any(|t| t.is("uses"))
    }

    fn routine_at(&self, cursor: Pos) -> Option<usize> {
        // A última que começou antes é a mais interna
        // As de um include têm posições de outro arquivo
        self.unit.routines.iter().rposition(|r| {
            r.start.file == 0
                && pos(r.start) <= cursor
                && (r.end.file != 0 || cursor < pos(r.end))
        })
    }

    fn in_body(&self, cursor: Pos) -> bool {
        let last = self.first_after(cursor).unwrap_or(self.tokens.len());
        match self.routine_at(cursor) {
            Some(routine) => cursor > pos(self.unit.routines[routine].body),
            None => self.tokens[..last]
                .iter()
                .rev()
                .find(|t| {
                    t.is_any(&["begin", "initialization", "implementation", "interface", "end"])
                        || t.is_any(&["var", "const", "type", "procedure", "function"])
                })
                .is_some_and(|t| t.is_any(&["begin", "initialization"])),
        }
    }

    /// Da declaração para o corpo, ou o contrário.
    fn other_half(&self, place: Place) -> Option<Target> {
        let unit = &self.unit;
        let here = |symbol: &Arc<Symbol>| symbol.place == place && symbol.kind.is_routine();
        // O mesmo nome pode ter várias versões: prefere a de parâmetros iguais
        let pick = |list: Vec<&Arc<Symbol>>, wanted: &Symbol| {
            let detail = |s: &Symbol| s.detail.to_lowercase().replace(' ', "");
            let equal = list.iter().find(|s| detail(s) == detail(wanted));
            equal.or(list.first()).map(|s| s.place)
        };
        let go = |place: Option<Place>| target(unit, place?).ok();

        if let Some(routine) = unit.routines.iter().find(|r| here(&r.symbol)) {
            let name = &routine.symbol.name;
            if let Some(class) = &routine.class {
                let (_, class) = class_named(unit, class)?;
                let list = class.members.iter().filter(|m| m.kind.is_routine() && same(&m.name, name));
                return go(pick(list.collect(), &routine.symbol));
            }
            let list = unit.symbols.iter().filter(|m| m.kind.is_routine() && same(&m.name, name));
            return go(pick(list.collect(), &routine.symbol));
        }
        let body = |class: Option<&str>, symbol: &Arc<Symbol>| {
            let list = unit.routines.iter().filter(|r| {
                r.class.as_deref().map(str::to_lowercase) == class.map(str::to_lowercase)
                    && r.parent.is_none()
                    && same(&r.symbol.name, &symbol.name)
            });
            go(pick(list.map(|r| &r.symbol).collect(), symbol))
        };
        if let Some(symbol) = unit.symbols.iter().find(|s| here(s)) {
            return body(None, symbol);
        }
        for class in unit.symbols.iter().chain(&unit.implementation) {
            if let TypeExpr::Struct(s) = &class.ty
                && let Some(symbol) = s.members.iter().find(|m| here(m))
            {
                return body(Some(&class.name), symbol);
            }
        }
        None
    }

    // ---- nomes ----

    /// As units que este código vê, da última para a primeira, como o compilador procura.
    fn used_units(&mut self) -> Vec<Arc<Unit>> {
        let unit = self.unit.clone();
        self.units_of(&unit, true)
    }

    fn units_of(&mut self, unit: &Arc<Unit>, full: bool) -> Vec<Arc<Unit>> {
        let implementation = unit.implementation_uses.iter().rev().filter(|_| full);
        let system = ["ObjPas".to_owned(), "System".to_owned()];
        let names = implementation.chain(unit.uses.iter().rev()).chain(&system);
        names.filter_map(|name| self.library.unit(name)).collect()
    }

    fn find_type(&mut self, unit: &Arc<Unit>, name: &str) -> Option<Found> {
        self.find_global(unit, name, |s| s.kind == SymbolKind::Type)
    }

    fn find_global(
        &mut self,
        unit: &Arc<Unit>,
        name: &str,
        accept: fn(&Symbol) -> bool,
    ) -> Option<Found> {
        let full = Arc::ptr_eq(unit, &self.unit);
        let search = |unit: &Arc<Unit>, list: &[Arc<Symbol>]| {
            let symbol = list.iter().rev().find(|s| same(&s.name, name) && accept(s))?;
            Some(Found { unit: unit.clone(), symbol: symbol.clone() })
        };
        if full && let Some(found) = search(unit, &unit.implementation) {
            return Some(found);
        }
        if let Some(found) = search(unit, &unit.symbols) {
            return Some(found);
        }
        self.units_of(unit, full).iter().find_map(|used| search(used, &used.symbols))
    }

    fn unit_named(&mut self, unit: &Arc<Unit>, name: &str) -> Option<Arc<Unit>> {
        if same(&unit.name, name) {
            return Some(unit.clone());
        }
        let used = unit.uses.iter().chain(&unit.implementation_uses).any(|u| same(u, name));
        (used || same(name, "System")).then(|| self.library.unit(name))?
    }

    /// Segue os apelidos até a definição.
    fn resolve(&mut self, ty: &Type) -> Type {
        let mut ty = ty.clone();
        for _ in 0..MAX_STEPS {
            let TypeExpr::Named(name) = &ty.expr else { break };
            let name = name.clone();
            let found = match name.rsplit_once('.') {
                None => self.find_type(&ty.unit, &name),
                Some((owner, name)) => match self.unit_named(&ty.unit, owner) {
                    Some(unit) => {
                        let symbol = unit.symbols.iter().find(|s| same(&s.name, name)).cloned();
                        symbol.map(|symbol| Found { unit, symbol })
                    }
                    None => {
                        let expr = TypeExpr::Named(owner.into());
                        let owner = Type { expr, ..ty.clone() };
                        self.member(&owner, name)
                    }
                },
            };
            let Some(found) = found else {
                ty.name = name.to_string();
                break;
            };
            let itself = matches!(&found.symbol.ty, TypeExpr::Named(n) if same(n, &found.symbol.name));
            ty = Type {
                unit: found.unit,
                expr: found.symbol.ty.clone(),
                name: found.symbol.name.clone(),
            };
            if itself {
                break;
            }
        }
        ty
    }

    /// O tipo e os ancestrais, com a unit de cada um.
    fn ancestors(&mut self, ty: &Type) -> Vec<(Type, Arc<Struct>)> {
        let mut result = Vec::new();
        let mut next = Some(ty.clone());
        while let Some(ty) = next.take()
            && result.len() < MAX_STEPS
        {
            let ty = self.resolve(&ty);
            let TypeExpr::Struct(s) = &ty.expr else { break };
            let s = s.clone();
            let root = match s.kind {
                StructKind::Class if !same(&ty.name, "TObject") => Some("TObject"),
                StructKind::Interface if !same(&ty.name, "IUnknown") => Some("IUnknown"),
                _ => None,
            };
            let parent = s.ancestors.first().or(s.helper_for.as_ref()).cloned();
            next = parent
                .or(root.map(|name| TypeExpr::Named(name.into())))
                .map(|expr| Type { unit: ty.unit.clone(), expr, name: String::new() });
            result.push((ty, s));
        }
        result
    }

    /// Identifica um tipo, para achar os `helper` dele.
    fn key(&mut self, ty: &Type) -> String {
        let ty = self.resolve(ty);
        match &ty.expr {
            TypeExpr::Named(name) => {
                let name = name.to_lowercase();
                match name.as_str() {
                    "ansistring" | "rawbytestring" | "utf8string" => "string".into(),
                    _ => name,
                }
            }
            TypeExpr::Struct(_) => format!("{}.{}", ty.unit.name, ty.name).to_lowercase(),
            _ => String::new(),
        }
    }

    fn helper(&mut self, ty: &Type) -> Option<Type> {
        let key = self.key(ty);
        if key.is_empty() {
            return None;
        }
        let mut units = vec![self.unit.clone()];
        units.extend(self.used_units());
        for unit in units {
            for symbol in unit.symbols.iter().chain(&unit.implementation) {
                let TypeExpr::Struct(s) = &symbol.ty else { continue };
                let Some(target) = &s.helper_for else { continue };
                let target =
                    Type { unit: unit.clone(), expr: target.clone(), name: String::new() };
                if self.key(&target) == key {
                    return Some(Type {
                        unit: unit.clone(),
                        expr: symbol.ty.clone(),
                        name: symbol.name.clone(),
                    });
                }
            }
        }
        None
    }

    fn member(&mut self, ty: &Type, name: &str) -> Option<Found> {
        let mut result: Option<Found> = None;
        for (owner, s) in self.ancestors(ty) {
            let Some(symbol) = s.members.iter().find(|m| same(&m.name, name)) else { continue };
            let unknown = matches!(symbol.ty, TypeExpr::None) && symbol.kind == SymbolKind::Property;
            match &mut result {
                None => result = Some(Found { unit: owner.unit, symbol: symbol.clone() }),
                // `property Caption;` só muda a visibilidade: o tipo está em um ancestral
                Some(found) => {
                    let place = found.symbol.place;
                    if Arc::ptr_eq(&found.unit, &owner.unit) || !unknown {
                        let ty = symbol.ty.clone();
                        let (params, detail) = (symbol.params.clone(), symbol.detail.clone());
                        let near = (*found.symbol).clone();
                        let writable = symbol.writable || near.writable;
                        let symbol = Symbol { ty, params, detail, place, writable, ..near };
                        // O lugar é o da declaração mais próxima; o tipo, o do ancestral
                        let unit = with_files(&owner.unit, &found.unit);
                        *found = Found { unit, symbol: Arc::new(symbol) };
                    }
                }
            }
            if !unknown {
                return result;
            }
        }
        if result.is_none()
            && let Some(helper) = self.helper(ty)
            && let TypeExpr::Struct(s) = &helper.expr
        {
            let symbol = s.members.iter().find(|m| same(&m.name, name))?.clone();
            return Some(Found { unit: helper.unit, symbol });
        }
        result
    }

    /// A classe do método onde o cursor está.
    fn self_type(&mut self, routine: Option<usize>) -> Option<Type> {
        let unit = self.unit.clone();
        let mut routine: &Routine = &unit.routines[routine?];
        while let Some(parent) = routine.parent {
            routine = &unit.routines[parent];
        }
        let name = routine.class.as_deref()?;
        let expr = TypeExpr::Named(name.into());
        Some(Type { unit: unit.clone(), expr, name: name.to_owned() })
    }

    /// A classe cuja declaração está em volta da posição.
    fn class_at(&self, place: Place) -> Option<Type> {
        let symbols = self.unit.symbols.iter().chain(&self.unit.implementation);
        let before = symbols.filter(|s| s.place.file == place.file && s.place <= place);
        let symbol = before.max_by_key(|s| s.place)?;
        matches!(symbol.ty, TypeExpr::Struct(_)).then(|| Type {
            unit: self.unit.clone(),
            expr: symbol.ty.clone(),
            name: symbol.name.clone(),
        })
    }

    /// Procura um nome solto, de dentro para fora. O tipo é o dono, se for membro de um `with`
    /// ou da classe.
    fn lookup(&mut self, at: usize, name: &str) -> Option<(Found, Option<Type>)> {
        let place = self.tokens[at].place;
        let routine = self.routine_at(pos(place));
        for ty in self.withs(routine, at).into_iter().rev() {
            if let Some(found) = self.member(&ty, name) {
                return Some((found, Some(ty)));
            }
        }
        self.lookup_without_withs(routine, name, place)
    }

    /// Os `with X do` que valem na posição, de fora para dentro.
    fn withs(&mut self, routine: Option<usize>, at: usize) -> Vec<Type> {
        let Some(routine) = routine else { return Vec::new() };
        let body = self.unit.routines[routine].body;
        let from = self.tokens.iter().position(|t| t.place == body).unwrap_or(at);
        let mut result: Vec<(usize, Vec<Type>)> = Vec::new();
        let mut index = from;
        while index < at {
            if !self.tokens[index].is("with") {
                index += 1;
                continue;
            }
            let mut types = Vec::new();
            let mut start = index + 1;
            let mut end = start;
            while end < at && !self.tokens[end].is("do") {
                if self.tokens[end].is_any(&["(", "["]) {
                    end = matching(&self.tokens, end, at);
                } else if self.tokens[end].is(",") {
                    types.push((start, end));
                    start = end + 1;
                }
                end += 1;
            }
            if end >= at {
                break; // o cursor está dentro da própria expressão
            }
            types.push((start, end));
            let last = self.statement_end(end + 1, at);
            index = end + 1;
            if last >= at {
                // Só os with abertos aqui; avaliar não olha para eles, e assim não há volta
                let mut list = Vec::new();
                for (start, end) in types {
                    if let (Value::Of(ty), _) = self.evaluate_plain(start, end, &result) {
                        list.push(ty);
                    }
                }
                result.push((end, list));
            }
        }
        result.into_iter().flat_map(|(_, list)| list).collect()
    }

    /// Onde acaba o comando que começa em `at`. `limit` se passar dele.
    fn statement_end(&self, at: usize, limit: usize) -> usize {
        let mut level = 0usize;
        for (index, token) in self.tokens.iter().enumerate().take(limit).skip(at) {
            if token.is_any(&["begin", "case", "try", "repeat"]) {
                level += 1;
            } else if token.is_any(&["end", "until"]) {
                level = level.saturating_sub(1);
                if level == 0 {
                    return index;
                }
            } else if token.is(";") && level == 0 {
                return index;
            }
        }
        limit
    }

    // ---- expressões ----

    /// Volta de `end` até o começo de algo como `(a as B).c[1].d`.
    fn chain_start(&self, end: usize) -> usize {
        let tokens = &self.tokens;
        let mut at = end;
        while at > 0 {
            let token = &tokens[at - 1];
            if token.is_any(&[")", "]"]) {
                let mut level = 0usize;
                while at > 0 {
                    at -= 1;
                    if tokens[at].is_any(&[")", "]"]) {
                        level += 1;
                    } else if tokens[at].is_any(&["(", "["]) {
                        level -= 1;
                        if level == 0 {
                            break;
                        }
                    }
                }
                let Some(previous) = at.checked_sub(1).map(|i| &tokens[i]) else { return at };
                let continues = is_name(previous)
                    || previous.is("string")
                    || previous.is_any(&[")", "]", "^"]);
                if !continues {
                    return at;
                }
            } else if token.is("^") {
                at -= 1;
            } else if token.kind == TokenKind::Text || is_name(token) || token.is("string") {
                at -= 1;
                let previous = at.checked_sub(1).map(|i| &tokens[i]);
                if previous.is_some_and(|t| t.is("inherited")) {
                    return at - 1;
                }
                if !previous.is_some_and(|t| t.is(".")) {
                    return at;
                }
                at -= 1;
            } else {
                return at;
            }
        }
        at
    }

    fn evaluate(&mut self, start: usize, end: usize) -> (Value, Option<Found>) {
        self.expression(start, end, None, 0)
    }

    fn evaluate_plain(
        &mut self,
        start: usize,
        end: usize,
        withs: &[(usize, Vec<Type>)],
    ) -> (Value, Option<Found>) {
        let withs: Vec<Type> = withs.iter().flat_map(|(_, list)| list.clone()).collect();
        self.expression(start, end, Some(&withs), 0)
    }

    fn expression(
        &mut self,
        start: usize,
        end: usize,
        withs: Option<&[Type]>,
        depth: usize,
    ) -> (Value, Option<Found>) {
        let unknown = (Value::Unknown, None);
        let Some(first) = self.tokens.get(start).cloned().filter(|_| start < end) else {
            return unknown;
        };
        if depth > MAX_STEPS {
            return unknown;
        }
        let mut at = start + 1;
        let mut found = None;
        let mut value = if first.is("@") {
            return unknown;
        } else if first.is("(") {
            let close = matching(&self.tokens, start, end);
            at = close + 1;
            let cast = (start + 1..close).rev().find(|i| self.tokens[*i].is("as"));
            match cast {
                Some(cast) => match self.expression(cast + 1, close, withs, depth + 1).0 {
                    Value::Name(ty) => Value::Of(ty),
                    _ => Value::Unknown,
                },
                None => self.expression(start + 1, close, withs, depth + 1).0,
            }
        } else if first.is("inherited") {
            let routine = self.routine_at(pos(first.place));
            let Some(ty) = self.self_type(routine) else { return unknown };
            let Some((_, s)) = self.ancestors(&ty).into_iter().next() else { return unknown };
            let parent = s.ancestors.first().cloned();
            let expr = parent.unwrap_or(TypeExpr::Named("TObject".into()));
            let parent = Type { expr, ..ty };
            let Some(token) = self.tokens.get(at).cloned().filter(|_| at < end) else {
                return unknown;
            };
            at += 1;
            let member = self.member(&parent, &token.text);
            self.apply(member, Some(parent), &mut found, &mut at, end)
        } else if first.kind == TokenKind::Text {
            Value::Of(self.named("string"))
        } else if first.is("string") {
            if self.tokens.get(at).is_some_and(|t| t.is("(")) {
                at = matching(&self.tokens, at, end) + 1;
            }
            Value::Of(self.named("string"))
        } else if is_name(&first) {
            self.name_value(start, &first, withs, &mut found, &mut at, end)
        } else {
            return unknown;
        };

        while at < end {
            let token = self.tokens[at].clone();
            if token.is(".") {
                let Some(name) = self.tokens.get(at + 1).cloned().filter(|_| at + 1 < end) else {
                    break;
                };
                at += 2;
                let (member, owner) = match &value {
                    Value::Unknown => return unknown,
                    Value::Unit(unit) => {
                        let list = unit.symbols.iter();
                        let symbol = list.rev().find(|s| same(&s.name, &name.text)).cloned();
                        (symbol.map(|symbol| Found { unit: unit.clone(), symbol }), None)
                    }
                    Value::Of(ty) | Value::Name(ty) => {
                        let ty = self.class_of(ty);
                        (self.member(&ty, &name.text), Some(ty))
                    }
                };
                value = self.apply(member, owner, &mut found, &mut at, end);
            } else if token.is("^") {
                at += 1;
                let Value::Of(ty) = &value else { return unknown };
                let ty = self.resolve(ty);
                let TypeExpr::Pointer(to) = &ty.expr else { return unknown };
                value = Value::Of(Type { expr: (**to).clone(), ..ty.clone() });
                found = None;
            } else if token.is("[") {
                let close = matching(&self.tokens, at, end);
                let Value::Of(ty) = &value else { return unknown };
                let ty = ty.clone();
                value = self.index(&ty, at, close);
                found = None;
                at = close + 1;
            } else if token.is("(") {
                at = matching(&self.tokens, at, end) + 1;
                let Value::Of(ty) = &value else { return unknown };
                let ty = self.resolve(ty);
                let TypeExpr::Routine(result) = &ty.expr else { return unknown };
                value = Value::Of(Type { expr: (**result).clone(), ..ty.clone() });
                found = None;
            } else if token.is("as") {
                // Só chega aqui dentro de parênteses
                return self.expression(at + 1, end, withs, depth + 1);
            } else {
                return unknown;
            }
        }
        (value, found)
    }

    fn named(&self, name: &str) -> Type {
        let expr = TypeExpr::Named(name.into());
        Type { unit: self.unit.clone(), expr, name: name.to_owned() }
    }

    /// Uma variável `class of TX` tem os membros de TX.
    fn class_of(&mut self, ty: &Type) -> Type {
        let resolved = self.resolve(ty);
        match &resolved.expr {
            TypeExpr::ClassOf(to) => Type { expr: (**to).clone(), ..resolved.clone() },
            _ => ty.clone(),
        }
    }

    fn name_value(
        &mut self,
        index: usize,
        token: &Token,
        withs: Option<&[Type]>,
        found: &mut Option<Found>,
        at: &mut usize,
        end: usize,
    ) -> Value {
        let name = &token.text;
        let routine = self.routine_at(pos(token.place));
        if same(name, "Self")
            && let Some(ty) = self.self_type(routine)
        {
            return Value::Of(ty);
        }
        let result = match withs {
            // Dentro de um with, os de fora já foram avaliados
            Some(withs) => {
                let mut result = None;
                for ty in withs.iter().rev() {
                    result = result.or(self.member(ty, name).map(|f| (f, Some(ty.clone()))));
                }
                result.or_else(|| self.lookup_without_withs(routine, name, token.place))
            }
            None => self.lookup(index, name),
        };
        if let Some((symbol, owner)) = result {
            return self.apply(Some(symbol), owner, found, at, end);
        }
        // Uma unit, talvez com pontos no nome
        let mut full = name.to_string();
        let mut last = *at;
        loop {
            let unit = self.unit.clone();
            if let Some(unit) = self.unit_named(&unit, &full) {
                *at = last;
                return Value::Unit(unit);
            }
            if last + 1 >= end || !self.tokens[last].is(".") {
                return Value::Unknown;
            }
            full = format!("{full}.{}", self.tokens[last + 1].text);
            last += 2;
        }
    }

    fn lookup_without_withs(
        &mut self,
        routine: Option<usize>,
        name: &str,
        place: Place,
    ) -> Option<(Found, Option<Type>)> {
        let unit = self.unit.clone();
        let mut next = routine;
        while let Some(index) = next {
            let routine = &unit.routines[index];
            if let Some(symbol) = routine.locals.iter().rev().find(|s| same(&s.name, name)) {
                return Some((Found { unit: unit.clone(), symbol: symbol.clone() }, None));
            }
            next = routine.parent;
        }
        if let Some(ty) = self.self_type(routine)
            && let Some(found) = self.member(&ty, name)
        {
            return Some((found, Some(ty)));
        }
        // `property X read FX`: dentro da declaração de uma classe
        if routine.is_none()
            && let Some(ty) = self.class_at(place)
            && let Some(found) = self.member(&ty, name)
        {
            return Some((found, Some(ty)));
        }
        self.find_global(&unit, name, |_| true).map(|found| (found, None))
    }

    /// O valor de um símbolo, já com os parâmetros que vierem depois dele.
    fn apply(
        &mut self,
        symbol: Option<Found>,
        owner: Option<Type>,
        found: &mut Option<Found>,
        at: &mut usize,
        end: usize,
    ) -> Value {
        *found = symbol.clone();
        let Some(Found { unit, symbol }) = symbol else { return Value::Unknown };
        let ty = Type { unit, expr: symbol.ty.clone(), name: symbol.name.clone() };
        let next = |text: &str| *at < end && self.tokens[*at].is(text);
        let (call, bracket) = (next("("), next("["));
        match symbol.kind {
            SymbolKind::Type if call => {
                *at = matching(&self.tokens, *at, end) + 1;
                *found = (*at < end).then(|| found.take()).flatten();
                Value::Of(ty)
            }
            SymbolKind::Type => Value::Name(ty),
            kind if kind.is_routine() => {
                if call {
                    *at = matching(&self.tokens, *at, end) + 1;
                }
                match (kind, owner) {
                    (SymbolKind::Constructor, Some(owner)) => Value::Of(owner),
                    _ if matches!(ty.expr, TypeExpr::None) => Value::Unknown,
                    _ => Value::Of(ty),
                }
            }
            SymbolKind::Property if bracket && !symbol.params.is_empty() => {
                *at = matching(&self.tokens, *at, end) + 1;
                Value::Of(ty)
            }
            _ => Value::Of(ty),
        }
    }

    fn index(&mut self, ty: &Type, open: usize, close: usize) -> Value {
        let mut dimensions = 1;
        let mut at = open + 1;
        while at < close {
            if self.tokens[at].is_any(&["(", "["]) {
                at = matching(&self.tokens, at, close);
            } else if self.tokens[at].is(",") {
                dimensions += 1;
            }
            at += 1;
        }
        let mut ty = ty.clone();
        for _ in 0..dimensions {
            ty = self.resolve(&ty);
            let expr = match &ty.expr {
                TypeExpr::Array(of) | TypeExpr::Pointer(of) => (**of).clone(),
                TypeExpr::Struct(_) => {
                    let list = self.ancestors(&ty);
                    let default = list.into_iter().find_map(|(owner, s)| {
                        let symbol = s.members.iter().find(|m| m.default)?;
                        Some(Type { expr: symbol.ty.clone(), ..owner })
                    });
                    return default.map_or(Value::Unknown, Value::Of);
                }
                TypeExpr::Named(name) if name.to_lowercase().ends_with("string") => {
                    TypeExpr::Named("Char".into())
                }
                _ => return Value::Unknown,
            };
            ty = Type { expr, ..ty };
        }
        Value::Of(ty)
    }

    // ---- listas ----

    fn after_dot(&mut self, dot: usize, list: &mut List) {
        let mut start = self.chain_start(dot);
        if start == dot {
            return;
        }
        let routine = self.routine_at(pos(self.tokens[dot].place));
        let mut value = self.evaluate(start, dot).0;
        // Uma linha acima terminada em ponto ainda não faz parte desta
        while matches!(value, Value::Unknown)
            && let Some(next) = (start + 1..dot).find(|&i| {
                self.tokens[i - 1].is(".")
                    && self.tokens[i].place.line != self.tokens[i - 1].place.line
            })
        {
            start = next;
            value = self.evaluate(start, dot).0;
        }
        match value {
            Value::Unknown => {}
            Value::Unit(unit) => {
                for symbol in &unit.symbols {
                    list.symbol(symbol, 0);
                }
            }
            Value::Of(ty) | Value::Name(ty) => {
                let ty = self.class_of(&ty);
                // Protegidos: só de dentro da classe, em algo que também é dela
                let mut inside = Vec::new();
                if let Some(class) = self.self_type(routine) {
                    let family: Vec<Type> =
                        self.ancestors(&ty).into_iter().map(|(t, _)| t).collect();
                    if let Some(at) = family.iter().position(|t| same(&t.name, &class.name)) {
                        inside = family[at..].to_vec();
                    }
                }
                self.members(&ty, &inside, 0, list);
            }
        }
    }

    fn members(&mut self, ty: &Type, inside: &[Type], rank: u8, list: &mut List) {
        let current = self.unit.clone();
        for (owner, s) in self.ancestors(ty) {
            let near = Arc::ptr_eq(&owner.unit, &current);
            let family = inside.iter().any(|t| same(&t.name, &owner.name));
            for member in &s.members {
                let visible = match member.visibility {
                    Visibility::Public => true,
                    Visibility::Protected => near || family,
                    Visibility::Private => near,
                };
                if visible {
                    if member.kind == SymbolKind::Property {
                        let here = Found { unit: owner.unit.clone(), symbol: member.clone() };
                        let found = if matches!(member.ty, TypeExpr::None) { self.member(ty, &member.name) } else { None };
                        let found = found.unwrap_or(here);
                        if list.symbol(&found.symbol, rank) {
                            let assigns = self.takes_value(&found, &mut list.classes);
                            list.items.last_mut().expect("acabou de entrar").assigns = assigns;
                        }
                    } else {
                        list.symbol(member, rank);
                    }
                }
            }
        }
        if let Some(helper) = self.helper(ty)
            && let TypeExpr::Struct(s) = &helper.expr
        {
            for member in s.members.iter().filter(|m| m.visibility == Visibility::Public) {
                list.symbol(member, rank);
            }
        }
        // Um método não divide o nome com uma rotina de fora da classe
        list.overloads.clear();
    }

    /// A propriedade recebe um valor. Em um objeto que é só dela, como `Font` ou `Lines`, o
    /// costume é mudar o que há dentro; um componente, como em `DataSource`, vai inteiro.
    fn takes_value(&mut self, property: &Found, classes: &mut HashMap<String, bool>) -> bool {
        let symbol = &property.symbol;
        if !symbol.writable || !symbol.params.is_empty() {
            return false;
        }
        let TypeExpr::Named(name) = &symbol.ty else { return true };
        let key = name.to_lowercase();
        if let Some(known) = classes.get(&key) {
            return *known;
        }
        let ty = Type { unit: property.unit.clone(), expr: symbol.ty.clone(), name: String::new() };
        let family = self.ancestors(&ty);
        let class = family.first().is_some_and(|(_, s)| s.kind == StructKind::Class);
        let takes = !class || family.iter().any(|(t, _)| same(&t.name, "TComponent"));
        classes.insert(key, takes);
        takes
    }

    /// Tudo que pode ser escrito em uma posição sem ponto.
    fn visible(&mut self, end: usize, cursor: Pos, only_types: bool, list: &mut List) {
        list.only_types = only_types;
        let routine = self.routine_at(cursor);
        for ty in self.withs(routine, end) {
            self.members(&ty, &[], 0, list);
        }
        let unit = self.unit.clone();
        let mut next = routine;
        while let Some(index) = next {
            for symbol in &unit.routines[index].locals {
                list.symbol(symbol, 0);
            }
            next = unit.routines[index].parent;
        }
        if let Some(class) = self.self_type(routine) {
            list.add("Self", &format!(": {}", class.name), SymbolKind::Var, 1);
            let inside: Vec<Type> = self.ancestors(&class).into_iter().map(|(t, _)| t).collect();
            self.members(&class, &inside, 1, list);
        }
        for symbol in unit.symbols.iter().chain(&unit.implementation) {
            list.symbol(symbol, 2);
        }
        let (all, system) = (self.used_units(), ["objpas", "system"]);
        for used in all {
            let rank = if system.contains(&used.name.to_lowercase().as_str()) { 4 } else { 3 };
            for symbol in &used.symbols {
                list.symbol(symbol, rank);
            }
        }
        for name in unit.uses.iter().chain(&unit.implementation_uses) {
            if !only_types || !same(name, &unit.name) {
                list.items.push(Item {
                    name: name.clone(),
                    detail: String::new(),
                    kind: SymbolKind::Unit,
                    rank: 4,
                    assigns: false,
                });
            }
        }
        for name in INTRINSIC_TYPES {
            list.add(name, "", SymbolKind::Type, 4);
        }
        list.add("string", "", SymbolKind::Type, 4);
        for (name, detail) in INTRINSIC_ROUTINES {
            let kind = if detail.contains("):") { SymbolKind::Function } else { SymbolKind::Procedure };
            list.add(name, detail, kind, 4);
        }
        for name in INTRINSIC_VALUES {
            list.add(name, ": Boolean", SymbolKind::Const, 4);
        }
        for word in KEYWORDS {
            list.add(word, "", SymbolKind::Keyword, 5);
        }
    }
}

/// Os nomes do tipo são procurados na unit do ancestral, mas a declaração está em outra.
fn with_files(owner: &Arc<Unit>, place: &Arc<Unit>) -> Arc<Unit> {
    if Arc::ptr_eq(owner, place) {
        return owner.clone();
    }
    Arc::new(Unit {
        name: owner.name.clone(),
        files: place.files.clone(),
        uses: owner.uses.clone(),
        symbols: owner.symbols.clone(),
        ..Default::default()
    })
}

fn unit_info(name: &str, file: PathBuf) -> NameInfo {
    NameInfo { declaration: format!("unit {name}"), file: Some(file), ..Default::default() }
}

fn intrinsic_info(name: &str) -> Option<NameInfo> {
    let routine = INTRINSIC_ROUTINES.iter().find(|(n, _)| same(n, name)).map(|(name, detail)| {
        let kind = if detail.contains("):") { "function" } else { "procedure" };
        format!("{kind} {name}{detail}")
    });
    let ty = || INTRINSIC_TYPES.iter().find(|n| same(n, name)).map(|n| format!("type {n}"));
    let value = || INTRINSIC_VALUES.iter().find(|n| same(n, name)).map(|n| format!("const {n}: Boolean"));
    let declaration = routine.or_else(ty).or_else(value)?;
    Some(NameInfo { declaration, ..Default::default() })
}

/// A classe ou o record dono do que está neste lugar.
fn owner_of(unit: &Unit, place: Place) -> Option<String> {
    if let Some(routine) = unit.routines.iter().find(|r| r.symbol.place == place) {
        return routine.class.clone();
    }
    let types = unit.symbols.iter().chain(&unit.implementation).filter(|s| s.kind == SymbolKind::Type);
    let mut types = types.filter(|s| match &s.ty {
        TypeExpr::Struct(s) => s.members.iter().any(|m| m.place == place),
        _ => false,
    });
    types.next().map(|s| s.name.clone())
}

/// Onde está o corpo de uma rotina. Com vários do mesmo nome, prefere o de parâmetros iguais.
fn body_of(unit: &Unit, class: Option<&str>, symbol: &Symbol) -> Option<Place> {
    let detail = |s: &Symbol| s.detail.to_lowercase().replace(' ', "");
    let own = |r: &&Routine| {
        let class = match (r.class.as_deref(), class) {
            (Some(a), Some(b)) => same(a, b),
            (a, b) => a == b,
        };
        class && r.parent.is_none() && same(&r.symbol.name, &symbol.name)
    };
    let list: Vec<&Routine> = unit.routines.iter().filter(own).collect();
    let equal = list.iter().find(|r| detail(&r.symbol) == detail(symbol));
    equal.or(list.first()).map(|r| r.symbol.place)
}

fn target(unit: &Unit, place: Place) -> Result<Target, String> {
    let file = unit.files.get(place.file).ok_or("Arquivo desconhecido.")?;
    Ok(Target { file: file.clone(), pos: pos(place) })
}

fn class_named<'a>(unit: &'a Unit, name: &str) -> Option<(&'a Arc<Symbol>, &'a Struct)> {
    let last = name.rsplit('.').next().unwrap_or(name);
    unit.symbols.iter().chain(&unit.implementation).find_map(|symbol| match &symbol.ty {
        TypeExpr::Struct(s) if same(&symbol.name, last) => Some((symbol, &**s)),
        _ => None,
    })
}

#[derive(Default)]
struct List {
    items: Vec<Item>,
    seen: HashSet<String>,
    /// As rotinas com `overload` que já entraram, e os tipos dos parâmetros de cada uma.
    overloads: HashMap<String, HashSet<String>>,
    only_types: bool,
    /// Os tipos das propriedades já vistos, e se elas recebem um valor inteiro.
    classes: HashMap<String, bool>,
}

impl List {
    /// Falso se ele não entra na lista.
    fn add(&mut self, name: &str, detail: &str, kind: SymbolKind, rank: u8) -> bool {
        if self.only_types && kind != SymbolKind::Type {
            return false;
        }
        // Nomes repetidos: vale o mais próximo
        if !self.seen.insert(name.to_lowercase()) {
            return false;
        }
        let (name, detail) = (name.to_owned(), detail.to_owned());
        self.items.push(Item { name, detail, kind, rank, assigns: false });
        true
    }

    fn symbol(&mut self, symbol: &Symbol, rank: u8) -> bool {
        let key = symbol.name.to_lowercase();
        // Rotinas internas do compilador na unit System
        if key.starts_with("fpc_") {
            return false;
        }
        // A de uma classe acima com os mesmos tipos é a que esta substitui
        let types = || -> String {
            let ty = |p: &Arc<Symbol>| p.detail.split('=').next().unwrap_or("").trim().to_lowercase();
            symbol.params.iter().map(ty).collect::<Vec<_>>().join(";")
        };
        if let Some(known) = self.overloads.get_mut(&key) {
            let new = known.insert(types());
            // Quem não tem overload esconde o que vem depois
            if !symbol.overload {
                self.overloads.remove(&key);
            }
            if !new || self.only_types {
                return false;
            }
            let (name, detail) = (symbol.name.clone(), symbol.detail.clone());
            self.items.push(Item { name, detail, kind: symbol.kind, rank, assigns: false });
            return true;
        }
        let added = self.add(&symbol.name, &symbol.detail, symbol.kind, rank);
        if added && symbol.overload {
            self.overloads.insert(key, HashSet::from([types()]));
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O `|` marca o cursor.
    fn ask<T>(text: &str, question: impl FnOnce(&mut Analysis, Pos) -> T) -> T {
        let at = text.find('|').expect("cursor");
        let text = text.replacen('|', "", 1);
        let line = text[..at].matches('\n').count();
        let cursor = Pos::new(line, at - text[..at].rfind('\n').map_or(0, |i| i + 1));
        let mut library = Library::default();
        question(&mut Analysis::new(&mut library, Path::new("u.pas"), &text), cursor)
    }

    fn names(text: &str) -> Vec<String> {
        ask(text, |a, c| a.complete(c)).items.into_iter().map(|i| i.name).collect()
    }

    const TYPES: &str = "unit U; interface type
TBase = class private FBase: Byte; public Nome: string; constructor Create; end;
PRec = ^TRec; TRec = record X, Y: Integer; Dono: TBase; end;
TLista = class(TBase) function Pega(I: Byte): TRec; property Itens[I: Byte]: TRec; default; end;
TClasse = class of TLista; TFunc = function: TRec;
var L: TLista; P: PRec; M: array[1..2, 1..2] of TRec; C: TClasse; F: TFunc; O: TBase;
implementation
procedure TLista.Faz(Param: TRec); var Local: Byte; begin ";

    fn at(code: &str) -> Vec<String> {
        names(&format!("{TYPES}{code} end; end."))
    }

    #[test]
    fn an_unfinished_line_above_does_not_get_in_the_way() {
        assert!(at("O.\n  L.|").contains(&"Itens".to_owned()));
        assert!(at("O.\n  L.Pega(1).|").contains(&"Dono".to_owned()));
        let both = at("O.\n  |");
        assert!(both.contains(&"Nome".to_owned()) && both.contains(&"Local".to_owned()));
        let reason = |code: &str| ask(&format!("{TYPES}{code} end; end."), |a, c| a.complete(c)).reason;
        assert_eq!(reason("Nada.|"), "Não encontrei o que é \"Nada\" aqui.");
        assert_eq!(reason("Zzz|"), "Nenhum nome daqui contém \"Zzz\".");
        assert!(reason("// O.|\n").starts_with("Em comentários") && reason("O.|").is_empty());
    }

    #[test]
    fn completes_a_unit_with_dots_in_uses() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("componentes/CraftDAC");
        let mut library = Library::new(&[folder], Path::new(""), Vec::new());
        let mut ask = |line: &str| {
            let text = format!("unit U;\ninterface\n{line}");
            let done = Analysis::new(&mut library, Path::new("u.pas"), &text).complete(Pos::new(2, line.len()));
            (done.items.into_iter().map(|i| i.name).collect::<Vec<_>>(), done.start.byte, done.reason)
        };
        for line in ["uses CraftDAC.", "uses Classes, craftdac.Mem"] {
            let (names, start, reason) = ask(line);
            assert!(names.contains(&"DB".to_owned()) && names.contains(&"MemTable".to_owned()), "{names:?}");
            assert_eq!((start, reason.as_str()), (line.rfind('.').unwrap() + 1, ""));
        }
        assert!(ask("uses Craft").0.contains(&"CraftDAC.DB".to_owned()));
        assert_eq!(ask("uses Nada.").2, "Nenhuma unit começa com \"Nada.\".");
    }

    #[test]
    fn shows_every_overload() {
        let details = |code: &str, name: &str| -> Vec<String> {
            let text = format!(
                "unit U; interface type TBase = class procedure Open; virtual; overload; procedure Open(A: Byte); overload; \
                 procedure Hide(A: Byte); end; TFilha = class(TBase) \
                 procedure Open(const S: string); overload; procedure Open; override; overload; \
                 function Open(const S: string; V: array of Variant): Integer; overload; procedure Hide; end; \
                 function F(A: Byte): Byte; overload; function F(A: string): Byte; overload; \
                 var X: TFilha; implementation function F(A: Byte): Byte; begin end; \
                 function F(A: string): Byte; begin end; begin {code} end."
            );
            let items = ask(&text, |a, c| a.complete(c)).items;
            items.into_iter().filter(|i| i.name == name).map(|i| i.detail).collect()
        };
        assert_eq!(
            details("X.|", "Open"),
            ["(const S: string)", "", "(const S: string; V: array of Variant): Integer", "(A: Byte)"]
        );
        assert_eq!(details("X.|", "Hide"), [""]);
        assert_eq!(details("|", "F"), ["(A: Byte): Byte", "(A: string): Byte"]);
    }

    #[test]
    fn completes_after_a_dot() {
        let rec = ["Dono", "X", "Y"];
        for code in [
            "P^.|", "Param.|", "L.Pega(1).|", "L.Itens[2].|", "L[F(1, (2))].|", "M[1, 2].|",
            "M[1][2].|", "TRec(x).|", "(L).Pega(1).|", "F().|", "Self[1].|", "with L do Pega(1).|",
            "if a then Param.X|", "x := y + Param.|;", "PRec(q)^.|",
        ] {
            assert_eq!(at(code), rec, "{code}");
        }
        let class = ["Itens", "Pega", "Create", "FBase", "Nome"];
        for code in ["L.|", "TLista.Create.|", "(O as TLista).|", "Self.|", "TLista(O).|", "C.Create.|"] {
            let list = at(code);
            assert!(class.iter().all(|n| list.contains(&(*n).to_owned())), "{code}: {list:?}");
        }
        assert!(at("inherited Create; Param.Dono.|").contains(&"Nome".to_owned()));
        assert!(!at("Param.Dono.|").contains(&"Pega".to_owned()));
        for code in ["1.|", "nada.|", "'a|'", "{ Param.| }", "// Param.|", ".|", "Local.|"] {
            assert!(at(code).is_empty(), "{code}: {:?}", at(code));
        }
    }

    #[test]
    fn knows_which_properties_take_a_value() {
        let text = "unit U; interface type
TComponent = class end; TFonte = class end; TOutro = class(TComponent) end;
TBase = class protected
 property Titulo: string read F write F; property Fonte: TFonte read F write F;
 property Outro: TOutro read F write F; property Total: Integer read F;
 property Itens[I: Integer]: string read F write F; property AoMudar: TProc write F;
end;
TNovo = class(TBase) public property Titulo; property Fonte; property Outro; end;
implementation procedure P(N: TNovo; B: TBase); begin X.|";
        let list = |name: &str| {
            let items = ask(&text.replace("X.", &format!("{name}.")), |a, c| a.complete(c)).items;
            items.into_iter().filter(|i| i.assigns).map(|i| i.name).collect::<Vec<_>>()
        };
        assert_eq!(list("B"), ["AoMudar", "Outro", "Titulo"]);
        assert!(list("N").contains(&"Titulo".to_owned()) && !list("N").contains(&"Fonte".to_owned()));
    }

    #[test]
    fn completes_names_in_scope() {
        let list = at("|");
        assert_eq!(list[..2], ["Local", "Param"], "o mais próximo primeiro");
        for name in ["Pega", "Nome", "L", "TRec", "begin", "WriteLn", "Self"] {
            assert!(list.contains(&name.to_owned()), "{name}");
        }
        assert!(at("with Param do begin a; |").contains(&"Y".to_owned()));
        assert!(!at("with Param do a; |").contains(&"Y".to_owned()));
        let types = names(&format!("{TYPES} end; var x: |"));
        assert!(types.contains(&"TRec".to_owned()) && types.contains(&"string".to_owned()));
        assert!(!types.contains(&"L".to_owned()) && !types.contains(&"begin".to_owned()));
    }

    #[test]
    fn finds_declarations() {
        let text = "unit U;\ninterface\ntype\n  TX = class\n    procedure A(B: Byte);\n    \
                    procedure A(B: Word);\n  end;\nvar X: TX;\nimplementation\n\
                    procedure TX.A(B: Byte);\nbegin\n  X.A(B);\nend;\n\
                    procedure TX.A(B: Word);\nbegin\nend;\nend.";
        let go = |mark: &str, offset: usize| {
            let at = text.find(mark).expect(mark) + offset;
            let marked = format!("{}|{}", &text[..at], &text[at..]);
            let result = ask(&marked, |a, c| a.declaration(c)).map(|t| t.pos);
            let other = ask(&marked, |a, c| a.counterpart(c)).map(|t| t.pos);
            (result, other)
        };
        assert_eq!(go("X.A(B);", 0).0, Ok(Pos::new(7, 4)));
        assert_eq!(go("X.A(B);", 3).0, Ok(Pos::new(4, 14)));
        assert_eq!(go("X.A(B);", 5), (Ok(Pos::new(9, 15)), Ok(Pos::new(4, 14))));
        assert_eq!(go("A(B: Word)", 1).0, Ok(Pos::new(13, 13)), "a versão certa");
        assert_eq!(go("TX.A(B: Word)", 3).0, Ok(Pos::new(5, 14)));
        assert_eq!(go("TX.A(B: Word)", 1).0, Ok(Pos::new(3, 2)));
        assert!(go("Byte)", 1).0.unwrap_err().contains("compilador"));
        assert!(go("interface", 0).1.is_err());
    }

    #[test]
    fn says_what_a_name_is() {
        let text = "unit U;\ninterface\ntype\n  // Um cliente\n  TX = class(TObject)\n    // O nome dele\n    \
                    Nome: string;\n    procedure A(B: Byte);\n    procedure C;\n    \
                    property P: string read Nome;\n  end;\nconst\n  Max = 10;\nvar X: TX;\nimplementation\n\
                    { TX }\nprocedure TX.C;\nvar L: Integer;\nbegin\n  L := Max; X.P := '';\nend;\n\
                    /// <summary>Faz A</summary>\nprocedure TX.A(B: Byte);\nbegin\n  X.A(B); X.Nome := ''; X.C; Inc(B);\nend;\nend.";
        let info = |mark: &str, offset: usize| {
            let at = text.find(mark).expect(mark) + offset;
            let info = ask(&format!("{}|{}", &text[..at], &text[at..]), |a, c| a.info(c));
            info.map(|i| (i.declaration, i.comment, i.line)).unwrap_or_default()
        };
        let is = |declaration: &str, comment: &str, line| (declaration.to_owned(), comment.to_owned(), line);
        assert_eq!(info("X.A(B);", 2), is("procedure TX.A(B: Byte)", "Faz A", 8));
        assert_eq!(info("A(B: Byte)", 0), is("procedure TX.A(B: Byte)", "Faz A", 8), "no cabeçalho");
        assert_eq!(info("X.A(B);", 4), is("var B: Byte", "", 23));
        assert_eq!(info("X.Nome", 3), is("var TX.Nome: string", "O nome dele", 7));
        assert_eq!(info("Nome: string", 1), is("var TX.Nome: string", "O nome dele", 7), "na declaração");
        assert_eq!(info("X: TX", 4), is("type TX = class(TObject)", "Um cliente", 5));
        assert_eq!(info("X.C; Inc", 2), is("procedure TX.C", "", 9), "{{ TX }} não é um comentário dele");
        assert_eq!(info("X.P", 2), is("property TX.P: string", "", 10));
        assert_eq!(info("L := Max", 0), is("var L: Integer", "", 18));
        assert_eq!(info("L := Max", 6), is("const Max = 10", "", 13));
        assert_eq!(info("Inc(B)", 1), is("procedure Inc(var X; Increment)", "", 0));
        for (mark, offset) in [("begin", 1), ("Faz A", 1), (":= ''", 4)] {
            assert_eq!(info(mark, offset), Default::default(), "{mark}");
        }
    }

    #[test]
    fn picks_the_overload_that_was_called() {
        let text = "unit U; interface type TBase = class\n// Nenhum\nprocedure Open; end;\nTX = class(TBase)\n\
                    // Texto\nprocedure Open(const S: string); overload;\n\
                    // Texto e valores\nprocedure Open(const S: string; const V: array of Variant); overload;\n\
                    // Valores\nprocedure Open(const V: array of Variant); overload; end;\n\
                    // Byte\nfunction F(A: Byte): Byte; overload;\n// Dois\nfunction F(A, B: Byte; C: Byte = 0): Byte; overload;\n\
                    var X: TX; implementation begin CODE end.";
        let comment = |code: &str| {
            let text = text.replace("CODE", code);
            let mut library = Library::default();
            let (line, code) = text.lines().enumerate().last().unwrap();
            let at = code.find("begin ").unwrap() + 6 + usize::from(code.contains("X.")) * 2;
            Analysis::new(&mut library, Path::new("u.pas"), &text).info(Pos::new(line, at)).unwrap().comment
        };
        for (code, expected) in [
            ("X.Open;", "Nenhum"), ("X.Open()", "Nenhum"), ("X.Open('a')", "Texto"), ("X.Open('a', [1, F(2, 3)])", "Texto e valores"),
            ("X.Open([1, 2])", "Valores"), ("F(1)", "Byte"), ("F((1), F(2, 3))", "Dois"), ("F(1, 2, 3)", "Dois"),
        ] {
            assert_eq!(comment(code), expected, "{code}");
        }
    }

    /// Tudo o que aparece no Inspetor, e os métodos que o programa chama, têm um resumo.
    #[test]
    fn craftdac_explains_itself() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("componentes/CraftDAC");
        let mut missing = Vec::new();
        for (unit, classes) in [
            ("DB", &["TCDQuery", "TCDConnection"][..]), ("MemTable", &["TCDMemTable"]), ("Table", &["TCDTable"]),
            ("Script", &["TCDScript"]), ("Monitor", &["TCDMonitor"]), ("SQLite", &["TCDSQLiteOptions"]),
            ("Servers", &["TCDServerOptions"]), ("Driver", &["ECDDatabaseError", "ECDConflictError"]),
        ] {
            let path = folder.join(format!("CraftDAC.{unit}.pas"));
            let text = super::super::pascraft_files::read_text(&path).unwrap();
            let unit = Library::default().parse(&path, &text, true).0;
            let lines: Vec<&str> = text.split('\n').collect();
            for name in classes {
                let (class, parts) = class_named(&unit, name).unwrap();
                let public = parts.members.iter().filter(|m| m.visibility == Visibility::Public);
                let own = public.filter(|m| {
                    let internal = ["Create", "Destroy", "Copy", "Assign", "IndexDefs", "IndexName", "MaxIndexesCount"];
                    !internal.contains(&m.name.as_str())
                });
                for symbol in [class].into_iter().chain(own) {
                    if comment_above(&lines, symbol.place.line).is_empty() {
                        missing.push(format!("{name}.{}", symbol.name));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn finds_fields_inside_the_class() {
        let text = "unit U; interface type TX = class\n FA: Byte;\n property A: Byte read F|A; end; \
                    implementation end.";
        assert_eq!(ask(text, |a, c| a.declaration(c)).unwrap().pos, Pos::new(1, 1));
    }

    /// As linhas de um include não se misturam com as da unit.
    #[test]
    fn ignores_routines_from_includes() {
        let dir = std::env::temp_dir().join(format!("pascraft-inc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let include = "\n\n\n\nprocedure Outra; begin\n\n\n\n\n\n\nend;";
        std::fs::write(dir.join("a.inc"), include).unwrap();
        let text = "unit U; interface implementation\nprocedure P;\nvar Local: Byte;\nbegin\n\n \nend;\n\
                    {$I a.inc}\nend.";
        let mut library = Library::default();
        let mut analysis = Analysis::new(&mut library, &dir.join("u.pas"), text);
        let items = analysis.complete(Pos::new(5, 1)).items;
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(items[0].name, "Local");
    }

    #[test]
    fn survives_any_position() {
        let text = format!("{TYPES} with L, P^ do Pega(1).X := (O as TLista).Itens[1].X; end; end.");
        for at in 0..=text.len() {
            let whole = format!("{}|{}", &text[..at], &text[at..]);
            let cut = format!("{}|", &text[..at]);
            for text in [whole, cut] {
                ask(&text, |a, c| {
                    a.complete(c);
                    let _ = a.declaration(c);
                    let _ = a.counterpart(c);
                });
            }
        }
    }

    /// Com os fontes de verdade do FPC e da LCL, se o Lazarus estiver instalado.
    #[test]
    fn knows_the_real_libraries() {
        let folder = std::env::var("PASCRAFT_LAZARUS").unwrap_or(r"C:\lazarus".into());
        let lazarus = Path::new(&folder);
        let sources = ["3.2.4", "3.2.2"].map(|v| lazarus.join("fpc").join(v).join("source"));
        let Some(source) = sources.into_iter().find(|s| s.is_dir()) else { return };
        let packages = super::super::pascraft_packages::PackageFinder::new(lazarus, None)
            .resolve(&[("LCL".into(), None)]);
        let start = std::time::Instant::now();
        let mut library = Library::new(&packages.sources, &source, vec!["LCL".into()]);
        println!("índice: {:?}", start.elapsed());
        let text = "unit Unit1; {$mode objfpc}{$H+} interface uses Classes, SysUtils, Forms, Controls, \
                    Graphics, Dialogs, StdCtrls, ExtCtrls, ComCtrls, Windows, Grids; type TForm1 = class(TForm) \
                    Button1: TButton; Memo1: TMemo; Grid: TStringGrid; Lista: TStringList; end; var Form1: TForm1; \
                    S: string; T: TDateTime; implementation procedure TForm1.X(Sender: TObject); begin ";
        let mut ask = |code: &str| {
            let text = format!("{text}{code}");
            let start = std::time::Instant::now();
            library.start(Vec::new());
            let mut analysis = Analysis::new(&mut library, Path::new("unit1.pas"), &text);
            let items = analysis.complete(Pos::new(0, text.len())).items;
            println!("{code:28} {:5} itens em {:?}", items.len(), start.elapsed());
            items.into_iter().map(|i| format!("{}{}", i.name, i.detail)).collect::<Vec<_>>()
        };
        for (code, wanted) in [
            ("Button1.", "Caption: TCaption"),
            ("Button1.", "Width: Integer"),
            ("Button1.", "SetFocus"),
            ("Button1.", "Free"),
            ("Self.", "DoClose"),
            ("Button1.Font.", "Color: TColor"),
            ("Button1.Font.", "Name: string"),
            ("Memo1.Lines.", "Add(const S: string): Integer"),
            // string no FPC 3.2.2, AnsiString no 3.2.4
            ("Memo1.Lines[0].", "Trim: "),
            ("Grid.Canvas.Brush.", "Style: TFPBrushStyle"),
            ("Lista.", "Count: Integer"),
            ("(Sender as TButton).", "ModalResult: TModalResult"),
            ("Application.", "ProcessMessages"),
            ("Screen.Forms[0].", "ShowModal: Integer"),
            ("Self.", "OnCreate: TNotifyEvent"),
            ("ShowMess", "ShowMessage(const aMsg: string)"),
            ("ShowMess", "IntToStr(Value: Longint): string"),
            ("ShowMess", "alClient: TAlign"),
            ("ShowMess", "clRed= TColor($0000FF)"),
            ("ShowMess", "GetTickCount: DWORD"),
            ("S.", "ToUpper: "),
            ("SysUtils.", "FormatDateTime"),
            ("TStringList.", "Create"),
            ("TStringList.Create.", "Sort"),
            ("Form1.Components[0].", "Name: TComponentName"),
        ] {
            let list = ask(code);
            let name: String = wanted.chars().take_while(|c| is_word(*c)).collect();
            let near: Vec<_> = list.iter().filter(|i| i.starts_with(&name)).take(4).collect();
            assert!(list.iter().any(|i| i.starts_with(wanted)), "{code} {wanted}: {near:?}");
            let hidden = code == "Button1." && list.iter().any(|i| i.starts_with("CreateWnd"));
            assert!(!hidden, "protegido");
        }
        let start = std::time::Instant::now();
        let names = library.unit_names();
        println!("{} units em {:?}", names.len(), start.elapsed());
        for name in ["Classes", "SysUtils", "StdCtrls", "fpjson", "Windows"] {
            assert!(names.iter().any(|n| same(n, name)), "{name}");
        }
    }
}
