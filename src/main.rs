// Ẩn cửa sổ console khi build bản release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod apps;
mod cleaner;
mod jobs;
mod processes;
mod services;
mod startup;
mod sysmon;
mod tasks;
mod util;

use eframe::egui;

fn main() -> eframe::Result {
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

/// Icon cửa sổ vẽ bằng code: hình tròn xanh ngọc với tia lấp lánh trắng.
fn make_icon() -> egui::IconData {
    const S: usize = 64;
    let mut rgba = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let dx = x as f32 - 31.5;
            let dy = y as f32 - 31.5;
            let d = (dx * dx + dy * dy).sqrt();
            let i = (y * S + x) * 4;
            if d <= 30.0 {
                let t = y as f32 / S as f32;
                let (mut r, mut g, mut b) = (
                    (20.0 + 20.0 * t) as u8,
                    (180.0 - 50.0 * t) as u8,
                    (140.0 - 30.0 * t) as u8,
                );
                // Ngôi sao 4 cánh ở giữa.
                let (ax, ay) = (dx.abs(), dy.abs());
                if ax * ay < 18.0 && ax + ay < 22.0 {
                    r = 255;
                    g = 255;
                    b = 255;
                }
                let alpha = ((30.0 - d).clamp(0.0, 1.0) * 255.0) as u8;
                rgba[i..i + 4].copy_from_slice(&[r, g, b, alpha]);
            }
        }
    }
    egui::IconData {
        rgba,
        width: S as u32,
        height: S as u32,
    }
}
