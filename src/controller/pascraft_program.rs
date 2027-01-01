//! Controller: o programa da pessoa, em execução no Windows ou em um Linux.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::pascraft_build::{CREATE_NEW_CONSOLE, kill_tree};
use super::pascraft_linux::{Linux, Running, STOPPED, explain_ssh};
use crate::model::pascraft_build_modes::Platform;
use crate::model::pascraft_linux_targets::quote;
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_project::Project;

pub enum Program {
    Windows(Child),
    Linux { running: Arc<Mutex<Running>>, end: Receiver<(i32, Vec<Message>)>, messages: Vec<Message> },
}

impl Program {
    pub fn start(project: &Project, linux: &Linux) -> Result<Self, String> {
        let exe = &project.executable;
        if project.platform.is_linux() {
            return Ok(Self::on_linux(project, linux.clone()));
        }
        let mut command;
        if project.graphical {
            command = Command::new(exe);
        } else {
            // O console espera uma tecla, para dar tempo de ler o resultado
            command = Command::new("cmd");
            command
                .raw_arg(format!("/c \"\"{}\" & pause\"", exe.display()))
                .creation_flags(CREATE_NEW_CONSOLE);
        }
        command
            .current_dir(exe.parent().unwrap_or(Path::new("")))
            .spawn()
            .map(Self::Windows)
            .map_err(|e| format!("Não foi possível executar {}: {e}", exe.display()))
    }

    /// O envio pode demorar: tudo acontece fora da janela.
    fn on_linux(project: &Project, linux: Linux) -> Self {
        let running = Arc::new(Mutex::new(Running::default()));
        let (sender, end) = mpsc::channel();
        let (shared, project) = (running.clone(), project.clone());
        thread::spawn(move || {
            let result = run(&project, &linux, &shared);
            let _ = sender.send(match result {
                Ok(end) => end,
                Err(error) if error == STOPPED => (-1, Vec::new()),
                Err(error) => (-1, vec![Message::new(Severity::Error, error)]),
            });
        });
        Self::Linux { running, end, messages: Vec::new() }
    }

    /// O código de saída, se já acabou.
    pub fn finished(&mut self) -> Option<i32> {
        match self {
            Self::Windows(child) => child.try_wait().ok().flatten().map(|status| status.code().unwrap_or(-1)),
            Self::Linux { end, messages, .. } => {
                let (code, list) = end.try_recv().ok()?;
                *messages = list;
                Some(code)
            }
        }
    }

    /// Por que ele acabou: o erro que não tratou, e onde foi.
    pub fn explain(self) -> Vec<Message> {
        match self {
            Self::Windows(_) => Vec::new(),
            Self::Linux { messages, .. } => messages,
        }
    }

    pub fn stop(&mut self) {
        match self {
            Self::Windows(child) => kill_tree(child),
            Self::Linux { running, .. } => {
                if let Ok(mut running) = running.lock() {
                    running.stop();
                }
            }
        }
    }
}

/// O programa com janelas. Ao fechar a entrada, que é o que acontece quando a IDE para ou a conexão
/// cai, ele é encerrado: pelo SSH, sozinho ele continuaria aberto.
fn watched(program: &str) -> String {
    format!(
        "exec 3<&0; {program} < /dev/null & p=$!; (cat <&3; kill $p) > /dev/null 2>&1 & w=$!; \
         exec 3<&-; wait $p; c=$?; kill $w 2>/dev/null; exit $c"
    )
}

