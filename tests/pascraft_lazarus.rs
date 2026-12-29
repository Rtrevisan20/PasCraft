//! Trocar a pasta do Lazarus. Separado dos outros testes porque ela vale para o programa todo.

mod common;

use common::{Window, temp_dir};
use pascraft::controller::pascraft_lazarus::lazarus_dir;

#[test]
fn recovers_from_a_wrong_folder() {
    let dir = temp_dir("sem lazarus");
    let config = dir.join("config");
    let good = lazarus_dir();
    let mut window = Window::with_config(&config);
    window.settle();
    assert_eq!(window.view.workspace.lazarus_problem, None);

    window.view.workspace.choose_lazarus(&dir);
    window.settle();
    let problem = window.view.workspace.lazarus_problem.clone().unwrap();
    assert!(problem.contains("não está em"), "{problem}");
    assert_eq!(lazarus_dir(), good, "uma pasta errada não substitui a que funciona");
    assert_eq!(window.view.workspace.options.options.lazarus, None);

    window.view.workspace.choose_lazarus(&good);
    window.settle();
    assert_eq!(window.view.workspace.lazarus_problem, None);
    assert_eq!(window.view.workspace.options.options.lazarus, Some(good));
    drop(window);
    let mut window = Window::new_project(&dir);
    window.settle();
    assert!(window.designer().palette.len() > 50);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
