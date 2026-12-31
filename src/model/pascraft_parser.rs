//! Model: as declarações de uma unit. Tolera código incompleto: a pessoa está digitando.

use std::path::PathBuf;
use std::sync::Arc;

use super::pascraft_lexer::{Place, Source, Token, TokenKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Unit,
    Type,
    Const,
    Var,
    Property,
    Procedure,
    Function,
    Constructor,
    Destructor,
    Keyword,
}

impl SymbolKind {
    pub fn is_routine(self) -> bool {
        matches!(self, Self::Procedure | Self::Function | Self::Constructor | Self::Destructor)
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Unit => "unit",
            Self::Type => "type",
            Self::Const => "const",
            Self::Var => "var",
            Self::Property => "property",
            Self::Procedure => "procedure",
            Self::Function => "function",
            Self::Constructor => "constructor",
            Self::Destructor => "destructor",
            Self::Keyword => "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Visibility {
    Private,
    Protected,
    #[default]
    Public,
}

#[derive(Debug, Clone, Default)]
pub enum TypeExpr {
    #[default]
    None,
    /// Pode ter pontos: `Graphics.TColor`.
    Named(Arc<str>),
    Pointer(Arc<TypeExpr>),
    Array(Arc<TypeExpr>),
    ClassOf(Arc<TypeExpr>),
    /// Procedimento ou função guardado em variável, com o resultado.
    Routine(Arc<TypeExpr>),
    Struct(Arc<Struct>),
    /// Enumerado, conjunto, intervalo: nada depois do ponto.
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructKind {
    Class,
    Interface,
    Record,
}

#[derive(Debug, Clone)]
pub struct Struct {
    pub kind: StructKind,
    pub ancestors: Vec<TypeExpr>,
    pub members: Vec<Arc<Symbol>>,
    pub helper_for: Option<TypeExpr>,
    /// `TX = class;`, com o resto declarado depois.
    pub forward: bool,
}

#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    /// O que vem depois do nome: parâmetros, tipo ou valor.
    pub detail: String,
    /// O tipo do valor, o resultado da função ou, em um tipo, a definição.
    pub ty: TypeExpr,
    pub params: Vec<Arc<Symbol>>,
    pub place: Place,
    pub visibility: Visibility,
    /// `property Items[...]; default`
    pub default: bool,
    /// Uma propriedade com `write`.
    pub writable: bool,
    /// Uma rotina com `overload`: pode haver outras com o mesmo nome.
    pub overload: bool,
}

/// Uma rotina com corpo.
#[derive(Debug)]
pub struct Routine {
    pub class: Option<String>,
    pub symbol: Arc<Symbol>,
    pub locals: Vec<Arc<Symbol>>,
    /// A rotina em volta.
    pub parent: Option<usize>,
    pub start: Place,
    /// O `begin` do corpo.
    pub body: Place,
    pub end: Place,
}

#[derive(Debug, Default)]
pub struct Unit {
    pub name: String,
    pub files: Vec<PathBuf>,
    pub uses: Vec<String>,
    pub implementation_uses: Vec<String>,
    pub symbols: Vec<Arc<Symbol>>,
    pub implementation: Vec<Arc<Symbol>>,
    pub routines: Vec<Routine>,
}

const RESERVED: &[&str] = &[
    "and", "array", "as", "asm", "begin", "case", "class", "const", "constructor", "destructor",
    "div", "do", "downto", "else", "end", "except", "exports", "file", "finalization", "finally",
    "for", "function", "goto", "if", "implementation", "in", "inherited", "initialization",
    "inline", "interface", "is", "label", "library", "mod", "nil", "not", "object", "of", "or",
    "packed", "procedure", "program", "property", "raise", "record", "repeat", "resourcestring",
    "set", "shl", "shr", "string", "then", "threadvar", "to", "try", "type", "unit", "until",
    "uses", "var", "while", "with", "xor",
];
/// Onde uma nova declaração começa, mesmo que a anterior tenha ficado sem `;`.
const SECTIONS: &[&str] = &[
    "begin", "const", "constructor", "destructor", "end", "finalization", "function",
    "implementation", "initialization", "procedure", "property", "resourcestring", "threadvar",
    "type", "uses", "var",
];
const DIRECTIVES: &[&str] = &[
    "abstract", "alias", "assembler", "cdecl", "compilerproc", "cvar", "deprecated", "dispid",
    "dynamic", "experimental", "export", "external", "far", "final", "forward", "inline",
    "internconst", "internproc", "interrupt", "iocheck", "local", "message", "mwpascal", "near",
    "noreturn", "nostackframe", "overload", "override", "pascal", "platform", "register",
    "reintroduce", "rtlproc", "safecall", "saveregisters", "softfloat", "static", "stdcall",
    "syscall", "unimplemented", "varargs", "vectorcall", "virtual", "weakexternal", "winapi",
];
const MAX_DEPTH: usize = 64;
const MAX_DETAIL: usize = 160;

pub fn is_reserved(token: &Token) -> bool {
    !token.escaped && RESERVED.binary_search(&token.text.to_ascii_lowercase().as_str()).is_ok()
}

pub fn is_name(token: &Token) -> bool {
    token.kind == TokenKind::Word && !is_reserved(token)
}

/// Lê a unit. Devolve também as partes do código, para quem analisa o texto em volta do cursor.
pub fn parse(source: Source) -> (Unit, Vec<Token>) {
    let mut parser = Parser { tokens: source.tokens, at: 0, enums: Vec::new(), depth: 0 };
    let mut unit = Unit { files: source.files, ..Default::default() };
    parser.unit(&mut unit);
    for list in [&mut unit.symbols, &mut unit.implementation] {
        drop_forwards(list);
    }
    (unit, parser.tokens)
}

fn is_forward(symbol: &Symbol) -> bool {
    matches!(&symbol.ty, TypeExpr::Struct(s) if s.forward)
}

fn drop_forwards(list: &mut Vec<Arc<Symbol>>) {
    let full: std::collections::HashSet<String> = list
        .iter()
        .filter(|s| s.kind == SymbolKind::Type && !is_forward(s))
        .map(|s| s.name.to_lowercase())
        .collect();
    list.retain(|s| !is_forward(s) || !full.contains(&s.name.to_lowercase()));
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    /// Valores dos enumerados lidos: pertencem ao lugar onde o tipo está.
    enums: Vec<Arc<Symbol>>,
    depth: usize,
}

struct Header {
    symbol: Symbol,
    class: Option<String>,
    has_body: bool,
}

impl Parser {
    fn is(&self, text: &str) -> bool {
        self.is_at(0, text)
    }

