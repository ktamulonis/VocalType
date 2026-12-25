use super::{Control, Manager, Phase};
use std::sync::{
    OnceLock,
    atomic::{AtomicI32, Ordering},
    mpsc,
};
use tauri::{AppHandle, image::Image};
static APP: OnceLock<AppHandle> = OnceLock::new();
static LAST: AtomicI32 = AtomicI32::new(-1);
unsafe extern "C" {
    fn linux_setup(handler: extern "C" fn(i32, bool));
    pub fn bind_shortcuts();
    #[link_name = "capture"]
    fn native_capture() -> bool;
}
extern "C" fn shortcut(index: i32, down: bool) {
    let Some(app) = APP.get() else { return };
    let control = app.state::<Control>();
    if index < 0 {
        let mut s = control.status.lock().unwrap();
        s.shortcuts = down;
        if !down {
            s.keys.fill(false);
            drop(s);
            control.cancel();
        }
    } else if index < 3 {
        control.shortcut(index as usize, down)
    }
}
pub fn setup(app: &AppHandle) {
    let _ = APP.set(app.clone());
    unsafe { linux_setup(shortcut) }
}
pub fn on_main(task: impl FnOnce() + Send + 'static) {
    if let Some(app) = APP.get() {
        let _ = app.run_on_main_thread(task);
    }
}
pub unsafe fn capture() -> bool {
    let (tx, rx) = mpsc::channel();
    on_main(move || {
        let _ = tx.send(unsafe { native_capture() });
    });
    rx.recv().unwrap_or(false)
}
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
pub fn ready() {
    if let Some(app) = APP.get() {
        let c = app.state::<Control>();
        if c.status.lock().unwrap().phase == Phase::Idle {
            unsafe { bind_shortcuts() }
        }
    }
}
