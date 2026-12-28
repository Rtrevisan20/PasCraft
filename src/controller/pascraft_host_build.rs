//! Controller: compila o processo de design com o FPC.
//!
//! Do Lazarus só se lê a LCL já compilada. Tudo o que é gerado fica em
//! `%LOCALAPPDATA%\PasCraft\host`, em uma pasta por versão do código e do compilador.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::model::pascraft_packages::TARGET;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const EXE: &str = "PasCraftHost.exe";

macro_rules! host_sources {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../host/", $name)) as &[u8])),*]
    };
}

const SOURCES: &[(&str, &[u8])] = host_sources![
    "PasCraftHost.lpr",
    "PasCraftHost.rc",
    "PasCraftHost.manifest",
    "PasCraftHostMain.pas",
    "PasCraftHostForm.pas",
    "PasCraftHostPalette.pas",
    "PasCraftHostCapture.pas",
];

pub fn lazarus_dir() -> PathBuf {
    std::env::var_os("PASCRAFT_LAZARUS").map_or_else(|| r"C:\lazarus".into(), PathBuf::from)
}

/// A pasta `bin` do FPC que vem com o Lazarus. Com várias versões, usa a mais nova.
pub fn find_fpc(lazarus: &Path) -> Result<PathBuf, String> {
    let version = |dir: &PathBuf| -> Vec<u32> {
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        name.split('.').map(|part| part.parse().unwrap_or(0)).collect()
    };
    fs::read_dir(lazarus.join("fpc"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|dir| dir.join("bin").join(TARGET).join("fpc.exe").is_file())
        .max_by_key(version)
        .map(|dir| dir.join("bin").join(TARGET))
        .ok_or_else(|| format!("FPC não encontrado em {}.", lazarus.display()))
}

/// O FPC procura o windres e o fpcres no PATH.
pub fn path_with(bin: &Path) -> Result<std::ffi::OsString, String> {
    let mut path = vec![bin.to_path_buf()];
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    std::env::join_paths(path).map_err(|e| e.to_string())
}

/// Devolve o executável, compilando só quando algo mudou.
pub fn build_host(lazarus: &Path) -> Result<PathBuf, String> {
    let bin = find_fpc(lazarus)?;
    let lcl = lazarus.join("lcl").join("units").join(TARGET);

    let mut hasher = DefaultHasher::new();
    SOURCES.hash(&mut hasher);
    bin.hash(&mut hasher);
    // Uma LCL recompilada exige um processo novo
    for file in [bin.join("ppcx64.exe"), lcl.join("forms.ppu"), lcl.join("win32/interfaces.ppu")] {
        let info = fs::metadata(&file)
            .map_err(|_| format!("Arquivo não encontrado: {}", file.display()))?;
        (info.len(), info.modified().ok()).hash(&mut hasher);
    }

    let base = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    let root = base.join("PasCraft").join("host");
    let target = root.join(format!("{:016x}", hasher.finish()));
    let exe = target.join(EXE);
    if exe.is_file() {
        return Ok(exe);
    }

    // Compila em uma pasta provisória: duas IDEs abertas juntas não se atrapalham
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let work = root.join(format!("tmp-{}-{id}", std::process::id()));
    let result = compile(&bin, lazarus, &lcl, &work).and_then(|()| {
        match fs::rename(&work, &target) {
            _ if exe.is_file() => Ok(exe),
            Err(error) => Err(format!("Não foi possível guardar o designer: {error}")),
            Ok(()) => Err("O FPC não gerou o executável do designer.".into()),
        }
    });
    let _ = fs::remove_dir_all(&work);
    result
}

fn compile(bin: &Path, lazarus: &Path, lcl: &Path, work: &Path) -> Result<(), String> {
    fs::create_dir_all(work).map_err(|e| format!("{}: {e}", work.display()))?;
    for (name, content) in SOURCES {
        fs::write(work.join(name), content).map_err(|e| format!("{name}: {e}"))?;
    }
    let units = |path: PathBuf| format!("-Fu{}", path.display());
    let component = |name: &str| lazarus.join("components").join(name).join("lib").join(TARGET);

    let output = Command::new(bin.join("fpc.exe"))
        .current_dir(work)
        .env("PATH", path_with(bin)?)
        .args(["-MObjFPC", "-Sh", "-O1", "-Xs", "-FcUTF8", "-vew"])
        .arg(units(lcl.join("win32")))
        .arg(units(lcl.to_path_buf()))
        .arg(units(component("lazutils")))
        .arg(units(component("freetype")))
        .arg(units(lazarus.join("packager").join("units").join(TARGET)))
        .arg("PasCraftHost.lpr")
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Não foi possível executar o FPC: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let errors: Vec<&str> =
        text.lines().filter(|l| l.contains("Error:") || l.contains("Fatal:")).take(5).collect();
    Err(format!("O FPC não compilou o designer:\n{}", errors.join("\n")))
}