    fn is_at(&self, offset: usize, text: &str) -> bool {
        self.tokens.get(self.at + offset).is_some_and(|t| t.is(text))
    }

    fn is_any(&self, list: &[&str]) -> bool {
        self.tokens.get(self.at).is_some_and(|t| t.is_any(list))
    }

    fn is_name(&self) -> bool {
        self.tokens.get(self.at).is_some_and(is_name)
    }

    fn ended(&self) -> bool {
        self.at >= self.tokens.len()
    }

    fn eat(&mut self, text: &str) -> bool {
        let found = self.is(text);
        self.at += usize::from(found);
        found
    }

    fn place(&self) -> Place {
        self.tokens.get(self.at).or(self.tokens.last()).map(|t| t.place).unwrap_or_default()
    }

    fn name(&mut self) -> Option<(String, Place)> {
        let token = self.tokens.get(self.at).filter(|t| is_name(t))?;
        let result = (token.text.to_string(), token.place);
        self.at += 1;
        Some(result)
    }

    /// `a.b.c`
    fn dotted(&mut self) -> Option<(String, Place)> {
        let (mut name, mut place) = self.name()?;
        while self.is(".") && self.tokens.get(self.at + 1).is_some_and(is_name) {
            self.at += 1;
            let (next, at) = self.name()?;
            name = format!("{name}.{next}");
            place = at;
        }
        Some((name, place))
    }

    /// Avança até um dos símbolos, fora de parênteses, sem passar dele. Para antes de uma nova
    /// seção, para uma declaração incompleta não engolir as próximas.
    fn skip_to(&mut self, stops: &[&str]) {
        let mut level = 0usize;
        while let Some(token) = self.tokens.get(self.at) {
            if (level == 0 && token.is_any(stops)) || token.is_any(SECTIONS) {
                return;
            }
            if token.is_any(&["(", "["]) {
                level += 1;
            } else if token.is_any(&[")", "]"]) {
                level = level.saturating_sub(1);
            }
            self.at += 1;
        }
    }

