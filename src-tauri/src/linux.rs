use super::{Control, Manager, Phase, tray::APP};
use std::sync::mpsc;
use tauri::AppHandle;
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
pub fn ready() {
    if let Some(app) = APP.get() {
        let c = app.state::<Control>();
        if c.status.lock().unwrap().phase == Phase::Idle {
            unsafe { bind_shortcuts() }
        }
    }
}
