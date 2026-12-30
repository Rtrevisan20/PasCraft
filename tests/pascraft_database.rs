//! Compila e roda os testes em Pascal dos componentes de banco de dados (componentes/banco/testes).

mod common;

use std::path::Path;
use std::process::Command;

use common::temp_dir;
use pascraft::controller::pascraft_host_build::find_fpc;
use pascraft::controller::pascraft_lazarus::lazarus_dir;

/// Compila um dos programas de teste, roda e devolve a saída, que não pode ter falhas.
fn run(program: &str, folder: &str) -> (String, u32) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("componentes/banco");
    let out = temp_dir(folder);
    std::fs::create_dir_all(&out).unwrap();
    let bin = find_fpc(&lazarus_dir()).unwrap();
    let units = bin.join("../../units").join("x86_64-win64").join("*");
    let compiled = Command::new(bin.join("fpc.exe"))
        .args(["-n", "-O1", "-gl", "-vew"])
        .arg(format!("-Fu{}", units.display()))
        .arg(format!("-Fu{}", source.display()))
        .arg(format!("-FE{}", out.display()))
        .arg(source.join("testes").join(program).with_extension("lpr"))
        .output()
        .unwrap();
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stdout));

    let exe = out.join(program).with_extension("exe");
    let run = Command::new(exe).args(["--all", "--format=plain"]).output().unwrap();
    let text = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(run.status.success(), "{text}");
    // O código de saída não basta: sem nenhum teste registrado ele também seria 0
    let count = |label: &str| {
        let line = text.lines().find(|l| l.starts_with(label)).unwrap_or_else(|| panic!("{text}"));
        line.rsplit(' ').next().unwrap().parse::<u32>().unwrap()
    };
    assert_eq!(count("Number of errors:"), 0, "{text}");
    assert_eq!(count("Number of failures:"), 0, "{text}");
    let total = count("Number of run tests:");
    let _ = std::fs::remove_dir_all(out);
    (text, total)
}

#[test]
fn the_database_components_pass_their_own_tests() {
    let (text, total) = run("TesteBanco", "banco");
    assert!(total >= 36, "{text}");
}

/// Precisa de servidores rodando: componentes/banco/testes/TesteServidores.lpr diz como indicá-los.
#[test]
fn the_database_components_work_on_real_servers() {
    let servers = ["PASCRAFT_PG", "PASCRAFT_FB", "PASCRAFT_MY"];
    let given = servers.iter().filter(|name| std::env::var_os(name).is_some()).count() as u32;
    if given == 0 {
        eprintln!("nenhum servidor indicado em {servers:?}: não testado");
        return;
    }
    let (text, total) = run("TesteServidores", "servidores");
    assert!(total >= given * 20, "{text}");
}