    fn finish(&mut self) {
        self.skip_to(&[";"]);
        self.eat(";");
    }

    /// `<T>` ou `<T: TObject>`.
    fn generics(&mut self) {
        if !self.is("<") {
            return;
        }
        let start = self.at;
        let mut level = 0;
        while let Some(token) = self.tokens.get(self.at) {
            if token.is("<") {
                level += 1;
            } else if token.is(">") {
                level -= 1;
            } else if token.is_any(&["(", "=", ":="]) || token.is_any(SECTIONS) {
                break;
            }
            self.at += 1;
            if level == 0 {
                return;
            }
        }
        self.at = start + 1; // não era um genérico
    }

    /// O código entre duas posições, em uma linha.
    fn text(&self, from: usize, to: usize) -> String {
        let mut text = String::new();
        let tokens = &self.tokens[from.min(to)..to.min(self.tokens.len())];
        for (index, token) in tokens.iter().enumerate() {
            let previous = index.checked_sub(1).map(|i| &tokens[i]);
            let space = previous.is_some_and(|p| {
                let glued = p.is_any(&["(", "[", ".", "^", "@", "<", ".."])
                    || token.is_any(&["(", ")", "[", "]", ".", ",", ";", ":", "^", "<", ">", ".."]);
                !glued || (p.is("of") || p.is("const")) && token.is_any(&["(", "[", "^"])
            });
            if space {
                text.push(' ');
            }
            text.push_str(&token.text);
            if text.len() > MAX_DETAIL {
                text.push('…');
                break;
            }
        }
        text
    }

    fn unit(&mut self, unit: &mut Unit) {
        let is_unit = self.is("unit");
        if self.is_any(&["unit", "program", "library", "package"]) {
            self.at += 1;
            unit.name = self.dotted().map(|(name, _)| name).unwrap_or_default();
            self.finish();
        }
        if is_unit {
            while !self.ended() && !self.is_any(&["interface", "implementation"]) {
                self.at += 1;
            }
            self.eat("interface");
            let mut symbols = Vec::new();
            self.declarations(&mut symbols, unit, false, None);
            unit.symbols = symbols;
        }
        self.eat("implementation");
        let mut symbols = Vec::new();
        while !self.ended() {
            self.declarations(&mut symbols, unit, true, None);
            self.at += 1; // begin, end ou o que não foi entendido
        }
        unit.implementation = symbols;
    }

    fn declarations(
        &mut self,
        out: &mut Vec<Arc<Symbol>>,
        unit: &mut Unit,
        bodies: bool,
        parent: Option<usize>,
    ) {
        while let Some(token) = self.tokens.get(self.at) {
            if token.is("uses") {
                self.at += 1;
                let list =
                    if bodies { &mut unit.implementation_uses } else { &mut unit.uses };
                while let Some((name, _)) = self.dotted() {
                    list.push(name);
                    self.skip_to(&[",", ";"]);
                    if !self.eat(",") {
                        break;
                    }
                }
                self.eat(";");
            } else if token.is("type") {
                self.at += 1;
                self.types(out);
            } else if token.is_any(&["const", "resourcestring"]) {
                self.at += 1;
                self.constants(out);
            } else if token.is_any(&["var", "threadvar"]) {
                self.at += 1;
                self.variables(out);
            } else if token.is_any(&["procedure", "function", "constructor", "destructor", "operator"])
            {
                let start = self.at;
                let Some(header) = self.header(false) else { continue };
                if parent.is_some() && header.class.is_some() {
                    self.at = start; // o begin da rotina anterior ainda não foi escrito
                    return;
                }
                let has_body = bodies && header.has_body;
                let symbol = Arc::new(header.symbol);
                if header.class.is_none() {
                    out.push(symbol.clone());
                }
                if has_body {
                    self.routine(header.class, symbol, unit, parent, start);
                }
            } else if token.is_any(&["begin", "asm", "implementation", "initialization", "finalization", "end"]) {
                return;
            } else {
                self.at += 1;
            }
        }
    }

