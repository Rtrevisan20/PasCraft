//! Controller: compila o processo de design com o FPC.
//!
//! Do Lazarus só se lê a LCL já compilada. Tudo o que é gerado fica em
//! `%LOCALAPPDATA%\PasCraft\host`, em uma pasta por versão do código e do compilador.

use std::collections::hash_map::DefaultHasher;
use std::ffi::OsStr;
use std::fs;
use std::hash::{Hash, Hasher};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::model::pascraft_folders::{compilers, components, lcl};
use crate::model::pascraft_files::is_pascal_identifier;
use crate::model::pascraft_packages::{PackageFinder, PackageRef, PackageUse, TARGET, copy_libraries};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const EXE: &str = "PasCraftHost.exe";
const MAX_HOSTS: usize = 8;
const PACKAGES_UNIT: &str = "PasCraftHostPackages.pas";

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
    "PasCraftHostPackages.pas",
    "PasCraftHostIde.pas",
    "PasCraftHostCapture.pas",
    "PasCraftHostForeign.pas",
];

/// Onde o PasCraft guarda o que é dele.
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    base.join("PasCraft")
}

/// A pasta `bin` do FPC que vem com o Lazarus. Com várias versões, usa a mais nova.
pub fn find_fpc(lazarus: &Path) -> Result<PathBuf, String> {
    let version = |dir: &PathBuf| -> Vec<u32> {
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        name.split('.').map(|part| part.parse().unwrap_or(0)).collect()
    };
    fs::read_dir(compilers(lazarus))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|dir| dir.join("bin").join(TARGET).join("fpc.exe").is_file())
        .max_by_key(version)
        .map(|dir| dir.join("bin").join(TARGET))
        .ok_or_else(|| format!("FPC não encontrado em {}.", lazarus.display()))
}

/// O compilador, pronto para receber as opções.
pub fn fpc_command(bin: &Path, compiler: &str) -> Result<Command, String> {
    // Ele procura o fpcres no PATH
    let mut path = vec![bin.to_path_buf()];
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let path = std::env::join_paths(path).map_err(|e| e.to_string())?;
    let mut command = Command::new(bin.join(compiler));
    // O fpc.cfg que vem com o PasCraft usa esta variável, e assim funciona em qualquer pasta
    let root = bin.parent().and_then(Path::parent).unwrap_or(bin);
    command.env("PATH", path).env("PASCRAFT_FPC", root);
    Ok(command)
}

/// Compila com as opções comuns aos programas da IDE. `what`: o nome dele nas mensagens.
pub fn run_fpc(
    bin: &Path,
    folder: &Path,
    what: &str,
    options: impl FnOnce(&mut Command),
) -> Result<(), String> {
    run_compiler(bin, "fpc.exe", folder, what, options)
}

/// O mesmo, com o compilador de outra plataforma.
pub fn run_compiler(
    bin: &Path,
    compiler: &str,
    folder: &Path,
    what: &str,
    options: impl FnOnce(&mut Command),
) -> Result<(), String> {
    let mut command = fpc_command(bin, compiler)?;
    command
        .current_dir(folder)
        .args(["-MObjFPC", "-Scghi", "-O1", "-Xs", "-FcUTF8", "-vew"]);
    options(&mut command);
    let output = command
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
    Err(format!("O FPC não compilou {what}:\n{}", errors.join("\n")))
}

/// Devolve o executável, compilando só quando algo mudou.
pub fn build_host(lazarus: &Path, packages: &[PackageRef]) -> Result<PathBuf, String> {
    let bin = find_fpc(lazarus)?;
    let lcl = lcl(lazarus).join("units").join(TARGET);

    let mut hasher = DefaultHasher::new();
    SOURCES.hash(&mut hasher);
    bin.hash(&mut hasher);
    // Uma LCL recompilada exige um processo novo
    for file in [bin.join("ppcx64.exe"), lcl.join("forms.ppu"), lcl.join("win32/interfaces.ppu")] {
        let info = fs::metadata(&file)
            .map_err(|_| format!("Arquivo não encontrado: {}", file.display()))?;
        (info.len(), info.modified().ok()).hash(&mut hasher);
    }

    let packages = PackageFinder::for_user(lazarus).resolve(packages);
    let unit = packages_unit(&packages)?;
    unit.hash(&mut hasher);
    if !packages.register.is_empty() {
        // O código de um pacote mudou: compila de novo
        for folder in packages.unit_paths.iter().chain(&packages.sources) {
            folder.hash(&mut hasher);
            let mut files: Vec<_> =
                fs::read_dir(folder).into_iter().flatten().flatten().collect();
            files.sort_by_key(fs::DirEntry::file_name);
            for file in files {
                let info = file.metadata().ok().filter(fs::Metadata::is_file);
                let info = info.map(|i| (i.len(), i.modified().ok()));
                (file.file_name(), info).hash(&mut hasher);
            }
        }
    }

    let exe = data_dir().join("host").join(format!("{:016x}", hasher.finish())).join(EXE);
    if exe.is_file() {
        return Ok(exe);
    }

    compile_apart(&exe, |work| {
        compile(&bin, lazarus, &lcl, work, &packages, &unit)?;
        copy_libraries(&packages, work)
    })
}

