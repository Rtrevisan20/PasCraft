//! Model: o que muda no código quando um componente muda de nome, além do campo dele.

use std::ops::Range;
use std::path::Path;

use super::pascraft_lexer::read;
use super::pascraft_lfm::links;
use super::pascraft_parser::{Routine, parse};
use super::pascraft_unit_sync::{apply, code_tokens, mentions};

/// Os métodos que têm o nome do componente e do evento, como `Button1Click`, e o nome novo deles.
/// Ficam de fora os que não são desta classe e os que trocariam por um nome que o código já usa.
pub fn method_renames(source: &str, lfm: &str, class: &str, old: &str, new: &str) -> Vec<(String, String)> {
    let tokens = code_tokens(source);
    let mut result: Vec<(String, String)> = Vec::new();
    for (prop, method) in links(lfm) {
        let Some(event) = prop.strip_prefix("On") else { continue };
        let usual = method.get(..old.len()).is_some_and(|start| start.eq_ignore_ascii_case(old))
            && method[old.len()..].eq_ignore_ascii_case(event);
        if !usual || result.iter().any(|(other, _)| other.eq_ignore_ascii_case(method)) {
            continue;
        }
        let ours = tokens.windows(3).any(|w| w[0].is(class) && w[1].text == "." && w[2].is(method));
        let renamed = format!("{new}{}", &method[old.len()..]);
        if ours && !mentions(source, &renamed) {
            result.push((method.to_owned(), renamed));
        }
    }
    result
}

/// Os eventos que passaram de um método para outro com esta troca de nome, nos dois sentidos:
/// desfazer no formulário também passa por aqui.
pub fn renamed_links(before: &str, after: &str, old: &str, new: &str) -> Vec<(String, String)> {
    let (before, after) = (links(before), links(after));
    let mut result: Vec<(String, String)> = Vec::new();
    if before.len() != after.len() {
        return result;
    }
    for ((prop, from), (other, to)) in before.into_iter().zip(after) {
        let rest = |method: &str, name: &str| {
            let start = method.get(..name.len()).filter(|start| start.eq_ignore_ascii_case(name));
            start.map(|_| method[name.len()..].to_lowercase())
        };
        let same = rest(from, old).is_some_and(|event| rest(to, new) == Some(event));
        if prop == other && from != to && same && !result.iter().any(|(f, _)| f == from) {
            result.push((from.to_owned(), to.to_owned()));
        }
    }
    result
}

