//! Model: os Linux onde a IDE executa os programas.

use serde::{Deserialize, Serialize};

/// Um computador com Linux, pelo SSH. A senha não é guardada: a entrada é com uma chave.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LinuxTarget {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    /// Vazio: a chave do PasCraft, e as que o SSH já usa.
    pub key: String,
    /// Onde os programas ficam lá. Sem barra no começo, é dentro da pasta da pessoa.
    pub folder: String,
}

impl Default for LinuxTarget {
    fn default() -> Self {
        Self {
            name: String::new(),
            host: String::new(),
            port: 22,
            user: String::new(),
            key: String::new(),
            folder: "pascraft".into(),
        }
    }
}

impl LinuxTarget {
    /// O que falta, ou o que o SSH entenderia de outro jeito.
    pub fn check(&self) -> Result<(), String> {
        let plain = |text: &str| {
            !text.starts_with('-') && text.chars().all(|c| !c.is_whitespace() && !c.is_control() && c != '@')
        };
        if self.host.is_empty() || self.user.is_empty() {
            return Err("Preencha o endereço e o usuário.".into());
        }
        if !plain(&self.host) || !plain(&self.user) {
            return Err("O endereço e o usuário não podem ter espaços, @, nem começar com um traço.".into());
        }
        if self.port == 0 {
            return Err("A porta vai de 1 a 65535. A do SSH costuma ser a 22.".into());
        }
        if self.folder.trim().is_empty() || self.folder.starts_with(['-', '~']) || self.folder.contains(['\n', '\0']) {
            return Err("Informe a pasta de destino, como pascraft ou /home/maria/programas.".into());
        }
        Ok(())
    }

    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() { &self.host } else { &self.name }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LinuxOptions {
    pub targets: Vec<LinuxTarget>,
    /// A posição do perfil em uso. Nenhum: o WSL.
    pub current: Option<usize>,
}

impl LinuxOptions {
    pub fn current(&self) -> Option<&LinuxTarget> {
        self.targets.get(self.current?)
    }

