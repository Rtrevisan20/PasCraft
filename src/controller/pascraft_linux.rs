//! Controller: fala com o Linux em que os programas são executados, pelo WSL ou pelo SSH.
//!
//! Nada nosso é instalado lá: bastam o servidor SSH e um sh. Os comandos não usam aspas duplas nem
//! barras invertidas, que o Windows, o wsl.exe e o ssh.exe entendem cada um de um jeito.

use std::fs::File;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;

use super::pascraft_build::CREATE_NEW_CONSOLE;
use super::pascraft_designer::Wake;
use super::pascraft_host_build::CREATE_NO_WINDOW;
use crate::model::pascraft_linux_targets::{LinuxOptions, LinuxTarget, PROBE, describe, quote, wsl_path};

/// Quem entra pelo SSH não recebe a tela: pega a da área de trabalho que a pessoa abriu lá.
const SESSION: &str = "if [ -z $DISPLAY ]; then for e in /proc/[0-9]*/environ; do [ -O $e ] && [ -r $e ] || continue; \
    v=$(tr '\\000' '\\012' < $e 2>/dev/null | grep -E '^(DISPLAY|XAUTHORITY|XDG_RUNTIME_DIR|LANG)=[^ ]*$'); \
    case $v in *DISPLAY=:*) export $v; break;; esac; done; fi; ";
const KEY: &str = "pascraft_ed25519";

/// O processo em andamento, que a pessoa pode interromper a qualquer momento.
#[derive(Default)]
pub struct Running {
    pub child: Option<Child>,
    /// A janela de console, quando ela é um processo à parte.
    pub terminal: Option<Child>,
    pub closed: bool,
}

impl Running {
    pub fn stop(&mut self) {
        self.closed = true;
        for mut child in [self.child.take(), self.terminal.take()].into_iter().flatten() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[derive(Debug, Clone)]
pub enum Linux {
    Wsl,
    Ssh(LinuxTarget),
}

/// O que há em `System32`, antes de um de mesmo nome que outro programa tenha posto no PATH.
fn ssh_tool(name: &str) -> PathBuf {
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()));
    let file = system.join("System32").join("OpenSSH").join(name);
    if file.is_file() { file } else { name.into() }
}

/// A chave que o "Preparar o acesso" cria.
fn own_key() -> PathBuf {
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".ssh").join(KEY)
}

fn failed(what: &str) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("Não foi possível abrir o {what}: {e}")
}

fn ssh(target: &LinuxTarget) -> Command {
    let mut command = Command::new(ssh_tool("ssh.exe"));
    command.args(["-C", "-o", "ConnectTimeout=10", "-o", "ServerAliveInterval=15"]);
    // Aceita um computador novo. Se a identidade de um conhecido mudar, o SSH recusa
    command.args(["-o", "StrictHostKeyChecking=accept-new"]);
    let key = if target.key.trim().is_empty() { own_key() } else { target.key.trim().into() };
    if key.is_file() {
        command.arg("-i").arg(key);
    }
    command.arg("-p").arg(target.port.to_string()).arg("-l").arg(&target.user);
    command
}