    fn routine(
        &mut self,
        class: Option<String>,
        symbol: Arc<Symbol>,
        unit: &mut Unit,
        parent: Option<usize>,
        start: usize,
    ) {
        let index = unit.routines.len();
        let start = self.tokens[start].place;
        let mut locals = symbol.params.clone();
        if !matches!(symbol.ty, TypeExpr::None) {
            let name = "Result".to_owned();
            locals.push(Arc::new(Symbol { name, kind: SymbolKind::Var, ..(*symbol).clone() }));
        }
        unit.routines.push(Routine {
            class,
            symbol,
            locals: Vec::new(),
            parent,
            start,
            body: start,
            end: start,
        });
        self.depth += 1;
        if self.depth < MAX_DEPTH {
            self.declarations(&mut locals, unit, true, Some(index));
        }
        self.depth -= 1;
        let body = self.place();
        if self.is_any(&["begin", "asm"]) {
            let mut level = 0usize;
            while let Some(token) = self.tokens.get(self.at) {
                if token.is_any(&["begin", "case", "try", "asm"]) {
                    level += 1;
                } else if token.is("end") {
                    level -= 1;
                } else if token.is_any(&[
                    "procedure", "function", "constructor", "destructor", "initialization",
                    "finalization",
                ]) {
                    break; // falta um end, e a próxima rotina já começou
                }
                self.at += 1;
                if level == 0 {
                    break;
                }
            }
        }
        // Até o começo do que vem depois: o cursor pode estar logo após o último end
        let end = match self.tokens.get(self.at) {
            Some(token) => token.place,
            None => Place { line: usize::MAX, ..Default::default() },
        };
        let routine = &mut unit.routines[index];
        routine.locals = locals;
        routine.body = body;
        routine.end = end;
    }

    /// Cabeçalho de rotina, com as diretivas.
    fn header(&mut self, in_class: bool) -> Option<Header> {
        let kind = match self.tokens[self.at].text.to_ascii_lowercase().as_str() {
            "function" | "operator" => SymbolKind::Function,
            "constructor" => SymbolKind::Constructor,
            "destructor" => SymbolKind::Destructor,
            _ => SymbolKind::Procedure,
        };
        self.at += 1;
        let (mut name, mut place) = self.name().or_else(|| {
            self.finish(); // operadores como +
            None
        })?;
        self.generics();
        let mut class: Option<String> = None;
        while self.is(".") && self.tokens.get(self.at + 1).is_some_and(is_name) {
            self.at += 1;
            let (next, at) = self.name()?;
            self.generics();
            class = Some(class.map_or(name.clone(), |c| format!("{c}.{name}")));
            (name, place) = (next, at);
        }
        let start = self.at;
        let params = self.params("(", ")");
        let mut ty = TypeExpr::None;
        if self.is_name() && kind == SymbolKind::Function {
            self.at += 1; // operator := (a: T) nome: T
        }
        if self.eat(":") {
            ty = self.type_expr("");
        }
        let detail = self.text(start, self.at);
        self.finish();
        let (mut has_body, mut overload) = (true, false);
        while let Some(token) = self.tokens.get(self.at) {
            if token.is_any(&["forward", "external", "internproc", "abstract"]) {
                has_body = false;
            }
            overload |= token.is("overload") && !self.is_at(1, ":") && !self.is_at(1, ",");
            let directive = !token.escaped
                && DIRECTIVES.binary_search(&token.text.to_ascii_lowercase().as_str()).is_ok();
            let old_style = token.is("[") && !in_class;
            let public = !in_class && token.is("public") && !self.is_at(1, ":");
            if !directive && !old_style && !public {
                break;
            }
            // Um campo pode se chamar Message ou Local
            if self.is_at(1, ":") || self.is_at(1, ",") {
                break;
            }
            self.at += 1;
            self.skip_to(&[";"]);
            self.eat(";");
        }
        let symbol = Symbol {
            name,
            kind,
            detail,
            ty,
            params,
            place,
            visibility: Visibility::Public,
            default: false,
            writable: false,
            overload,
        };
        Some(Header { symbol, class, has_body })
    }

    fn params(&mut self, open: &str, close: &str) -> Vec<Arc<Symbol>> {
        let mut result = Vec::new();
        if !self.eat(open) {
            return result;
        }
        while !self.ended() && !self.eat(close) {
            let start = self.at;
            if self.is_any(&["const", "var", "out", "constref"]) {
                self.at += 1;
            }
            self.fields(&mut result, SymbolKind::Var, Visibility::Public);
            if self.is("=") {
                self.skip_to(&[";", close]);
            }
            self.eat(";");
            if self.at == start {
                if self.is_any(SECTIONS) {
                    break;
                }
                self.at += 1;
            }
        }
        result
    }

