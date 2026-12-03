#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    // Autostart launches with --minimized: start in the tray.
    let hidden = std::env::args().any(|a| a == "--minimized");
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Bismuth")
            .with_app_id("bismuth")
            .with_icon(std::sync::Arc::new(bismuth::theme::app_icon::icon_data(
                256,
            )))
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([720.0, 480.0])
            .with_decorations(false)
            .with_transparent(false)
            .with_resizable(true)
            .with_visible(!hidden),
        ..Default::default()
    };
    eframe::run_native(
        "Bismuth",
        options,
        Box::new(|cc| Ok(Box::new(bismuth::ui::BismuthApp::new(cc, hidden)))),
    )
}