/// Troca nomes que são do formulário onde o código fala dele: nos métodos da classe, e em qualquer
/// lugar depois de `Self.`, `Form1.` ou `TForm1.`. Um nome igual em outra classe, ou de uma
/// variável local, é outra coisa.
pub fn rename_members(source: &str, form: &str, class: &str, names: &[(String, String)]) -> String {
    let (unit, _) = parse(read(Path::new(""), source, &[], false, &mut |_, _| None));
    let lines: Vec<usize> = std::iter::once(0).chain(source.match_indices('\n').map(|(at, _)| at + 1)).collect();
    // A rotina de dentro, se há uma dentro da outra
    let routine = |at: usize| -> Option<&Routine> {
        let line = lines.partition_point(|start| *start <= at) - 1;
        let here = (0, line, at - lines[line]);
        let place = |p: super::pascraft_lexer::Place| (p.file, p.line, p.byte);
        unit.routines.iter().filter(|r| place(r.start) <= here && here < place(r.end)).max_by_key(|r| place(r.start))
    };
    let inside = |at: usize, name: &str| {
        let mut next = routine(at);
        while let Some(routine) = next {
            if routine.locals.iter().any(|local| local.name.eq_ignore_ascii_case(name)) {
                return false;
            }
            if let Some(owner) = &routine.class {
                return owner.eq_ignore_ascii_case(class);
            }
            next = routine.parent.and_then(|parent| unit.routines.get(parent));
        }
        false
    };
    let tokens = code_tokens(source);
    let declared = |index: usize| {
        let header = tokens[..index].windows(3).rposition(|w| w[1].text == "=" && w[2].is("class"));
        header.is_some_and(|at| tokens[at].is(class))
            && tokens[index - 1..index].iter().any(|t| t.is("procedure") || t.is("function"))
            && !tokens[..index].iter().any(|t| t.is("implementation"))
    };
    let mut changes: Vec<(Range<usize>, String)> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let Some((_, new)) = names.iter().find(|(old, _)| token.is(old)) else { continue };
        let ours = if index > 0 && tokens[index - 1].text == "." {
            let owner = index.checked_sub(2).map(|at| &tokens[at]);
            let free = index < 3 || tokens[index - 3].text != "." || index > 3 && tokens[index - 4].is(&unit.name);
            owner.is_some_and(|t| {
                free && (t.is(form) || t.is(class) || t.is("Self") && inside(token.range.start, ""))
            })
        } else {
            declared(index) || inside(token.range.start, token.text)
        };
        if ours {
            changes.push((token.range.clone(), new.clone()));
        }
    }
    apply(source, changes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LFM: &str = "object Form1: TForm1\n  object Button1: TButton\n    OnClick = Button1Click\n    OnEnter = Entrar\n  end\n  \
                       object Button10: TButton\n    OnClick = Button10Click\n  end\n  object B: TButton\n    OnClick = Button1Click\n  end\nend\n";

    const UNIT: &str = "unit U;
interface
type
  TForm1 = class(TForm)
    btn1: TButton;
    procedure Button1Click(Sender: TObject);
    procedure Outro(Button1: TButton);
  end;
  TOutra = class
    Button1: TButton;
    procedure Button1Click(Sender: TObject);
  end;
var
  Form1: TForm1;
implementation
procedure TForm1.Button1Click(Sender: TObject);
  procedure Dentro;
  begin
    button1.Hide;
  end;
begin
  // Button1 fica
  Button1.Caption := 'Button1';
  Self.Button1.Tag := Outra.Button1.Tag;
  Button1Click(nil);
  Button1.OnClick := @Button1Click;
end;
procedure TForm1.Outro(Button1: TButton);
begin
  Button1.Hide;
  Self.Button1.Hide;
end;
procedure TOutra.Button1Click(Sender: TObject);
begin
  Button1.Hide;
  Form1.Button1.Hide;
end;
procedure Solta;
begin
  Form1.Button1Click(nil);
  Button1.Hide;
end;
end.
";

    #[test]
    fn renames_only_what_is_of_the_form() {
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        let methods = method_renames(UNIT, LFM, "TForm1", "Button1", "btn1");
        assert_eq!(methods, [pair("Button1Click", "btn1Click")]);
        let names = [methods, vec![pair("Button1", "btn1")]].concat();
        let text = rename_members(UNIT, "Form1", "TForm1", &names);
        let outra = UNIT.find("  TOutra").unwrap();
        let expected = UNIT[..outra].replace("Button1Click", "btn1Click")
            + &UNIT[outra..]
                .replace("TForm1.Button1Click", "TForm1.btn1Click")
                .replace("    button1.Hide", "    btn1.Hide")
                .replace("  Button1.Caption", "  btn1.Caption")
                .replace("Self.Button1", "Self.btn1")
                .replace("  Button1Click(nil)", "  btn1Click(nil)")
                .replace("  Button1.OnClick := @Button1Click", "  btn1.OnClick := @btn1Click")
                .replace(" Form1.Button1", " Form1.btn1");
        assert_eq!(text, expected);
    }

    #[test]
    fn keeps_names_that_would_clash() {
        let source = UNIT.replace("Outro", "btn1Click");
        assert_eq!(method_renames(&source, LFM, "TForm1", "Button1", "btn1"), []);
        assert_eq!(method_renames(UNIT, LFM, "TForm9", "Button1", "btn1"), [], "de outro formulário");
    }

    #[test]
    fn undo_goes_through_the_same_way() {
        let after = LFM.replace("Button1Click", "btn1Click").replace("object Button1:", "object btn1:");
        let back = renamed_links(&after, LFM, "btn1", "Button1");
        assert_eq!(back, [("btn1Click".to_owned(), "Button1Click".to_owned())]);
        assert_eq!(renamed_links(LFM, LFM, "Button1", "btn1"), []);
    }
}
