//! Conexões que abrem junto com o formulário sem a senha estar guardada nele.
//! O formulário é lido antes do `OnCreate`, então o código não chega a tempo de informá-la.

/// Uma conexão que o programa vai abrir sem senha.
#[derive(Debug, Clone, PartialEq)]
pub struct MissingPassword {
    pub connection: String,
    /// O componente com a propriedade ligada: a conexão ou uma consulta dela.
    pub opener: String,
    /// `Connected` ou `Active`.
    pub property: &'static str,
    /// A linha do `opener`, a partir de 1.
    pub line: usize,
}

impl MissingPassword {
    pub fn text(&self) -> String {
        let Self { connection, opener, property, .. } = self;
        format!(
            "{opener} abre com o formulário, sem a senha de {connection}. Desligue {property} e \
             informe Password no código, ou guarde a senha em Conexão..."
        )
    }
}

#[derive(Default)]
struct Item<'a> {
    name: &'a str,
    class: &'a str,
    line: usize,
    props: Vec<(&'a str, &'a str)>,
}

impl Item<'_> {
    fn get(&self, name: &str) -> &str {
        self.props.iter().find(|(n, _)| *n == name).map_or("", |(_, value)| value)
    }

    fn needs_password(&self) -> bool {
        let server = match self.get("Database") {
            "dkPostgreSQL" | "dkMySQL" => true,
            // Sem servidor, o Firebird abre o arquivo direto e não confere a senha
            "dkFirebird" => !matches!(self.get("HostName"), "" | "''"),
            _ => false,
        };
        self.class == "TCDConnection" && server && matches!(self.get("Password"), "" | "''")
    }
}

/// As de um `.lfm`. Uma conexão de outro formulário não entra: ele pode já ter informado a senha.
pub fn missing_passwords(lfm: &str) -> Vec<MissingPassword> {
    if !lfm.contains("TCDConnection") {
        return Vec::new();
    }
    let mut done: Vec<Item> = Vec::new();
    let mut open: Vec<Item> = Vec::new();
    for (index, line) in lfm.lines().enumerate() {
        let line = line.trim();
        let (first, rest) = line.split_once(' ').unwrap_or((line, ""));
        if matches!(first, "object" | "inherited" | "inline") {
            let (name, class) = rest.split_once(':').unwrap_or(("", rest));
            let class = class.split_whitespace().next().unwrap_or_default();
            open.push(Item { name: name.trim(), class, line: index + 1, props: Vec::new() });
        } else if line == "item" {
            // Os itens de uma coleção também terminam em `end`
            open.push(Item::default());
        } else if matches!(line, "end" | "end>") {
            done.extend(open.pop());
        } else if let Some((name, value)) = line.split_once(" = ")
            && let Some(item) = open.last_mut()
        {
            item.props.push((name, value));
        }
    }
    let mut result = Vec::new();
    for connection in done.iter().filter(|c| c.needs_password()) {
        let mut add = |item: &Item, property| {
            result.push(MissingPassword {
                connection: connection.name.to_owned(),
                opener: item.name.to_owned(),
                property,
                line: item.line,
            });
        };
        if connection.get("Connected") == "True" {
            add(connection, "Connected");
        }
        for query in done.iter().filter(|q| ["TCDQuery", "TCDTable"].contains(&q.class) && q.get("Active") == "True") {
            if query.get("Connection").eq_ignore_ascii_case(connection.name) {
                add(query, "Active");
            }
        }
    }
    result
}

/// O depurador para no erro do servidor, antes de o componente o explicar.
pub fn explain_exception(text: String) -> String {
    if text.contains("fe_sendauth: no password") || text.contains("(using password: NO)") {
        return format!(
            "Falta a senha do banco: informe Password antes de abrir ou marque \
             \"Guardar a senha no formulário\". {text}"
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(connection: &str, active: bool) -> String {
        let active = if active { "    Active = True\n" } else { "" };
        format!(
            "object Form1: TForm1\n  object CDConnection1: TCDConnection\n{connection}  end\n  \
             object CDQuery1: TCDQuery\n    FieldDefs = <    \n      item\n        Name = 'id'\n      \
             end>\n{active}    SQL.Strings = (\n      'end'\n    )\n    Connection = CDConnection1\n  end\nend\n"
        )
    }

    #[test]
    fn finds_who_opens_without_a_password() {
        let server = "    Database = dkPostgreSQL\n    HostName = 'servidor'\n";
        let found = |connection: &str, active| {
            let list = missing_passwords(&form(connection, active));
            list.into_iter().map(|m| (m.opener, m.property, m.line)).collect::<Vec<_>>()
        };
        assert_eq!(found(server, false), []);
        assert_eq!(found(server, true), [("CDQuery1".to_owned(), "Active", 6)]);
        let connected = format!("{server}    Connected = True\n");
        assert_eq!(found(&connected, false), [("CDConnection1".to_owned(), "Connected", 2)]);
        assert_eq!(found(&connected, true).len(), 2);
        assert_eq!(found(&format!("{connected}    Password = 'a'\n"), true), []);
        // O SQLite não tem senha, e o Firebird sem servidor não a confere
        assert_eq!(found("    Connected = True\n", true), []);
        assert_eq!(found("    Database = dkFirebird\n    Connected = True\n", true), []);
    }

    #[test]
    fn explains_the_server_error() {
        let text = "EDatabaseError: fe_sendauth: no password supplied";
        assert!(explain_exception(text.into()).starts_with("Falta a senha do banco"));
        assert_eq!(explain_exception("EConvertError: x".into()), "EConvertError: x");
    }
}