    /// `a, b: Tipo`, sem o que vem depois.
    fn fields(&mut self, out: &mut Vec<Arc<Symbol>>, kind: SymbolKind, visibility: Visibility) {
        let mut names = Vec::new();
        while let Some(name) = self.name() {
            names.push(name);
            if !self.eat(",") {
                break;
            }
        }
        let start = self.at;
        let mut ty = TypeExpr::None;
        if self.eat(":") {
            ty = self.type_expr("");
        }
        let detail = match &ty {
            TypeExpr::Struct(_) => String::new(),
            _ => self.text(start, self.at),
        };
        for (name, place) in names {
            out.push(Arc::new(Symbol {
                name,
                kind,
                detail: detail.clone(),
                ty: ty.clone(),
                params: Vec::new(),
                place,
                visibility,
                default: false,
                writable: false,
                overload: false,
            }));
        }
        out.append(&mut self.enums);
    }

    fn variables(&mut self, out: &mut Vec<Arc<Symbol>>) {
        while self.is_name() {
            self.fields(out, SymbolKind::Var, Visibility::Public);
            self.finish();
            while self.is_any(&["external", "cvar", "public", "export"]) {
                self.finish();
            }
        }
    }

    fn constants(&mut self, out: &mut Vec<Arc<Symbol>>) {
        while let Some((name, place)) = self.name() {
            let start = self.at;
            let mut ty = TypeExpr::None;
            if self.eat(":") {
                ty = self.type_expr("");
            }
            self.skip_to(&[";"]);
            let detail = self.text(start, self.at);
            if matches!(ty, TypeExpr::None)
                && self.tokens.get(start + 1).is_some_and(|t| t.kind == TokenKind::Text)
            {
                ty = TypeExpr::Named("string".into());
            }
            self.eat(";");
            out.push(Arc::new(Symbol {
                name,
                kind: SymbolKind::Const,
                detail,
                ty,
                params: Vec::new(),
                place,
                visibility: Visibility::Public,
                default: false,
                writable: false,
                overload: false,
            }));
            out.append(&mut self.enums);
        }
    }

    fn types(&mut self, out: &mut Vec<Arc<Symbol>>) {
        loop {
            if self.is("generic") && !self.is_at(1, "=") {
                self.at += 1;
            }
            if self.is("[") {
                self.finish(); // atributos
            }
            let Some((name, place)) = self.name() else { return };
            self.generics();
            if !self.eat("=") {
                self.finish();
                continue;
            }
            let start = self.at;
            let ty = self.type_expr(&name);
            let detail = match &ty {
                TypeExpr::Struct(s) => {
                    let to = (start..self.at)
                        .find(|i| *i > start && self.tokens[*i - 1].is(")"))
                        .filter(|_| !s.ancestors.is_empty());
                    let to = to.unwrap_or(start + 1);
                    format!("= {}", self.text(start, to))
                }
                _ => format!("= {}", self.text(start, self.at)),
            };
            self.finish();
            // TProc = procedure; stdcall;
            while self.tokens.get(self.at).is_some_and(|t| t.is_any(DIRECTIVES))
                && !self.is_at(1, "=")
            {
                self.finish();
            }
            out.push(Arc::new(Symbol {
                name,
                kind: SymbolKind::Type,
                detail,
                ty,
                params: Vec::new(),
                place,
                visibility: Visibility::Public,
                default: false,
                writable: false,
                overload: false,
            }));
            out.append(&mut self.enums);
        }
    }

    fn type_expr(&mut self, owner: &str) -> TypeExpr {
        self.depth += 1;
        let result =
            if self.depth < MAX_DEPTH { self.type_inner(owner) } else { TypeExpr::None };
        self.depth -= 1;
        result
    }

