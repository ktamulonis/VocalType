mod audio;
mod live;
mod speech;
use std::{
    ffi::{CString, c_char},
    sync::{
        Arc, Mutex,
        atomic::Ordering::Relaxed,
        mpsc::{self, SyncSender},
    },
    time::{Duration, Instant},
};
use tauri::{Manager, State, menu::MenuBuilder, tray::TrayIconBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

unsafe extern "C" {
    fn copy_result(s: *const c_char) -> bool;
    fn open_accessibility();
    fn trusted(prompt: bool) -> bool;
    fn microphone(prompt: bool) -> bool;
    fn diagnose() -> i32;
    fn capture() -> bool;
    fn commit_text(s: *const c_char) -> i32;
    fn show_draft(text: *const c_char);
    fn indicator(level: i32);
    fn notice(message: *const c_char);
}
#[derive(Default, PartialEq, Clone, Copy, serde::Serialize)]
enum Phase {
    #[default]
    Loading,
    Idle,
    Starting,
    Recording,
    Stopping,
    Processing,
    Cancelled,
    Unavailable,
}
#[derive(Default, serde::Serialize)]
struct Status {
    phase: Phase,
    message: &'static str,
    result: String,
    shortcuts: bool,
    preview: bool,
    mic: bool,
    access: bool,
    #[serde(skip)]
    hold: bool,
    #[serde(skip)]
    keys: [bool; 4],
}
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Hold,
    Toggle,
    Preview,
    Probe,
}
#[derive(Clone)]
struct Control {
    status: Arc<Mutex<Status>>,
    tx: SyncSender<Mode>,
}
impl Control {
    fn press(&self, mode: Mode) {
        let mut s = self.status.lock().unwrap();
        match s.phase {
            Phase::Idle => {
                if mode != Mode::Probe && !unsafe { microphone(false) } {
                    s.message = "Enable microphone access first.";
                    return;
                }
                s.result.clear();
                s.hold = mode == Mode::Hold;
                s.phase = Phase::Starting;
                s.message = "Preparing…";
                if self.tx.try_send(mode).is_err() {
                    s.phase = Phase::Unavailable;
                    s.message = "Restart VocalType."
                }
            }
            Phase::Recording | Phase::Starting if matches!(mode, Mode::Toggle | Mode::Preview) => {
                s.phase = Phase::Stopping
            }
            _ => (),
        }
    }
    fn cancel(&self) {
        let mut s = self.status.lock().unwrap();
        if matches!(
            s.phase,
            Phase::Starting | Phase::Recording | Phase::Stopping | Phase::Processing
        ) {
            s.phase = Phase::Cancelled;
            s.message = "Cancelling…";
        }
    }
    fn shortcut(&self, index: usize, down: bool) {
        let mut s = self.status.lock().unwrap();
        if s.keys[index] == down {
            return;
        }
        s.keys[index] = down;
        if !down {
            if index == 0 && s.hold && matches!(s.phase, Phase::Starting | Phase::Recording) {
                s.phase = Phase::Stopping
            }
            return;
        }
        drop(s);
        match index {
            0 => self.press(Mode::Hold),
            1 => self.press(Mode::Toggle),
            2 => self.cancel(),
            _ => self.press(Mode::Probe),
        }
    }
}
#[tauri::command]
fn status(app: tauri::AppHandle, control: State<Control>) -> Status {
    let s = control.status.lock().unwrap();
    if std::env::var_os("VOCALTYPE_SMOKE").is_some() && s.phase != Phase::Loading {
        let ready = s.phase == Phase::Idle && s.shortcuts;
        eprintln!("WebView IPC active. Model ready and shortcuts registered = {ready}");
        app.exit(if ready { 0 } else { 1 });
    }
    Status {
        phase: s.phase,
        message: s.message,
        result: s.result.clone(),
        shortcuts: s.shortcuts,
        preview: s.preview,
        mic: unsafe { microphone(false) },
        access: unsafe { trusted(false) },
        ..Default::default()
    }
}
#[tauri::command]
fn action(control: State<Control>, name: String) {
    match name.as_str() {
        "mic" => {
            unsafe { microphone(true) };
        }
        "settings" => unsafe { open_accessibility() },
        "access" => {
            unsafe { trusted(true) };
        }
        "preview" => {
            let mut s = control.status.lock().unwrap();
            if s.phase == Phase::Idle {
                s.preview = !s.preview;
            }
        }
        "record" => control.press(Mode::Preview),
        "cancel" => control.cancel(),
        "copy" => {
            let mut s = control.status.lock().unwrap();
            if CString::new(s.result.as_str()).is_ok_and(|v| unsafe { copy_result(v.as_ptr()) }) {
                s.message = "Copied."
            } else {
                s.message = "Select the text and press Command C."
            }
        }
        "dismiss" => control.status.lock().unwrap().result.clear(),
        _ => (),
    }
}
fn session(
    mode: Mode,
    status: &Mutex<Status>,
    ctx: &whisper_rs::WhisperContext,
) -> speech::Result<String> {
    if mode != Mode::Preview {
        let captured = unsafe { capture() };
        if !captured && !unsafe { trusted(false) } {
            let warning = c"Enable VocalType in Accessibility for direct typing.";
            unsafe { notice(warning.as_ptr()) }
        }
    }
    if mode == Mode::Probe {
        std::thread::sleep(Duration::from_millis(900));
        return Ok("Café 🌱".into());
    }
    if status.lock().unwrap().phase != Phase::Starting {
        return Err("Stopped before capture.");
    }
    unsafe { indicator(0) }
    let rec = audio::Recording::start()?;
    let start = Instant::now();
    {
        let mut s = status.lock().unwrap();
        if s.phase == Phase::Starting {
            s.phase = Phase::Recording;
            s.message = "Listening · 30 second limit"
        }
    }
    let preview = status.lock().unwrap().preview;
    std::thread::scope(|scope| {
        // No backlog. Skip a snapshot whenever the decoder is still busy.
        let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(0);
        let job = scope.spawn(move || {
            let mut draft = live::Draft::default();
            for pcm in rx {
                if let Some(text) = draft.update(&pcm, preview, |w| speech::recognize(ctx, w))
                    && let Ok(value) = CString::new(text)
                {
                    let state = status.lock().unwrap();
                    if state.phase == Phase::Recording {
                        unsafe { show_draft(value.as_ptr()) }
                    }
                }
            }
            draft
        });
        let mut next = Duration::from_millis(2200);
        let recording = (|| {
            loop {
                let mut s = status.lock().unwrap();
                if s.phase == Phase::Cancelled {
                    return Err("Cancelled.");
                }
                if rec.failed.load(Relaxed) {
                    return Err("Microphone disconnected or input lost.");
                }
                if s.phase == Phase::Stopping || start.elapsed() >= Duration::from_secs(30) {
                    s.phase = Phase::Processing;
                    s.message = "Transcribing locally…";
                    break;
                }
                drop(s);
                if start.elapsed() >= next {
                    next = start.elapsed() + Duration::from_millis(750);
                    let _ = tx.try_send(rec.snapshot());
                }
                unsafe { indicator(rec.level.load(Relaxed) as i32) }
                std::thread::sleep(Duration::from_millis(40));
            }

            rec.stop()
        })();
        drop(tx);
        unsafe { indicator(if recording.is_ok() { -2 } else { -1 }) }
        let draft = job.join().map_err(|_| "Local recognition interrupted.")?;
        let pcm = recording?;
        if status.lock().unwrap().phase == Phase::Cancelled {
            return Err("Cancelled.");
        }
        draft.finish(&pcm, |w| speech::recognize(ctx, w))
    })
}
fn destination_error(code: i32) -> &'static str {
    match code {
        6 => "Enable VocalType in System Settings → Privacy & Security → Accessibility.",
        7 => "Focus the Codex draft in Apple Terminal or a writable TextEdit document.",
        8 => "Secure input or Mac event permissions blocked typing.",
        9 => {
            "Terminal tab unavailable. Allow VocalType to control Terminal in Privacy & Security → Automation."
        }
        10 => "Codex was not verified as the foreground process in this tab.",
        _ => "Could not confirm the original destination. Review your text here.",
    }
}
fn finish(s: &mut Status, result: speech::Result<String>, insert: impl FnOnce(&str) -> i32) {
    if s.phase == Phase::Idle {
        return;
    }
    s.message = if s.phase == Phase::Cancelled {
        "Cancelled."
    } else {
        match result {
            Err(e) => e,
            Ok(text) => {
                let outcome = if text
                    .chars()
                    .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
                {
                    5
                } else {
                    insert(&text)
                };
                if outcome != 1 {
                    s.result = text;
                }
                match outcome {
                    1 => "Inserted into TextEdit.",
                    2 => "Typing sent to Codex. Check the draft before sending.",
                    3 => "Insertion may be partial. Check the destination before copying.",
                    4 => "Preview ready. Use a shortcut in the destination to dictate directly.",
                    5 => "Multiple lines or control characters. Review before copying.",
                    code => destination_error(code),
                }
            }
        }
    };
    s.phase = Phase::Idle;
}
fn worker(control: Control, rx: mpsc::Receiver<Mode>, path: std::path::PathBuf) {
    whisper_rs::install_logging_hooks();
    let ctx = match speech::load(&path, false) {
        Ok(ctx) => ctx,
        Err(e) => {
            let mut s = control.status.lock().unwrap();
            s.phase = Phase::Unavailable;
            s.message = e;
            return;
        }
    };
    {
        let mut s = control.status.lock().unwrap();
        s.phase = Phase::Idle;
        s.message = "Ready for dictation.";
    }
    while let Ok(mode) = rx.recv() {
        let result = session(mode, &control.status, &ctx);
        unsafe { indicator(-1) }
        let mut s = control.status.lock().unwrap();
        finish(&mut s, result, |text| {
            if mode == Mode::Preview {
                4
            } else {
                CString::new(text).map_or(0, |t| unsafe { commit_text(t.as_ptr()) })
            }
        });
        unsafe { commit_text(std::ptr::null()) };
        if mode != Mode::Preview && !s.result.is_empty() && !s.message.starts_with("Typing sent") {
            let message = CString::new(s.message).unwrap();
            unsafe { notice(message.as_ptr()) }
        }
    }
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--check-focus") {
        match unsafe { diagnose() } {
            1 => println!("TextEdit destination verified."),
            2 => println!("Terminal Codex destination verified."),
            code => {
                eprintln!("{}", destination_error(code));
                std::process::exit(1)
            }
        }
        return;
    }
    let (tx, rx) = mpsc::sync_channel(1);
    let c = Control {
        status: Arc::new(Mutex::new(Status {
            message: "Loading Whisper Base…",
            shortcuts: true,
            ..Default::default()
        })),
        tx,
    };
    tauri::Builder::default()
        .manage(c.clone())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![status, action])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(move |app| {
            let menu = MenuBuilder::new(app)
                .text("show", "Open VocalType")
                .text("toggle", "Start / stop")
                .text("cancel", "Cancel dictation")
                .separator()
                .quit()
                .build()?;
            let tray = c.clone();
            TrayIconBuilder::new()
                .title("VT")
                .menu(&menu)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "toggle" => tray.press(Mode::Preview),
                    "cancel" => tray.cancel(),
                    _ => (),
                })
                .build(app)?;
            for (i, key) in [
                "Control+Alt+Space",
                "Control+Alt+KeyD",
                "Control+Alt+KeyX",
                "Control+Alt+KeyP",
            ]
            .iter()
            .enumerate()
            {
                if i == 3 && std::env::var_os("VOCALTYPE_PROBE").is_none() {
                    continue;
                }
                let key_control = c.clone();
                if app
                    .global_shortcut()
                    .on_shortcut(*key, move |_, _, e| {
                        key_control.shortcut(i, e.state() == ShortcutState::Pressed)
                    })
                    .is_err()
                {
                    c.status.lock().unwrap().shortcuts = false;
                }
            }
            let path = app.path().app_data_dir()?.join("ggml-base.bin");
            std::thread::spawn(move || worker(c, rx, path));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Unable to start VocalType");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_and_duplicates() {
        let mut s = Status {
            phase: Phase::Cancelled,
            ..Default::default()
        };
        finish(&mut s, Ok("late".into()), |_| panic!());
        finish(&mut s, Ok("duplicate".into()), |_| panic!());
        assert!(s.result.is_empty());
    }
    #[test]
    fn hold_release_ignores_repeats() {
        let (tx, _rx) = mpsc::sync_channel(1);
        let c = Control {
            tx,
            status: Arc::new(Mutex::new(Status {
                hold: true,
                phase: Phase::Recording,
                keys: [true, false, false, false],
                ..Default::default()
            })),
        };
        c.shortcut(0, true);
        assert!(c.status.lock().unwrap().phase == Phase::Recording);
        c.shortcut(0, false);
        assert!(c.status.lock().unwrap().phase == Phase::Stopping);
    }
    #[test]
    fn recovery() {
        let mut s = Status {
            phase: Phase::Processing,
            ..Default::default()
        };
        finish(&mut s, Ok("Café".into()), |_| 0);
        assert_eq!(s.result, "Café");
    }
    #[test]
    fn terminal_keeps_recovery_and_never_retries() {
        for outcome in [2, 3] {
            let mut s = Status {
                phase: Phase::Processing,
                ..Default::default()
            };
            finish(&mut s, Ok("draft".into()), |_| outcome);
            finish(&mut s, Ok("again".into()), |_| panic!());
            assert_eq!(s.result, "draft");
        }
    }
    #[test]
    fn failed_verification_preserves_text_and_reason() {
        for code in 6..=10 {
            let mut s = Status {
                phase: Phase::Processing,
                ..Default::default()
            };
            finish(&mut s, Ok("draft".into()), |_| code);
            assert_eq!(s.result, "draft");
            assert_eq!(s.message, destination_error(code));
        }
    }
    #[test]
    fn controls() {
        let mut s = Status {
            phase: Phase::Processing,
            ..Default::default()
        };
        for text in ["a\rb", "a\nb", "\u{1b}", "a\u{2028}b", "\u{2029}"] {
            s.phase = Phase::Processing;
            finish(&mut s, Ok(text.into()), |_| panic!());
            assert_eq!(s.result, text);
        }
    }
}
