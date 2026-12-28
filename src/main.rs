#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use pascraft::controller::pascraft_controller::PasCraftController;
use pascraft::view::pascraft_main_view::PasCraftMainView;

fn main() -> eframe::Result {
    let file = std::env::args_os().nth(1).map(Into::into);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PasCraft")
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
            let controller = PasCraftController::new(move || ctx.request_repaint(), file);
            Ok(Box::new(PasCraftMainView::new(&cc.egui_ctx, controller)))
        }),
    )
}