    fn type_inner(&mut self, owner: &str) -> TypeExpr {
        while self.is_any(&["packed", "bitpacked", "specialize"]) || self.is("type") {
            if self.is("type") && self.is_at(1, "helper") {
                break;
            }
            self.at += 1;
        }
        let Some(token) = self.tokens.get(self.at) else { return TypeExpr::None };
        if token.is("^") {
            self.at += 1;
            return TypeExpr::Pointer(Arc::new(self.type_expr("")));
        }
        if token.is("(") {
            self.enumeration(owner);
            return TypeExpr::Plain;
        }
        if token.is("array") {
            self.at += 1;
            let mut levels = 1;
            if self.eat("[") {
                let mut level = 1;
                while let Some(token) = self.tokens.get(self.at) {
                    if token.is_any(SECTIONS) {
                        break;
                    }
                    if token.is_any(&["[", "("]) {
                        level += 1;
                    } else if token.is_any(&["]", ")"]) {
                        level -= 1;
                    } else if token.is(",") && level == 1 {
                        levels += 1;
                    }
                    self.at += 1;
                    if level == 0 {
                        break;
                    }
                }
            }
            self.eat("of");
            if self.eat("const") {
                return TypeExpr::Array(Arc::new(TypeExpr::Named("TVarRec".into())));
            }
            let mut result = self.type_expr("");
            for _ in 0..levels {
                result = TypeExpr::Array(Arc::new(result));
            }
            return result;
        }
        if token.is_any(&["set", "file"]) {
            self.at += 1;
            if self.eat("of") {
                self.type_expr(owner);
            }
            return TypeExpr::Plain;
        }
        if token.is_any(&["procedure", "function"]) {
            self.at += 1;
            self.params("(", ")");
            let mut result = TypeExpr::None;
            if self.eat(":") {
                result = self.type_expr("");
            }
            if self.is("of") || self.is("is") {
                self.at += 2; // of object, is nested
            }
            return TypeExpr::Routine(Arc::new(result));
        }
        if token.is("reference") && self.is_at(1, "to") {
            self.at += 2;
            return self.type_expr("");
        }
        if token.is("class") && self.is_at(1, "of") {
            self.at += 2;
            return TypeExpr::ClassOf(Arc::new(self.type_expr("")));
        }
        if token.is_any(&["class", "object", "record", "interface", "dispinterface", "type"]) {
            return TypeExpr::Struct(Arc::new(self.structure()));
        }
        if token.is("string") {
            self.at += 1;
            if self.eat("[") {
                self.skip_to(&["]"]);
                self.eat("]");
            }
            return TypeExpr::Named("string".into());
        }
        let is_word = token.kind == TokenKind::Word;
        if let Some((name, _)) = self.dotted() {
            self.generics();
            if self.is("..") || self.is("(") && !self.is_at(1, ")") {
                self.skip_to(&[";", ")", "=", ","]);
                return TypeExpr::Plain;
            }
            if name.eq_ignore_ascii_case("AnsiString") && self.is("(") {
                self.skip_to(&[";"]);
            }
            return TypeExpr::Named(name.into());
        }
        if !is_word {
            self.skip_to(&[";", ")", "=", ","]); // intervalo
            return TypeExpr::Plain;
        }
        TypeExpr::None
    }

    fn enumeration(&mut self, owner: &str) {
        let start = self.at;
        self.at += 1;
        let ty = if owner.is_empty() { TypeExpr::Plain } else { TypeExpr::Named(owner.into()) };
        while let Some((name, place)) = self.name() {
            if self.is_any(&["=", ":="]) {
                self.skip_to(&[",", ")"]);
            }
            let detail = if owner.is_empty() { String::new() } else { format!(": {owner}") };
            self.enums.push(Arc::new(Symbol {
                name,
                kind: SymbolKind::Const,
                detail,
                ty: ty.clone(),
                params: Vec::new(),
                place,
                visibility: Visibility::Public,
                default: false,
                writable: false,
                overload: false,
            }));
            if !self.eat(",") {
                break;
            }
        }
        if self.at == start + 1 || !self.is(")") {
            self.skip_to(&[")", ";"]);
        }
        self.eat(")");
    }

    fn structure(&mut self) -> Struct {
        let word = self.tokens[self.at].text.to_ascii_lowercase();
        let kind = match word.as_str() {
            "interface" | "dispinterface" => StructKind::Interface,
            "record" | "object" | "type" => StructKind::Record,
            _ => StructKind::Class,
        };
        self.at += 1;
        let mut result = Struct {
            kind,
            ancestors: Vec::new(),
            members: Vec::new(),
            helper_for: None,
            forward: false,
        };
        while self.is_any(&["abstract", "sealed", "external"]) {
            self.at += 1;
        }
        let helper = self.is("helper") && (self.is_at(1, "for") || self.is_at(1, "("));
        self.at += usize::from(helper);
        if word != "record" && self.eat("(") {
            while !self.ended() && !self.is_any(SECTIONS) {
                result.ancestors.push(self.type_expr(""));
                self.skip_to(&[",", ")"]);
                if !self.eat(",") {
                    break;
                }
            }
            self.eat(")");
        }
        if helper && self.eat("for") {
            result.helper_for = Some(self.type_expr(""));
        }
        if self.is(";") {
            // TX = class; ou TX = class(TY);
            result.forward = result.ancestors.is_empty() && kind != StructKind::Record;
            return result;
        }
        self.members(&mut result);
        drop_forwards(&mut result.members);
        result
    }