impl Linux {
    pub fn new(options: &LinuxOptions) -> Self {
        options.current().map_or(Self::Wsl, |target| Self::Ssh(target.clone()))
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Wsl => "WSL",
            Self::Ssh(target) => target.title(),
        }
    }

    /// Um comando do sh. `terminal`: em uma janela de console, onde a pessoa pode escrever.
    pub fn command(&self, script: &str, terminal: bool) -> Result<Command, String> {
        let mut command = match self {
            Self::Wsl => {
                let mut command = Command::new("wsl.exe");
                command.args(["--exec", "sh", "-c", script]);
                command
            }
            Self::Ssh(target) => {
                target.check()?;
                let mut command = ssh(target);
                // Sem o terminal não há onde digitar: melhor falhar do que esperar para sempre
                command.args(["-o", "BatchMode=yes", if terminal { "-t" } else { "-T" }, "--", &target.host]);
                // O shell da pessoa pode não ser um sh
                command.arg(format!("exec sh -c {}", quote(&format!("{SESSION}{script}"))));
                command
            }
        };
        command.creation_flags(if terminal { CREATE_NEW_CONSOLE } else { CREATE_NO_WINDOW });
        Ok(command)
    }

    /// A pasta do programa no Linux. No WSL é a mesma do Windows.
    pub fn folder(&self, program: &Path) -> Result<String, String> {
        match self {
            Self::Wsl => {
                let folder = program.parent().unwrap_or(Path::new("")).to_string_lossy();
                wsl_path(&folder).ok_or_else(|| format!("O WSL não alcança a pasta {folder}."))
            }
            Self::Ssh(target) => {
                let name = program.file_name().unwrap_or_default().to_string_lossy();
                Ok(format!("{}/{name}", target.folder.trim().trim_end_matches('/')))
            }
        }
    }

    /// Põe o arquivo em `folder`, pronto para executar. No WSL ele já está lá.
    pub fn send(&self, file: &Path, folder: &str, running: &Mutex<Running>) -> Result<(), String> {
        if matches!(self, Self::Wsl) {
            return Ok(());
        }
        let name = quote(&file.file_name().unwrap_or_default().to_string_lossy());
        let size = std::fs::metadata(file).map_err(|e| format!("{}: {e}", file.display()))?.len();
        // Troca de uma vez: o Linux não deixa escrever em um programa aberto, e um envio que parou no
        // meio não pode ficar no lugar do bom
        let script = format!(
            "umask 077; mkdir -p {0} && cd {0} && cat > {name}.novo && [ $(wc -c < {name}.novo) -eq {size} ] \
             && chmod 755 {name}.novo && mv -f {name}.novo {name}",
            quote(folder)
        );
        let input = File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut command = self.command(&script, false)?;
        command.stdin(input).stdout(Stdio::null()).stderr(Stdio::piped());
        let (code, text) = finish(command, running)?;
        match code {
            0 => Ok(()),
            255 => Err(explain_ssh(&text, self.title())),
            _ => Err(format!("O {} não recebeu o programa: {}", self.title(), text.trim())),
        }
    }

    /// Onde fica o nosso depurador. Cada versão dele tem a sua pasta.
    pub fn helper_folder(&self, helper: &Path) -> Result<String, String> {
        match self {
            Self::Wsl => self.folder(helper),
            Self::Ssh(target) => {
                let version = helper.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
                Ok(format!("{}/.depurador/{version}", target.folder.trim().trim_end_matches('/')))
            }
        }
    }

    /// Manda o arquivo só na primeira vez.
    pub fn send_once(&self, file: &Path, folder: &str, running: &Mutex<Running>) -> Result<(), String> {
        if matches!(self, Self::Wsl) {
            return Ok(());
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let mut command = self.command(&format!("[ -x {} ]", quote(&format!("{folder}/{name}"))), false)?;
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        match finish(command, running)? {
            (0, _) => Ok(()),
            (255, text) => Err(explain_ssh(&text, self.title())),
            _ => self.send(file, folder, running),
        }
    }

    /// Confere a conexão e diz o que há lá.
    fn probe(&self) -> Result<String, String> {
        let mut command = self.command(PROBE, false)?;
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let output = command.output().map_err(failed(self.title()))?;
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace('\0', "");
        describe(&text(&output.stdout)).ok_or_else(|| explain_ssh(&text(&output.stderr), self.title()))
    }
}

/// Espera um comando acabar, deixando que a pessoa o interrompa. Devolve o código e os erros.
fn finish(mut command: Command, running: &Mutex<Running>) -> Result<(i32, String), String> {
    let errors = {
        let mut running = running.lock().map_err(|e| e.to_string())?;
        if running.closed {
            return Err(STOPPED.into());
        }
        let mut child = command.spawn().map_err(failed("SSH"))?;
        let errors = child.stderr.take();
        running.child = Some(child);
        errors
    };
    // Acaba quando o processo acaba, e não prende o cadeado que o interrompe
    let text = errors.and_then(|pipe| std::io::read_to_string(pipe).ok()).unwrap_or_default();
    let child = running.lock().map_err(|e| e.to_string())?.child.take();
    let status = child.ok_or(STOPPED)?.wait().map_err(|e| e.to_string())?;
    Ok((status.code().unwrap_or(-1), text))
}

pub const STOPPED: &str = "Interrompido.";

