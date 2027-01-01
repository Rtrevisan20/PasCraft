//! Controller: o processo de design.
//!
//! Tudo o que pode demorar (compilar, escrever e ler) fica em outras threads. A janela só
//! manda comandos e recolhe eventos, então um componente travado não trava a IDE.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Deserialize;

use super::pascraft_host_build::{CREATE_NO_WINDOW, build_host};
use crate::model::pascraft_design::{Component, NamedColor, PaletteItem, Property};
use crate::model::pascraft_packages::PackageRef;

/// Nenhum formulário chega perto disso; protege de uma resposta corrompida.
const MAX_IMAGE_BYTES: usize = 512 * 1024 * 1024;
const PROBE_TIMEOUT: Duration = Duration::from_secs(20);

/// Um método que um evento chama.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Method {
    pub name: String,
    pub params: String,
    pub result: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Reply {
    pub id: u64,
    pub error: Option<String>,
    pub warning: Option<String>,
    pub lfm: Option<String>,
    pub form: Option<String>,
    pub form_class: String,
    pub caption: String,
    pub width: usize,
    pub height: usize,
    pub components: Vec<Component>,
    /// Um ou vários nomes, separados por vírgulas.
    pub selected: String,
    /// O menu do formulário.
    pub menu: String,
    pub props: Vec<Property>,
    pub method: Option<Method>,
    /// Os componentes instalados. Vem só na primeira resposta.
    pub palette: Option<Vec<PaletteItem>>,
    /// As cores com nome. Vem com a paleta.
    pub colors: Vec<NamedColor>,
    /// O que os pacotes não conseguiram registrar. Vem com a paleta.
    pub package_errors: Vec<String>,
    /// Os métodos que os eventos do formulário chamam.
    pub events: Vec<String>,
    /// Das classes perguntadas, as que não estão instaladas.
    pub missing: Option<Vec<String>>,
    pub image_bytes: usize,
    /// Pixels BGRA, que vêm logo depois da linha em JSON.
    #[serde(skip)]
    pub image: Vec<u8>,
}

pub enum HostEvent {
    Reply(Box<Reply>),
    /// O processo acabou ou nem começou.
    Stopped(String),
}

#[derive(Default)]
struct Process {
    child: Option<Child>,
    closed: bool,
}

pub struct Host {
    commands: Sender<String>,
    pub events: Receiver<HostEvent>,
    process: Arc<Mutex<Process>>,
}

impl Host {
    pub fn start(
        lazarus: PathBuf,
        packages: Vec<PackageRef>,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (commands, command_queue) = mpsc::channel::<String>();
        let (event_sender, events) = mpsc::channel();
        let process = Arc::new(Mutex::new(Process::default()));
        let shared = process.clone();
        thread::spawn(move || {
            let send = |event| {
                let _ = event_sender.send(event);
                wake();
            };
            let reason = match run(&lazarus, &packages, command_queue, &shared, &send) {
                Ok(()) => "O designer foi encerrado.".to_owned(),
                Err(error) => error,
            };
            send(HostEvent::Stopped(reason));
        });
        Self { commands, events, process }
    }

    pub fn send(&self, command: String) {
        // Se o processo acabou, o evento Stopped já avisa
        let _ = self.commands.send(command);
    }

    /// Número do processo, quando já está aberto.
    pub fn pid(&self) -> Option<u32> {
        self.process.lock().ok()?.child.as_ref().map(Child::id)
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Ok(mut process) = self.process.lock() {
            process.closed = true;
            if let Some(mut child) = process.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

fn run(
    lazarus: &std::path::Path,
    packages: &[PackageRef],
    commands: Receiver<String>,
    process: &Mutex<Process>,
    send: &dyn Fn(HostEvent),
) -> Result<(), String> {
    let exe = build_host(lazarus, packages)?;
    let (mut input, output) = {
        let mut process = process.lock().map_err(|e| e.to_string())?;
        if process.closed {
            return Ok(()); // a IDE desistiu durante a compilação
        }
        let mut child = Command::new(&exe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Não foi possível abrir o designer: {e}"))?;
        let pipes = child.stdin.take().zip(child.stdout.take());
        process.child = Some(child);
        pipes.ok_or("O designer abriu sem entrada e saída.")?
    };
    thread::spawn(move || {
        while let Ok(command) = commands.recv() {
            if input.write_all(command.as_bytes()).and_then(|()| input.write_all(b"\n")).is_err() {
                break;
            }
        }
    });

    let mut output = BufReader::with_capacity(1 << 20, output);
    loop {
        let mut line = Vec::new();
        if output.read_until(b'\n', &mut line).map_err(|e| e.to_string())? == 0 {
            return Ok(());
        }
        let mut reply: Reply = serde_json::from_slice(&line)
            .map_err(|e| format!("Resposta inválida do designer: {e}"))?;
        let expected = reply.width.saturating_mul(reply.height).saturating_mul(4);
        if reply.image_bytes > MAX_IMAGE_BYTES
            || (reply.image_bytes != 0 && reply.image_bytes != expected)
        {
            return Err("O designer mandou uma imagem inválida.".into());
        }
        reply.image = vec![0; reply.image_bytes];
        output.read_exact(&mut reply.image).map_err(|e| e.to_string())?;
        send(HostEvent::Reply(Box::new(reply)));
    }
}

/// Abre um processo recém-compilado e pergunta o que ele tem. Um pacote que o derruba ou o
/// trava é descoberto aqui, antes de ser instalado.
pub fn probe(exe: &std::path::Path) -> Result<(Vec<PaletteItem>, Vec<String>), String> {
    let mut child = Command::new(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Não foi possível abrir o designer: {e}"))?;
    let (input, output) = (child.stdin.take(), child.stdout.take());
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut line = Vec::new();
        if let Some(output) = output {
            let _ = BufReader::new(output).read_until(b'\n', &mut line);
        }
        let _ = sender.send(line);
    });
    let written = input.map(|mut input| {
        let sent = input.write_all(b"{\"id\":1,\"cmd\":\"new\"}\n");
        (sent, input) // fechar a entrada encerraria o processo antes da resposta
    });
    let line = receiver.recv_timeout(PROBE_TIMEOUT);
    let _ = child.kill();
    let _ = child.wait();
    drop(written);
    let line = line.map_err(|_| "O designer travou ao abrir com este pacote.")?;
    if line.is_empty() {
        return Err("O designer fechou ao abrir com este pacote.".into());
    }
    let reply: Reply =
        serde_json::from_slice(&line).map_err(|e| format!("Resposta inválida do designer: {e}"))?;
    match reply.error {
        Some(error) => Err(error),
        None => Ok((reply.palette.unwrap_or_default(), reply.package_errors)),
    }
}
