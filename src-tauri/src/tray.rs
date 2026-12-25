use std::sync::{
    OnceLock,
    atomic::{AtomicI32, Ordering},
};
use tauri::Manager;
use tauri::{AppHandle, image::Image};
pub static APP: OnceLock<AppHandle> = OnceLock::new();
static LAST: AtomicI32 = AtomicI32::new(-1);
pub unsafe fn indicator(level: i32) {
    let state = level.min(0);
    if LAST.swap(state, Ordering::Relaxed) == state {
        return;
    }
    let Some(app) = APP.get() else { return };
    let Some(tray) = app.tray_by_id("status") else {
        return;
    };
    if state == -1 {
        let _ = tray.set_icon(app.default_window_icon().cloned());
    } else {
        let color = if state == 0 {
            [224, 46, 64, 255]
        } else {
            [250, 174, 32, 255]
        };
        let mut pixels = vec![0; 32 * 32 * 4];
        for y in 0..32i32 {
            for x in 0..32i32 {
                if (y - 16).pow(2) + (x - 16).pow(2) < 196 {
                    let i = ((y * 32 + x) * 4) as usize;
                    pixels[i..i + 4].copy_from_slice(&color);
                }
            }
        }
        let _ = tray.set_icon(Some(Image::new_owned(pixels, 32, 32)));
    }
}
pub fn present() {
    if let Some(window) = APP.get().and_then(|app| app.get_webview_window("main")) {
        let _ = window.show();
    }
}