/// O que o SSH disse, em palavras de quem só quer entrar.
pub fn explain_ssh(text: &str, title: &str) -> String {
    let has = |part: &str| text.contains(part);
    let hint = if has("REMOTE HOST IDENTIFICATION HAS CHANGED") || has("Host key verification failed") {
        "a identidade deste computador mudou desde a última vez. Se você o reinstalou, apague a linha dele em \
         .ssh\\known_hosts, na sua pasta do Windows. Se não, desconfie"
    } else if has("Permission denied") {
        "ele não aceitou a chave. Use o Preparar o acesso"
    } else if has("timed out") {
        "ele não respondeu. Confira o endereço, a rede e o firewall"
    } else if has("refused") {
        "ele respondeu, mas sem o servidor SSH nesta porta. No Ubuntu: sudo apt install openssh-server"
    } else if has("Could not resolve") {
        "o endereço não foi encontrado"
    } else {
        ""
    };
    let said = text.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("sem resposta");
    match hint {
        "" => format!("Não foi possível entrar em {title}: {said}"),
        hint => format!("Não foi possível entrar em {title}: {hint}. O SSH respondeu: {said}"),
    }
}

/// O teste de uma conexão, sem parar a janela.
pub struct Probe {
    pub target: Option<LinuxTarget>,
    answer: Receiver<Result<String, String>>,
}

impl Probe {
    /// `None` testa o WSL.
    pub fn start(target: Option<LinuxTarget>, wake: Wake) -> Self {
        let linux = target.clone().map_or(Linux::Wsl, Linux::Ssh);
        let (sender, answer) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(linux.probe());
            wake();
        });
        Self { target, answer }
    }

    pub fn poll(&self) -> Option<Result<String, String>> {
        self.answer.try_recv().ok()
    }
}

/// Cria a chave do PasCraft, se faltar, e abre um console que a põe no Linux. É nele que a pessoa
/// digita a senha, uma vez: a IDE não a vê.
pub fn prepare(target: &LinuxTarget) -> Result<Arc<Mutex<Running>>, String> {
    target.check()?;
    let key = if target.key.trim().is_empty() { own_key() } else { target.key.trim().into() };
    let public = PathBuf::from(format!("{}.pub", key.display()));
    if !key.is_file() {
        if !target.key.trim().is_empty() {
            return Err(format!("A chave {} não existe.", key.display()));
        }
        std::fs::create_dir_all(key.parent().unwrap_or(Path::new(""))).map_err(|e| e.to_string())?;
        let made = Command::new(ssh_tool("ssh-keygen.exe"))
            .args(["-q", "-t", "ed25519", "-N", "", "-C", "PasCraft", "-f"])
            .arg(&key)
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(failed("ssh-keygen"))?;
        if !made.status.success() {
            return Err(format!("A chave não foi criada: {}", String::from_utf8_lossy(&made.stderr).trim()));
        }
    }
    let line = std::fs::read_to_string(&public).map_err(|e| format!("{}: {e}", public.display()))?;
    let line = quote(line.trim());
    let script = format!(
        "umask 077; mkdir -p ~/.ssh && touch ~/.ssh/authorized_keys && \
         {{ grep -qxF {line} ~/.ssh/authorized_keys || echo {line} >> ~/.ssh/authorized_keys; }} && \
         echo && echo 'Pronto. Use o Testar a conexao na IDE. Pressione Enter para fechar.' && read x"
    );
    let child = ssh(target)
        .args(["-t", "--", &target.host])
        .arg(format!("exec sh -c {}", quote(&script)))
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map_err(failed("SSH"))?;
    Ok(Arc::new(Mutex::new(Running { child: Some(child), ..Default::default() })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scripts_survive_the_command_line() {
        for script in [SESSION, PROBE] {
            assert!(!script.contains('"'), "{script}");
        }
    }

    #[test]
    fn says_what_to_do_when_ssh_fails() {
        let text = explain_ssh("maria@10.0.0.5: Permission denied (publickey,password).\r\n", "servidor");
        assert!(text.contains("Preparar o acesso") && text.contains("Permission denied"), "{text}");
        assert!(explain_ssh("ssh: connect to host x port 22: Connection refused", "x").contains("openssh-server"));
        assert!(explain_ssh("", "x").contains("sem resposta"));
    }

    #[test]
    fn each_program_has_its_folder() {
        let program = Path::new(r"D:\meus\linux64\Debug\projeto1");
        assert_eq!(Linux::Wsl.folder(program).unwrap(), "/mnt/d/meus/linux64/Debug");
        let target = LinuxTarget { folder: "/home/maria/programas/".into(), ..Default::default() };
        assert_eq!(Linux::Ssh(target).folder(program).unwrap(), "/home/maria/programas/projeto1");
    }
}
