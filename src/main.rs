#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fonts;
mod model;
mod qr;
mod scripts;
mod theme;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let windowed = args.iter().any(|a| a == "--windowed" || a == "-w");

    let icon = egui::IconData {
        rgba: include_bytes!("../assets/icon/icon_256.rgba").to_vec(),
        width: 256,
        height: 256,
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Showspot")
        .with_icon(icon)
        .with_inner_size([1280.0, 720.0])
        .with_min_inner_size([800.0, 450.0])
        .with_decorations(windowed);
    if !windowed {
        viewport = viewport.with_fullscreen(true);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Showspot",
        options,
        Box::new(move |cc| Ok(Box::new(app::ShowspotApp::new(cc, windowed)))),
    )
}
