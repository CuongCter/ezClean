//! Chạy tác vụ nặng ở luồng nền để giao diện không bị treo.

use eframe::egui;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

pub struct Job<T> {
    rx: Receiver<T>,
}

impl<T: Send + 'static> Job<T> {
    pub fn spawn(ctx: &egui::Context, f: impl FnOnce() -> T + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = f();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        Job { rx }
    }
}

/// Lấy kết quả nếu tác vụ đã xong. Nếu luồng nền bị lỗi (panic) thì bỏ job đi.
pub fn poll<T>(slot: &mut Option<Job<T>>) -> Option<T> {
    let job = slot.as_ref()?;
    match job.rx.try_recv() {
        Ok(v) => {
            *slot = None;
            Some(v)
        }
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => {
            *slot = None;
            None
        }
    }
}