/// Compila em uma pasta provisória: duas IDEs abertas juntas não se atrapalham.
/// `exe`: onde ele fica, em uma pasta só dele, ao lado das de outras versões.
pub fn compile_apart(
    exe: &Path,
    compile: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let target = exe.parent().unwrap_or(Path::new(""));
    let root = target.parent().unwrap_or(Path::new(""));
    let name = exe.file_name().unwrap_or_default();
    let work = root.join(format!("tmp-{}-{id}", std::process::id()));
    let result = compile(&work).and_then(|()| {
        keep_only(&work, name);
        let shown = name.to_string_lossy();
        match fs::rename(&work, target) {
            _ if exe.is_file() => Ok(exe.to_owned()),
            Err(error) => Err(format!("Não foi possível guardar {shown}: {error}")),
            Ok(()) => Err(format!("O FPC não gerou {shown}.")),
        }
    });
    let _ = fs::remove_dir_all(&work);
    drop_old(root, name);
    result
}

/// As units compiladas só servem para gerar o executável.
fn keep_only(folder: &Path, name: &OsStr) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let file = entry.file_name().to_string_lossy().to_lowercase();
        // As DLLs dos pacotes e as licenças delas ficam: o FPC não gera nenhuma das duas
        let library = file.ends_with(".dll") || file.ends_with(".license.txt");
        if entry.file_name() != name && !library {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Cada combinação de pacotes gera um executável. Guarda os mais novos.
fn drop_old(root: &Path, name: &OsStr) {
    let mut hosts: Vec<_> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let exe = entry.path().join(name);
            let provisional = entry.file_name().to_string_lossy().starts_with("tmp-");
            let time = fs::metadata(&exe).and_then(|m| m.modified()).ok()?;
            (!provisional).then_some((time, exe))
        })
        .collect();
    hosts.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
    for (_, exe) in hosts.into_iter().skip(MAX_HOSTS) {
        // Falha se outra IDE estiver com ele aberto, e então a pasta fica
        if fs::remove_file(&exe).is_ok()
            && let Some(folder) = exe.parent()
        {
            let _ = fs::remove_dir_all(folder);
        }
    }
}

/// A unit que chama o registro de cada pacote.
fn packages_unit(packages: &PackageUse) -> Result<String, String> {
    let mut uses = Vec::new();
    if packages.uses_ide {
        uses.push("PasCraftHostIde");
    }
    let mut calls = String::new();
    for (package, unit) in &packages.register {
        // Os nomes vêm de um arquivo de terceiros e vão para dentro de código
        let plain = |c: char| c.is_alphanumeric() || " ._-".contains(c);
        if !unit.split('.').all(is_pascal_identifier) || !package.chars().all(plain) {
            return Err(format!("Nome inválido no pacote {package}: {unit}"));
        }
        uses.push(unit.as_str());
        calls.push_str(&format!("  ACall('{package}', '{unit}', @{unit}.Register);\n"));
    }
    let uses = if uses.is_empty() { String::new() } else { format!("uses\n  {};\n\n", uses.join(",\n  ")) };
    Ok(format!(
        "unit PasCraftHostPackages;\n\n{{$mode objfpc}}{{$H+}}\n\ninterface\n\ntype\n  \
         TCallRegister = procedure(const APackage, AUnit: String; ARegister: TProcedure);\n\n\
         procedure RegisterPackages(ACall: TCallRegister);\n\nimplementation\n\n{uses}\
         procedure RegisterPackages(ACall: TCallRegister);\nbegin\n{calls}end;\n\nend.\n"
    ))
}

fn compile(
    bin: &Path,
    lazarus: &Path,
    lcl: &Path,
    work: &Path,
    packages: &PackageUse,
    packages_unit: &str,
) -> Result<(), String> {
    fs::create_dir_all(work).map_err(|e| format!("{}: {e}", work.display()))?;
    for (name, content) in SOURCES {
        fs::write(work.join(name), content).map_err(|e| format!("{name}: {e}"))?;
    }
    fs::write(work.join(PACKAGES_UNIT), packages_unit)
        .map_err(|e| format!("{PACKAGES_UNIT}: {e}"))?;
    let units = |path: PathBuf| format!("-Fu{}", path.display());
    let component = |name: &str| components(lazarus).join(name).join("lib").join(TARGET);

    run_fpc(bin, work, "o designer", |command| {
        command
            .args(["-dLCL", "-dLCLwin32"])
            // Sem isto o FPC gravaria as units compiladas ao lado do código dos pacotes
            .args(["-FU.", "-FE."])
            .args(&packages.options)
            .arg(units(lcl.join("win32")))
            .arg(units(lcl.to_path_buf()))
            .arg(units(component("lazutils")))
            .arg(units(component("freetype")))
            .arg(units(lazarus.join("packager").join("units").join(TARGET)))
            .args(packages.unit_paths.iter().cloned().map(units))
            .args(packages.include_paths.iter().map(|p| format!("-Fi{}", p.display())))
            .arg("PasCraftHost.lpr");
    })
    .map_err(|error| format!("{}\n{error}", packages.warnings.join("\n")))
}
