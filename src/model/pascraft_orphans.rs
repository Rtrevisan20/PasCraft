//! Model: os campos do formulário que nenhum componente preenche. O FPC não lê o .lfm: para ele o
//! campo existe, e o programa só falha ao usá-lo.

use super::pascraft_lfm::form_name;
use super::pascraft_unit_sync::{Token, code_tokens, form_fields};

#[derive(Debug, Clone, PartialEq)]
pub struct Orphan {
    pub name: String,
    /// Onde o campo está no código.
    pub at: usize,
    /// O único componente do mesmo tipo que não tem campo: quase sempre é ele, com outro nome.
    pub component: Option<String>,
    /// O código usa o campo, e nada o preenche.
    pub fails: bool,
}

const TEXT: &str = " não está no formulário: fica nil e dá access violation ao ser usado.";
const OTHER: &str = " Lá existe ";

impl Orphan {
    pub fn text(&self) -> String {
        let other = self.component.as_ref().map(|c| format!("{OTHER}{c}, do mesmo tipo.")).unwrap_or_default();
        format!("{}{TEXT}{other}", self.name)
    }
}

/// O campo e o componente de uma mensagem feita aqui.
pub fn named_in(text: &str) -> Option<(&str, &str)> {
    let (name, rest) = text.split_once(TEXT)?;
    Some((name, rest.strip_prefix(OTHER)?.split_once(',')?.0))
}

struct Item<'a> {
    name: &'a str,
    class: &'a str,
    /// O campo dele é desta classe, e não da de cima nem da de um frame.
    own: bool,
}

/// Os componentes do .lfm, menos o próprio formulário.
fn items(lfm: &str) -> Vec<Item<'_>> {
    let (mut result, mut open) = (Vec::new(), Vec::new());
    for line in lfm.lines().map(str::trim) {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "object" | "inherited" | "inline" => {
                if let Some((name, class)) = rest.split_once(':').filter(|_| !open.is_empty()) {
                    let class = class.split_whitespace().next().unwrap_or("");
                    let own = word != "inherited" && !open.contains(&"inline");
                    result.push(Item { name: name.trim(), class, own });
                }
                open.push(word);
            }
            "item" if rest.is_empty() => open.push(word),
            "end" | "end>" => drop(open.pop()),
            _ => {}
        }
    }
    result
}

/// Este .lfm tem um componente com este nome.
pub fn has_component(lfm: &str, name: &str) -> bool {
    items(lfm).iter().any(|item| item.name.eq_ignore_ascii_case(name))
}

fn is(tokens: &[Token], at: Option<usize>, words: &[&str]) -> bool {
    at.and_then(|at| tokens.get(at)).is_some_and(|t| words.contains(&t.text))
}

/// Este código dá um valor ao campo.
pub fn assigns(source: &str, name: &str) -> bool {
    assigned(&code_tokens(source), name)
}

fn assigned(tokens: &[Token], name: &str) -> bool {
    (0..tokens.len()).any(|at| {
        let joined = is(tokens, Some(at + 1), &[":="]);
        let apart = is(tokens, Some(at + 1), &[":"]) && is(tokens, Some(at + 2), &["="]);
        tokens[at].is(name) && (joined || apart)
    })
}