    pub fn remove(&mut self, index: usize) {
        self.targets.remove(index);
        self.current = match self.current {
            Some(current) if current == index => None,
            Some(current) if current > index => Some(current - 1),
            current => current,
        };
    }
}

/// Um texto como um argumento só para o sh, seja o que for que ele tenha.
pub fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Como o WSL vê um arquivo do Windows: `D:\pasta` é `/mnt/d/pasta`.
pub fn wsl_path(path: &str) -> Option<String> {
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let (drive, rest) = path.split_once(":\\")?;
    let letter = drive.chars().next().filter(|c| drive.len() == 1 && c.is_ascii_alphabetic())?;
    Some(format!("/mnt/{}/{}", letter.to_ascii_lowercase(), rest.replace('\\', "/")))
}

/// Os bancos, pela biblioteca que cada um pede, e o pacote dela no Debian e no Ubuntu.
const DATABASES: [(&str, &str, &str); 4] = [
    ("libsqlite3.so.0", "SQLite", "libsqlite3-0"),
    ("libpq.so.5", "PostgreSQL", "libpq5"),
    ("libmariadb.so.3", "MySQL e MariaDB", "libmariadb3"),
    ("libfbclient.so.2", "Firebird", "libfbclient2"),
];

/// Diz o que há no Linux, com as bibliotecas que o programa pode pedir.
pub const PROBE: &str = "echo maquina=$(uname -m); [ -r /etc/os-release ] && . /etc/os-release; \
    echo sistema=$PRETTY_NAME; echo tela=$DISPLAY; \
    (/sbin/ldconfig -p || ldconfig -p) 2>/dev/null | grep -E 'sqlite3|libpq|mariadb|fbclient' | sed 's/^/lib=/'; \
    echo fim=ok";

/// Põe em palavras a resposta ao `PROBE`.
pub fn describe(answer: &str) -> Option<String> {
    let value = |key: &str| {
        answer.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('=')).unwrap_or_default().trim()
    };
    if value("fim") != "ok" {
        return None;
    }
    let machine = value("maquina");
    let bits = match machine {
        "x86_64" => "64 bits, e também executa os de 32",
        "i386" | "i486" | "i586" | "i686" => "32 bits: compile para Linux 32 bits",
        other => return Some(format!("Conectou, mas o processador é {other}, e a IDE só compila para x86.")),
    };
    let system = match value("sistema") {
        "" => "Linux",
        name => name,
    };
    let screen = match value("tela") {
        "" => "Nenhuma área de trabalho aberta com este usuário: só programas de console".to_owned(),
        name => format!("Área de trabalho aberta ({name})"),
    };
    let has = |lib: &str| answer.lines().any(|l| l.trim().strip_prefix("lib=").is_some_and(|l| l.trim().starts_with(lib)));
    let list = |wanted: bool, text: fn(&(&str, &str, &str)) -> String| {
        DATABASES.iter().filter(|(lib, ..)| has(lib) == wanted).map(text).collect::<Vec<_>>().join(", ")
    };
    let found = list(true, |(_, name, _)| (*name).to_owned());
    let missing = list(false, |(_, name, package)| format!("{name} ({package})"));
    let mut text = format!("Conectou: {system}, {bits}.\n{screen}.");
    if !found.is_empty() {
        text += &format!("\nBancos prontos: {found}.");
    }
    if !missing.is_empty() {
        text += &format!("\nSem a biblioteca de: {missing}. Instale só as que o seu programa usa.");
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_escapes_the_quotes() {
        assert_eq!(quote("meu projeto"), "'meu projeto'");
        assert_eq!(quote("a'; rm x; '"), r"'a'\''; rm x; '\'''");
    }

    #[test]
    fn a_windows_path_in_wsl() {
        assert_eq!(wsl_path(r"D:\meus projetos\a").as_deref(), Some("/mnt/d/meus projetos/a"));
        assert_eq!(wsl_path(r"\\?\C:\a").as_deref(), Some("/mnt/c/a"));
        assert_eq!(wsl_path(r"\\servidor\pasta"), None);
    }

    #[test]
    fn refuses_what_ssh_would_read_as_an_option() {
        let good = LinuxTarget { host: "10.0.0.5".into(), user: "maria".into(), ..Default::default() };
        assert_eq!(good.check(), Ok(()));
        for host in ["", "-oProxyCommand=x", "a b", "x@y"] {
            assert!(LinuxTarget { host: host.into(), ..good.clone() }.check().is_err(), "{host}");
        }
        assert!(LinuxTarget { user: "-l".into(), ..good.clone() }.check().is_err());
        assert!(LinuxTarget { port: 0, ..good.clone() }.check().is_err());
        assert!(LinuxTarget { folder: "~/x".into(), ..good }.check().is_err());
    }

    #[test]
    fn removing_keeps_the_one_in_use() {
        let target = |name: &str| LinuxTarget { name: name.into(), ..Default::default() };
        let mut options = LinuxOptions { targets: vec![target("a"), target("b"), target("c")], current: Some(1) };
        options.remove(0);
        assert_eq!(options.current().unwrap().name, "b");
        options.remove(0);
        assert_eq!(options.current(), None);
    }

    #[test]
    fn says_what_there_is() {
        let answer = "maquina=x86_64\nsistema=Ubuntu 24.04\ntela=:0\nlib=\tlibpq.so.5 (libc6,x86-64) => /x\nfim=ok\n";
        let text = describe(answer).unwrap();
        assert!(text.contains("Ubuntu 24.04, 64 bits") && text.contains("(:0)"), "{text}");
        assert!(text.contains("Bancos prontos: PostgreSQL.") && text.contains("SQLite (libsqlite3-0)"), "{text}");
        assert!(describe("maquina=x86_64").is_none(), "a resposta veio pela metade");
        assert!(describe("maquina=aarch64\nfim=ok").unwrap().contains("só compila para x86"));
    }
}
