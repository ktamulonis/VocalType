use super::{Control, Manager, Phase, tray::APP};
use std::sync::mpsc;
use tauri::AppHandle;
unsafe extern "C" {
    fn shortcut_status(out: *mut std::ffi::c_char, len: usize);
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

// Invoked explicitly by the Codex external editor. No global input events.
pub fn draft() -> Result<(), &'static str> {
    use std::io::{self, IsTerminal};
    use std::time::Duration;
    if !io::stdin().is_terminal() {
        return Err("A terminal is required.");
    }
    let dir = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
        })
        .ok_or("Missing home directory.")?
        .join("com.ktamulonis.vocaltype");
    whisper_rs::install_logging_hooks();
    let ctx = crate::speech::load(&dir.join("ggml-base.bin"), false)?;
    let english = std::fs::read_to_string(dir.join("language")).is_ok_and(|v| v == "english");
    let recording = crate::audio::Recording::start()?;
    eprintln!(
        "Listening for up to 30 seconds. Press Enter to stop or type x then Enter to cancel."
    );
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let stop = io::stdin()
            .read_line(&mut line)
            .is_ok_and(|n| n > 0 && line.trim().is_empty());
        let _ = tx.send(stop);
    });
    let result = rx.recv_timeout(Duration::from_secs(30));
    let pcm = recording.stop()?;
    if !matches!(result, Ok(true) | Err(mpsc::RecvTimeoutError::Timeout)) {
        return Ok(());
    }
    eprintln!("Transcribing…");
    let text = crate::speech::recognize(&ctx, &pcm, english)?;
    if text.chars().any(char::is_control) {
        return Err("Control characters in transcript. Draft unchanged.");
    }
    println!("{text}");
    Ok(())
}

pub fn bindings() -> String {
    let mut buf = [0i8; 512];
    unsafe {
        shortcut_status(buf.as_mut_ptr(), buf.len());
        std::ffi::CStr::from_ptr(buf.as_ptr())
            .to_string_lossy()
            .into_owned()
    }
}
