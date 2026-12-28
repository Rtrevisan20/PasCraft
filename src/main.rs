#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use pascraft::controller::pascraft_host_build::data_dir;
use pascraft::controller::pascraft_session_manager::last_window;
use pascraft::controller::pascraft_workspace::PasCraftWorkspace;
use pascraft::view::pascraft_main_view::PasCraftMainView;

const ICON: &[u8] = include_bytes!("../imagens/icone/png/pascraft-256.png");

fn main() -> eframe::Result {
    let file = std::env::args_os().nth(1);
    let window = last_window(&data_dir());
    let size = window.map_or([1180.0, 720.0], |w| [w.width, w.height]);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PasCraft")
            .with_icon(eframe::icon_data::from_png_bytes(ICON).expect("ícone válido"))
            .with_inner_size(size)
            .with_maximized(window.is_some_and(|w| w.maximized))
            .with_min_inner_size([760.0, 420.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "PasCraft",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let mut workspace =
                PasCraftWorkspace::new(std::sync::Arc::new(move || ctx.request_repaint()), &data_dir());
            workspace.start_session(file.map(std::path::absolute).transpose()?);
            Ok(Box::new(PasCraftMainView::new(&cc.egui_ctx, workspace)))
        }),
    )
}
