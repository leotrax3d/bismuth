#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use bismuth::platform::install;
use bismuth::ui::installer::{InstallerApp, Mode};
use eframe::egui;

/// Flags:
/// * `--minimized` – start hidden in the tray (autostart)
/// * `--install` – show the installer (release builds show it on their own when not installed)
/// * `--uninstall` – remove the installation (used by "Installed apps")
/// * `--portable` – run without installing
fn installer_mode(args: &[String]) -> Option<Mode> {
    let has = |f: &str| args.iter().any(|a| a == f);
    if has("--uninstall") {
        return Some(Mode::Uninstall);
    }
    let auto = !cfg!(debug_assertions) && !has("--portable") && !has("--minimized") && !install::running_installed();
    (has("--install") || auto).then_some(Mode::Install)
}

fn icon() -> std::sync::Arc<egui::IconData> {
    std::sync::Arc::new(bismuth::theme::app_icon::icon_data(256))
}

/// Renderer setup. On Windows wgpu uses its OpenGL backend by default: with AMD drivers
/// the Vulkan and DX12 paths keep a driver thread busy (~1 core) even while the app is
/// idle, OpenGL stays below 1 %. `WGPU_BACKEND` still overrides this.
fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    #[allow(unused_mut)]
    let mut c = eframe::egui_wgpu::WgpuConfiguration::default();
    #[cfg(windows)]
    if std::env::var_os("WGPU_BACKEND").is_none()
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(new) = &mut c.wgpu_setup
    {
        new.instance_descriptor.backends = eframe::wgpu::Backends::GL;
    }
    c
}

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args: Vec<String> = std::env::args().collect();

    if let Some(mode) = installer_mode(&args) {
        let options = eframe::NativeOptions {
            renderer: eframe::Renderer::Wgpu,
            viewport: egui::ViewportBuilder::default()
                .with_title("Bismuth Setup")
                .with_app_id("bismuth-setup")
                .with_icon(icon())
                .with_inner_size([460.0, 660.0])
                .with_resizable(false)
                .with_decorations(false),
            wgpu_options: wgpu_options(),
            centered: true,
            ..Default::default()
        };
        return eframe::run_native("Bismuth Setup", options, Box::new(|cc| Ok(Box::new(InstallerApp::new(cc, mode)))));
    }

    // Autostart launches with --minimized: start in the tray.
    let hidden = args.iter().any(|a| a == "--minimized");
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Bismuth")
            .with_app_id("bismuth")
            .with_icon(icon())
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([720.0, 480.0])
            .with_decorations(false)
            .with_transparent(false)
            .with_resizable(true)
            .with_visible(!hidden),
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    eframe::run_native("Bismuth", options, Box::new(|cc| Ok(Box::new(bismuth::ui::BismuthApp::new(cc, hidden)))))
}
