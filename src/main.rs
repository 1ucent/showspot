// No console window in any build (debug or release).
#![windows_subsystem = "windows"]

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
    let ultra = args.iter().any(|a| a == "--ultra");

    let icon = egui::IconData {
        rgba: include_bytes!("../assets/icon/icon_256.rgba").to_vec(),
        width: 256,
        height: 256,
    };

    // The app opens as a normal window (the app centres it and plays the intro),
    // then the window choreography in ShowspotApp::setup_window takes it fullscreen.
    let inner_size = if windowed { [1280.0, 720.0] } else { [960.0, 540.0] };
    let viewport = egui::ViewportBuilder::default()
        .with_title("Showspot")
        .with_icon(icon)
        .with_inner_size(inner_size)
        .with_min_inner_size([640.0, 360.0])
        .with_decorations(true);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Showspot",
        options,
        Box::new(move |cc| Ok(Box::new(app::ShowspotApp::new(cc, windowed, ultra)))),
    )
}
