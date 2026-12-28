#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use pascraft::controller::pascraft_host_build::data_dir;
use pascraft::controller::pascraft_workspace::{Command, PasCraftWorkspace};
use pascraft::view::pascraft_main_view::PasCraftMainView;

const ICON: &[u8] = include_bytes!("../imagens/icone/png/pascraft-256.png");

fn main() -> eframe::Result {
    let file = std::env::args_os().nth(1);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PasCraft")
            .with_icon(eframe::icon_data::from_png_bytes(ICON).expect("ícone válido"))
            .with_inner_size([1180.0, 720.0])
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
            if let Some(file) = file {
                workspace.run(Command::Open(std::path::absolute(file)?));
            }
            Ok(Box::new(PasCraftMainView::new(&cc.egui_ctx, workspace)))
        }),
    )
}