    fn members(&mut self, result: &mut Struct) {
        let mut visibility = Visibility::Public;
        // Registro variante: `case x of 1: (a: Integer);`
        let mut variants: Vec<bool> = Vec::new(); // verdadeiro: espera um rótulo
        while let Some(token) = self.tokens.get(self.at) {
            let start = self.at;
            let first = result.members.len();
            let next_is_field = self.is_at(1, ":") || self.is_at(1, ",");
            if token.is("end") {
                self.at += 1;
                return;
            }
            if token.is_any(&["implementation", "initialization", "finalization", "begin", "uses"]) {
                return; // falta o end da classe
            }
            if token.is("strict") && !next_is_field {
                self.at += 1;
            } else if token.is("private") {
                visibility = Visibility::Private;
                self.at += 1;
            } else if token.is("protected") {
                visibility = Visibility::Protected;
                self.at += 1;
            } else if token.is_any(&["public", "published"]) && !next_is_field {
                visibility = Visibility::Public;
                self.at += 1;
            } else if token.is("case") {
                self.at += 1;
                if self.is_at(1, ":") {
                    self.fields(&mut result.members, SymbolKind::Var, visibility);
                }
                while !self.ended() && !self.is_any(&["of", "end", ";"]) {
                    self.at += 1;
                }
                self.eat("of");
                variants.push(true);
            } else if token.is(")") {
                variants.pop();
                if variants.last() == Some(&false) {
                    variants.pop();
                }
                self.at += 1;
            } else if variants.last() == Some(&true) {
                if token.is("(") {
                    variants.push(false);
                }
                self.at += 1;
                if !self.tokens[start].is_any(&["(", ";"]) {
                    self.skip_to(&["(", ";"]);
                }
            } else if token.is("[") {
                self.skip_to(&["]"]);
                self.eat("]");
            } else if token.is("class") || token.is("generic") {
                self.at += 1;
            } else if token.is_any(&["procedure", "function", "constructor", "destructor", "operator"])
            {
                if let Some(header) = self.header(true)
                    && header.class.is_none()
                {
                    result.members.push(Arc::new(Symbol { visibility, ..header.symbol }));
                }
            } else if token.is("property") {
                self.at += 1;
                self.property(result, visibility);
            } else if token.is("const") {
                self.at += 1;
                self.constants(&mut result.members);
            } else if token.is("type") {
                self.at += 1;
                self.types(&mut result.members);
            } else if token.is_any(&["var", "threadvar"]) {
                self.at += 1;
            } else if is_name(token) {
                self.fields(&mut result.members, SymbolKind::Var, visibility);
                self.skip_to(&[";", ")"]);
                self.eat(";");
            }
            if visibility != Visibility::Public {
                for member in &mut result.members[first..] {
                    Arc::make_mut(member).visibility = visibility;
                }
            }
            if self.at == start {
                self.at += 1;
            }
        }
    }

