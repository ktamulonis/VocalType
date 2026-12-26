#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod audio;
mod cleanup;
mod live;
mod speech;
#[cfg(windows)]
mod windows;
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
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::capture;
#[cfg(not(target_os = "macos"))]
mod tray;
#[cfg(not(target_os = "linux"))]
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
#[cfg(not(target_os = "macos"))]
use tray::indicator;

unsafe extern "C" {
    fn copy_result(s: *const c_char) -> bool;
    fn open_accessibility();
    fn trusted(prompt: bool) -> bool;
    fn microphone(prompt: bool) -> bool;
    #[cfg(target_os = "macos")]
    fn diagnose() -> i32;
    #[cfg(not(target_os = "linux"))]
    fn capture() -> bool;
    fn commit_text(s: *const c_char) -> i32;
    #[cfg(target_os = "macos")]
    fn show_draft(text: *const c_char);
    #[cfg(target_os = "macos")]
    fn indicator(level: i32);
    #[cfg(target_os = "macos")]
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
    windows: bool,
    english: bool,
    linux: bool,
    #[cfg(target_os = "linux")]
    bindings: String,
    phase: Phase,
    message: &'static str,
    result: String,
    #[serde(skip)]
    raw: String,
    original: bool,
    cleanup: &'static str,
    note: &'static str,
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
    #[cfg(not(target_os = "macos"))]
    Install,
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
                s.raw.clear();
                s.note = "";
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
        let ready = s.phase == Phase::Idle && (cfg!(target_os = "linux") || s.shortcuts);
        eprintln!(
            "WebView IPC active. Ready = {ready}, shortcuts = {}",
            s.shortcuts
        );
        #[cfg(windows)]
        let ready = ready
            && (std::env::var_os("VT_BENCHMARK").is_none()
                || windows::accelerated_build() == std::env::var_os("VOCALTYPE_GENERIC").is_none());
        app.exit(if ready { 0 } else { 1 });
    }
    Status {
        windows: cfg!(windows),
        english: s.english,
        #[cfg(target_os = "linux")]
        bindings: linux::bindings(),
        linux: cfg!(target_os = "linux"),
        phase: s.phase,
        message: s.message,
        result: s.result.clone(),
        original: !s.raw.is_empty(),
        cleanup: s.cleanup,
        note: s.note,
        shortcuts: s.shortcuts,
        preview: s.preview,
        mic: unsafe { microphone(false) },
        access: unsafe { trusted(false) },
        ..Default::default()
    }
}
#[tauri::command]
fn action(app: tauri::AppHandle, control: State<Control>, name: String) {
    match name.as_str() {
        #[cfg(target_os = "linux")]
        "bind" => linux::ready(),
        #[cfg(not(target_os = "macos"))]
        "install-base" => {
            let mut s = control.status.lock().unwrap();
            if s.phase == Phase::Unavailable && control.tx.try_send(Mode::Install).is_ok() {
                s.phase = Phase::Loading;
                s.message = "Downloading and verifying Whisper Base…";
            }
        }
        "english" | "automatic" => {
            let mut s = control.status.lock().unwrap();
            if matches!(s.phase, Phase::Idle | Phase::Unavailable) {
                s.english = name == "english";
                if let Ok(dir) = app.path().app_data_dir() {
                    let _ = std::fs::create_dir_all(&dir);
                    if std::fs::write(dir.join("language"), name).is_err() {
                        s.note = "Language applies until you quit.";
                    }
                }
            }
        }
        "mic" => {
            unsafe { microphone(true) };
        }
        "settings" => unsafe { open_accessibility() },
        "access" => {
            unsafe { trusted(true) };
        }
        "raw" | "light" | "balanced" => {
            let mut s = control.status.lock().unwrap();
            if s.phase == Phase::Idle {
                s.cleanup = match name.as_str() {
                    "light" => "1.7",
                    "balanced" => "4",
                    _ => "",
                };
                s.note = "";
            }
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
                s.message = "Select the text and copy it manually."
            }
        }
        "dismiss" => {
            let mut s = control.status.lock().unwrap();
            s.result.clear();
            s.raw.clear();
            s.note = "";
        }
        "restore" => {
            let mut s = control.status.lock().unwrap();
            if !s.raw.is_empty() {
                s.result = std::mem::take(&mut s.raw);
                s.note = "Original transcript";
            }
        }
        _ => (),
    }
}
fn session(
    mode: Mode,
    status: &Mutex<Status>,
    ctx: &whisper_rs::WhisperContext,
) -> speech::Result<String> {
    if mode != Mode::Preview {
        let _captured = unsafe { capture() };
        #[cfg(target_os = "macos")]
        if !_captured && !unsafe { trusted(false) } {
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
    let english = status.lock().unwrap().english;
    let preview = status.lock().unwrap().preview;
    std::thread::scope(|scope| {
        // No backlog. Skip a snapshot whenever the decoder is still busy.
        let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(0);
        let job = scope.spawn(move || {
            let mut draft = live::Draft::default();
            for pcm in rx {
                if let Some(text) =
                    draft.update(&pcm, preview, |w| speech::recognize(ctx, w, english))
                    && let Ok(value) = CString::new(text)
                {
                    let state = status.lock().unwrap();
                    if state.phase == Phase::Recording {
                        #[cfg(target_os = "macos")]
                        unsafe {
                            show_draft(value.as_ptr())
                        }
                        #[cfg(not(target_os = "macos"))]
                        let _ = value;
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
        draft.finish(&pcm, |w| speech::recognize(ctx, w, english))
    })
}
fn destination_error(code: i32) -> &'static str {
    match code {
        13 => "No verified editable caret. Copy the result here.",
        6 => "Enable VocalType in System Settings → Privacy & Security → Accessibility.",
        7 => "Focus a supported editor, browser field or Terminal Codex draft.",
        11 => "Editor field unavailable or protected. Review your text in VT.",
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
                if !matches!(outcome, 1 | 12) {
                    s.result = text;
                }
                match outcome {
                    1 => "Inserted into the focused document.",
                    14 => "Insertion requested. Check the destination before copying.",
                    12 => "Inserted into the focused field.",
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
    #[cfg(not(target_os = "macos"))]
    let ctx = loop {
        if let Ok(ctx) = speech::load(&path, false) {
            break ctx;
        }
        {
            let mut s = control.status.lock().unwrap();
            s.phase = Phase::Unavailable;
            s.message = "Whisper Base missing or invalid. Check your connection or import the model offline.";
        }
        if !matches!(rx.recv(), Ok(Mode::Install)) {
            return;
        }
        #[cfg(windows)]
        windows::download(&path);
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("/usr/bin/vocaltype-model")
            .arg("base")
            .status();
    };
    #[cfg(target_os = "macos")]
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
        #[cfg(windows)]
        {
            s.message = if windows::accelerated_build() {
                "Ready for dictation · AVX2"
            } else {
                "Ready for dictation · Standard CPU"
            };
        }
    }
    #[cfg(target_os = "linux")]
    linux::on_main(linux::ready);
    let mut cleaner = cleanup::Cleaner::default();
    loop {
        let mode = match rx.recv_timeout(Duration::from_secs(300)) {
            Ok(mode) => mode,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                cleaner = cleanup::Cleaner::default();
                continue;
            }
            Err(_) => break,
        };
        let profile = control.status.lock().unwrap().cleanup;
        if profile.is_empty() {
            cleaner = cleanup::Cleaner::default();
        }
        let mut result = session(mode, &control.status, &ctx);
        if !profile.is_empty()
            && mode != Mode::Probe
            && let Ok(raw) = &result
        {
            unsafe { indicator(-3) }
            control.status.lock().unwrap().message = if cfg!(target_os = "linux") {
                "Cleaning locally on CPU… Cancel to discard."
            } else {
                "Cleaning up locally…"
            };
            let clean = cleaner.clean(path.parent().unwrap(), profile, raw, || {
                control.status.lock().unwrap().phase == Phase::Cancelled
            });
            let mut s = control.status.lock().unwrap();
            if s.phase != Phase::Cancelled {
                if let Some((text, backend)) = clean {
                    s.raw = raw.clone();
                    s.note = if backend == "metal" {
                        "Clean · Metal"
                    } else {
                        "Clean · CPU"
                    };
                    result = Ok(text);
                } else {
                    s.note = "Used raw text. Cleanup unavailable or edit rejected.";
                }
            }
        }
        unsafe { indicator(-1) }
        let control = control.clone();
        let complete = move || {
            let mut s = control.status.lock().unwrap();
            finish(&mut s, result, |text| {
                if mode == Mode::Preview {
                    4
                } else {
                    CString::new(text).map_or(0, |t| unsafe { commit_text(t.as_ptr()) })
                }
            });
            unsafe { commit_text(std::ptr::null()) };
            #[cfg(not(target_os = "macos"))]
            if !s.result.is_empty() && !s.message.starts_with("Insertion requested") {
                drop(s);
                tray::present();
            }
            #[cfg(target_os = "macos")]
            if mode != Mode::Preview
                && !s.result.is_empty()
                && !s.message.starts_with("Typing sent")
            {
                let message = CString::new(s.message).unwrap();
                unsafe { notice(message.as_ptr()) }
            }
        };
        #[cfg(target_os = "linux")]
        linux::on_main(complete);
        #[cfg(not(target_os = "linux"))]
        complete();
    }
}
fn main() {
    #[cfg(target_os = "linux")]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--draft")) {
        if let Err(e) = linux::draft() {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(windows)]
    windows::dispatch();
    // A fixed, non-recording integration test of both bundled runtimes.
    if std::env::args().nth(1).as_deref() == Some("--check-clean") {
        #[cfg(target_os = "linux")]
        let dir = std::env::var_os("XDG_DATA_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join(".local/share")
            })
            .join("com.ktamulonis.vocaltype");
        #[cfg(target_os = "macos")]
        let dir = std::path::PathBuf::from(std::env::var_os("HOME").unwrap())
            .join("Library/Application Support/com.ktamulonis.vocaltype");
        whisper_rs::install_logging_hooks();
        #[cfg(windows)]
        let dir = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap())
            .join("com.ktamulonis.vocaltype");
        let _whisper =
            speech::load(&dir.join("ggml-base.bin"), false).expect("Whisper model unavailable");
        let mut cleaner = cleanup::Cleaner::default();
        for size in ["1.7", "4"] {
            for _ in 0..2 {
                let started = Instant::now();
                let (text, backend) = cleaner
                    .clean(&dir, size, "I do not approve the $1,250 invoice", || false)
                    .expect("cleanup failed");
                assert!(text.contains("not") && text.contains("$1,250"));
                println!(
                    "Verified {size}B {backend} with Whisper resident in {} ms",
                    started.elapsed().as_millis()
                );
            }
        }
        return;
    }
    #[cfg(target_os = "macos")]
    if std::env::args().nth(1).as_deref() == Some("--check-focus") {
        match unsafe { diagnose() } {
            1 => println!("Document destination verified."),
            14 => println!("Studio text area verified."),
            12 => println!("Editor field verified."),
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
            shortcuts: !cfg!(target_os = "linux"),
            ..Default::default()
        })),
        tx,
    };
    let app = tauri::Builder::default().manage(c.clone());
    #[cfg(not(target_os = "linux"))]
    let app = app.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    app.invoke_handler(tauri::generate_handler![status, action])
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
            let builder = TrayIconBuilder::with_id("status");
            #[cfg(not(target_os = "macos"))]
            let builder = builder.icon(app.default_window_icon().unwrap().clone());
            builder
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
            #[cfg(target_os = "linux")]
            linux::setup(app.handle());
            #[cfg(windows)]
            let _ = tray::APP.set(app.handle().clone());
            #[cfg(not(target_os = "linux"))]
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
            let dir = app.path().app_data_dir()?;
            c.status.lock().unwrap().english =
                std::fs::read_to_string(dir.join("language")).is_ok_and(|v| v == "english");
            let path = dir.join("ggml-base.bin");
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
    fn unconfirmed_delivery_keeps_recovery_and_never_retries() {
        for outcome in [2, 3, 13, 14] {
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
    fn web_editor_success_is_committed_only_once() {
        let mut s = Status {
            phase: Phase::Processing,
            ..Default::default()
        };
        finish(&mut s, Ok("Café 🌱".into()), |_| 12);
        assert_eq!(s.message, "Inserted into the focused field.");
        assert!(s.result.is_empty());
        finish(&mut s, Ok("duplicate".into()), |_| panic!());
    }
    #[test]
    fn failed_verification_preserves_text_and_reason() {
        for code in 6..=11 {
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