fn run(project: &Project, linux: &Linux, running: &Mutex<Running>) -> Result<(i32, Vec<Message>), String> {
    let exe = &project.executable;
    let folder = linux.folder(exe)?;
    linux.send(exe, &folder, running)?;
    let program = format!("./{}", quote(&exe.file_name().unwrap_or_default().to_string_lossy()));
    let go = format!("cd {} && ", quote(&folder));
    let script = if project.graphical {
        format!("{go}{{ {}; }}", watched(&program))
    } else {
        // O console espera o Enter, para dar tempo de ler o resultado
        format!("{go}{{ {program}; c=$?; echo; echo 'O programa terminou. Pressione Enter para fechar.'; read x; exit $c; }}")
    };
    let mut command = linux.command(&script, !project.graphical)?;
    if project.graphical {
        command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    }
    let (input, errors) = {
        let mut running = running.lock().map_err(|e| e.to_string())?;
        if running.closed {
            return Err(STOPPED.into());
        }
        let mut child = command.spawn().map_err(|e| format!("Não foi possível abrir o {}: {e}", linux.title()))?;
        let pipes = (child.stdin.take(), child.stderr.take());
        running.child = Some(child);
        pipes
    };
    let (sender, text) = mpsc::channel();
    if let Some(mut pipe) = errors {
        thread::spawn(move || {
            // Lê até o fim, para o programa não travar escrevendo, mas só guarda o começo
            let (mut text, mut part) = (Vec::new(), [0; 4096]);
            while let Ok(count @ 1..) = pipe.read(&mut part) {
                if text.len() < 64 * 1024 {
                    text.extend_from_slice(&part[..count]);
                }
            }
            let _ = sender.send(String::from_utf8_lossy(&text).replace('\0', ""));
        });
    }
    let code = loop {
        let mut running = running.lock().map_err(|e| e.to_string())?;
        let Some(child) = running.child.as_mut() else { return Err(STOPPED.into()) };
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status.code().unwrap_or(-1);
        }
        drop(running);
        thread::sleep(Duration::from_millis(50));
    };
    drop(input);
    if code == 0 || !project.graphical && code != 255 {
        return Ok((code, Vec::new()));
    }
    let text = text.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
    if code == 255 && matches!(linux, Linux::Ssh(_)) {
        return Err(explain_ssh(&text, linux.title()));
    }
    Ok((code, explain_exit(&text, code, project.platform)))
}

fn explain_exit(text: &str, code: i32, platform: Platform) -> Vec<Message> {
    if code == 127 && platform == Platform::Linux32 {
        let text = "O Linux não conseguiu abrir o programa de 32 bits. Com banco de dados, ele precisa das \
                    bibliotecas de 32 bits. No Ubuntu: sudo dpkg --add-architecture i386 && sudo apt update \
                    && sudo apt install libc6:i386 libsqlite3-0:i386 libpq5:i386";
        return vec![Message::new(Severity::Error, text)];
    }
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let (trace, said): (Vec<_>, Vec<_>) = lines.partition(|l| l.starts_with('$'));
    // "An unhandled exception occurred at $...:" não diz nada a mais do que a linha seguinte
    let said: Vec<_> = said.into_iter().filter(|l| !l.starts_with("An unhandled exception")).take(8).collect();
    let mut messages = Vec::new();
    if !said.is_empty() {
        messages.push(Message::new(Severity::Error, said.join(" ")));
    }
    let places = trace.iter().filter_map(|l| Some(l.split_once("  ")?.1)).filter(|l| l.contains("line "));
    messages.extend(places.take(8).map(|place| Message::new(Severity::Info, format!("em {place}"))));
    messages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_why_a_linux_program_ended() {
        let text = "An unhandled exception occurred at $0000000000509F2E:\nEMeu: não deu\n  $0000000000509F2E  Fail,  \
                    line 15 of U.pas\n  $000000000044EA93\n  $0000000000401187  $main,  line 12 of p.lpr\n\n";
        let list = explain_exit(text, 217, Platform::Linux64);
        let list: Vec<_> = list.iter().map(|m| (m.severity, m.text.as_str())).collect();
        assert_eq!(list, [
            (Severity::Error, "EMeu: não deu"),
            (Severity::Info, "em Fail,  line 15 of U.pas"),
            (Severity::Info, "em $main,  line 12 of p.lpr"),
        ]);
        assert!(explain_exit("", 127, Platform::Linux32)[0].text.contains("libc6:i386"));
        assert!(explain_exit("", 1, Platform::Linux64).is_empty());
    }
}
