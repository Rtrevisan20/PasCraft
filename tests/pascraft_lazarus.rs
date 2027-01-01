//! O compilador e a LCL vêm com a IDE, e não há o que escolher.

mod common;

use common::{Window, temp_dir};

/// Até a 0.3.0 dava para escolher a pasta do Lazarus. A que ficou guardada não vale mais.
#[test]
fn ignores_the_folder_chosen_in_an_old_version() {
    let dir = temp_dir("lazarus antigo");
    let config = dir.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let options = config.join("options.json");
    std::fs::write(&options, r#"{"lazarus": "C:/uma/pasta/que/nao/existe", "close_compile": false}"#).unwrap();
    let mut window = Window::with_config(&config);
    window.settle();
    assert_eq!(window.view.workspace.lazarus_problem, None);
    assert!(!window.view.workspace.options.options.close_compile, "as outras opções continuam");
    window.view.workspace.retry_lazarus();
    window.settle();
    assert_eq!(window.view.workspace.lazarus_problem, None);
    drop(window);
    let mut window = Window::new_project(&dir);
    window.settle();
    assert!(window.designer().palette.len() > 50);
    drop(window);
    let _ = std::fs::remove_dir_all(dir);
}