    fn property(&mut self, result: &mut Struct, visibility: Visibility) {
        let Some((name, place)) = self.name() else { return };
        let start = self.at;
        let params = self.params("[", "]");
        let mut ty = TypeExpr::None;
        if self.eat(":") {
            ty = self.type_expr("");
        }
        let detail = self.text(start, self.at);
        let specifiers = self.at;
        self.finish();
        let writable = self.tokens[specifiers..self.at].iter().any(|t| t.is("write"));
        let default = self.is("default") && self.is_at(1, ";");
        if default {
            self.at += 2;
        }
        while self.is_any(&["deprecated", "platform", "experimental", "unimplemented"]) {
            self.finish();
        }
        result.members.push(Arc::new(Symbol {
            name,
            kind: SymbolKind::Property,
            detail,
            ty,
            params,
            place,
            visibility,
            default,
            writable,
            overload: false,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::pascraft_lexer::read;
    use std::path::Path;

    fn unit(text: &str) -> Unit {
        parse(read(Path::new("u.pas"), text, &[], false, &mut |_, _| None)).0
    }

    fn list(symbols: &[Arc<Symbol>]) -> String {
        symbols.iter().map(|s| format!("{}{}", s.name, s.detail)).collect::<Vec<_>>().join(" | ")
    }

    fn members(unit: &Unit, name: &str) -> Vec<Arc<Symbol>> {
        let symbol = unit.symbols.iter().find(|s| s.name == name).expect(name);
        let TypeExpr::Struct(s) = &symbol.ty else { panic!("{:?}", symbol.ty) };
        s.members.clone()
    }

    #[test]
    fn lists_are_sorted() {
        assert!(RESERVED.is_sorted() && DIRECTIVES.is_sorted());
    }

    #[test]
    fn reads_a_unit() {
        let unit = unit(
            "unit U; interface uses Classes, A.B in 'x.pas'; type TCor = (Azul, Verde = 3); \
             TX = class; TX = class(TObject, IY) private FA: Integer; protected procedure P; virtual; \
             abstract; public constructor Create(AOwner: TX); function F(const A, B: string; \
             C: array of Byte = nil): TX; overload; property Items[I: Integer]: TX read G; default; \
             property Nome; end; TP = ^TX; TProc = procedure(X: Byte) of object; stdcall; \
             const Max = 10; S: string = 'a;b'; var X, Y: TX; procedure Solta(var A: TX); \
             implementation uses SysUtils; end.",
        );
        assert_eq!(unit.uses, ["Classes", "A.B"]);
        assert_eq!(unit.implementation_uses, ["SysUtils"]);
        let names: Vec<&str> = unit.symbols.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["TCor", "Azul", "Verde", "TX", "TP", "TProc", "Max", "S", "X", "Y", "Solta"]);
        let members = members(&unit, "TX");
        assert_eq!(
            list(&members),
            "FA: Integer | P | Create(AOwner: TX) | \
             F(const A, B: string; C: array of Byte = nil): TX | Items[I: Integer]: TX | Nome"
        );
        assert_eq!(members[0].visibility, Visibility::Private);
        assert_eq!(members[1].visibility, Visibility::Protected);
        assert!(members[4].default && members[4].params.len() == 1);
    }

    #[test]
    fn reads_variant_records() {
        let unit = unit(
            "unit U; interface type R = packed record A: Byte; case Tipo: Integer of 0: (B: Word); \
             1, 2: (C: record X: Byte; end; case Byte of 1: (D: Byte)); end; T = Byte; implementation end.",
        );
        assert_eq!(list(&members(&unit, "R")), "A: Byte | Tipo: Integer | B: Word | C | D: Byte");
        assert_eq!(unit.symbols.len(), 2);
    }

    #[test]
    fn reads_routines_and_survives_missing_end() {
        let unit = unit(
            "unit U; interface implementation procedure TX.A(P: Byte); var L: Word; \
             procedure Dentro; begin end; begin if x then begin \
             function TX.B: Word; begin case x of 1: ; end; end; \
             procedure TX.C; var Z: Byte; procedure TX.D; begin end; end.",
        );
        let names: Vec<_> = unit
            .routines
            .iter()
            .map(|r| (r.symbol.name.as_str(), list(&r.locals), r.parent))
            .collect();
        assert_eq!(names[0], ("A", "P: Byte | L: Word | Dentro".into(), None));
        assert_eq!(names[1], ("Dentro", String::new(), Some(0)));
        assert_eq!(names[2], ("B", "Result: Word".into(), None));
        assert_eq!(names[3], ("C", "Z: Byte".into(), None));
        assert_eq!(names[4].0, "D");
    }

    /// Qualquer pedaço de código termina, sem travar nem falhar.
    #[test]
    fn survives_any_cut() {
        let text = "unit U; interface type generic TA<T> = class(TB<T>) case a of 1: (x: array[1..2, \
                    TC] of ^Byte); property P[a: T]: T read F; default; end; E = (a = (1), b); \
                    function F(var x; const y: set of (c, d)): string[20]; implementation procedure \
                    TA.X; begin case try asm end; const R: record a: Byte; end = (a: 1); begin end.";
        for cut in 0..text.len() {
            unit(&text[..cut]);
            unit(&text[cut..]);
        }
    }
}