/// `filled`: outro arquivo do projeto preenche este campo.
pub fn orphans(source: &str, lfm: &str, filled: impl Fn(&str) -> bool) -> Vec<Orphan> {
    let Some((_, class)) = form_name(lfm) else { return Vec::new() };
    let tokens = code_tokens(source);
    let fields = form_fields(source, class);
    let items = items(lfm);
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let mut found: Vec<(String, String, usize)> =
        fields.iter().filter(|(name, ..)| !items.iter().any(|i| same(i.name, name))).cloned().collect();
    found.retain(|(name, ..)| !assigned(&tokens, name) && !filled(name));
    let alone = |class: &str| {
        let mut free = items.iter().filter(|i| {
            i.own && same(i.class, class) && !fields.iter().any(|(name, ..)| same(name, i.name))
        });
        let one = free.next().filter(|_| free.next().is_none())?;
        (found.iter().filter(|(_, other, _)| same(other, class)).count() == 1).then(|| one.name.to_owned())
    };
    let orphan = |(name, class, at): &(String, String, usize)| {
        let component = alone(class);
        let uses = (0..tokens.len()).filter(|i| tokens[*i].is(name) && tokens[*i].range.start != *at);
        let uses: Vec<usize> = uses.collect();
        // Passado sozinho a uma rotina, um parâmetro var pode preencher o campo
        let given = uses.iter().any(|i| {
            is(&tokens, i.checked_sub(1), &["(", ",", "@"]) && is(&tokens, Some(i + 1), &[")", ","])
        });
        let fails = !uses.is_empty() && (component.is_some() || !given);
        Orphan { name: name.clone(), at: *at, component, fails }
    };
    found.iter().map(orphan).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LFM: &str = "object Form1: TForm1\n  Caption = 'object X: TEdit'\n  object Edit1: TEdit\n    Text = 'a'\n  end\n  \
                       object Lista: TListView\n    Columns = <\n      item\n        Caption = 'a'\n      end\n      item\n      end>\n  end\n  \
                       inline Frame1: TFrame1\n    object Dentro: TMemo\n    end\n  end\n  object Button1: TButton\n  end\nend\n";

    fn check(fields: &str, body: &str) -> Vec<(String, Option<String>, bool)> {
        let source = format!(
            "unit U;\ninterface\ntype\n  TForm1 = class(TForm)\n    Button1: TButton;\n    Lista: TListView;\n    Frame1: TFrame1;\n    {fields}\n  \
             private\n    FX: TEdit;\n  end;\nimplementation\nprocedure TForm1.A;\nbegin\n  {body}\nend;\nend."
        );
        let found = orphans(&source, LFM, |name| name == "Fora");
        found.iter().for_each(|o| assert!(source[o.at..].starts_with(&o.name)));
        found.into_iter().map(|o| (o.name, o.component, o.fails)).collect()
    }

    #[test]
    fn finds_the_field_that_nobody_fills() {
        let one = |name: &str, component: Option<&str>, fails| vec![(name.to_owned(), component.map(str::to_owned), fails)];
        assert_eq!(check("Edit1: TEdit;", "Edit1.Text := '';"), []);
        assert_eq!(check("edit1: TEdit;", ""), [], "maiúsculas não importam");
        assert_eq!(check("edt1: TEdit;", "ShowMessage(edt1.Text);"), one("edt1", Some("Edit1"), true));
        assert_eq!(check("edt1: TEdit;", ""), one("edt1", Some("Edit1"), false), "ninguém usa");
        assert_eq!(check("Edit1: TEdit; Memo1: TMemo;", "Memo1.Clear;"), one("Memo1", None, true), "o do frame é do frame");
        // Criado por código, por outra rotina ou por outro arquivo
        assert_eq!(check("edt1: TEdit;", "edt1 := TEdit.Create(Self);"), []);
        assert_eq!(check("Edit1, Novo: TEdit;", "Cria(TEdit, Novo); Novo.Clear;"), one("Novo", None, false));
        assert_eq!(check("Edit1, Fora: TEdit;", "Fora.Clear;"), []);
        // Dois candidatos: não dá para saber qual é
        let two = check("edt1, edt2: TEdit;", "edt1.Clear; edt2.Clear;");
        assert!(two.iter().all(|(_, component, fails)| component.is_none() && *fails) && two.len() == 2, "{two:?}");
    }

    #[test]
    fn the_message_says_which_ones() {
        let orphan = Orphan { name: "edt1".into(), at: 0, component: Some("Edit1".into()), fails: true };
        assert_eq!(named_in(&orphan.text()), Some(("edt1", "Edit1")));
        assert_eq!(named_in(&Orphan { component: None, ..orphan }.text()), None);
        assert_eq!(named_in("Error: Syntax error"), None);
    }
}
