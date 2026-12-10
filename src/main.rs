// Ẩn cửa sổ console khi build bản release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod apps;
mod cleaner;
mod icon_art;
mod install;
mod jobs;
mod processes;
mod services;
mod startup;
mod sysmon;
mod tasks;
mod util;

use eframe::egui;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--uninstall") {
        install::run_uninstall(args.iter().any(|a| a == "--quiet"));
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ezClean")
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([940.0, 600.0])
            .with_icon(make_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "ezClean",
        options,
        Box::new(|cc| Ok(Box::new(app::EzCleanApp::new(cc)))),
    )
}

/// Icon cửa sổ (cùng hình với icon nhúng trong exe).
fn make_icon() -> egui::IconData {
    const S: usize = 64;
    egui::IconData {
        rgba: icon_art::icon_rgba(S),
        width: S as u32,
        height: S as u32,
    }
}
