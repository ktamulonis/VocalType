use sha2::{Digest, Sha256};
use std::{os::windows::process::CommandExt, path::Path, process::Command};

// Only reached through the explicit download button. Preserve any old model
// until the pinned replacement has been verified.
pub fn download(path: &Path) {
    let Some(dir) = path.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let temp = dir.join(format!("base-{}.tmp", std::process::id()));
    let Some(root) = std::env::var_os("SystemRoot") else {
        return;
    };
    let curl = Path::new(&root).join("System32/curl.exe");
    let ok=Command::new(curl).creation_flags(0x08000000)
        .args(["-q","-fsSL","--proto","=https","--retry","2","--max-time","300","--output"])
        .arg(&temp).arg("https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base.bin")
        .status().is_ok_and(|s|s.success());
    if ok
        && let Ok(bytes) = std::fs::read(&temp)
        && format!("{:x}", Sha256::digest(&bytes)) == crate::speech::BASE_HASH
    {
        let _ = std::fs::rename(&temp, path);
    }
    let _ = std::fs::remove_file(temp);
}

// Only the baseline executable launches a sibling. Detect OS support for
// extended registers as well as the instruction sets used by /arch:AVX2.
pub fn accelerated_build() -> bool {
    option_env!("GGML_AVX2") == Some("ON")
}

pub fn dispatch() {
    if accelerated_build() || std::env::var_os("VOCALTYPE_GENERIC").is_some() {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("avx")
        && is_x86_feature_detected!("fma")
        && is_x86_feature_detected!("f16c")
        && is_x86_feature_detected!("bmi1")
        && is_x86_feature_detected!("bmi2")
        && is_x86_feature_detected!("sse4.2")
        && is_x86_feature_detected!("lzcnt")
        && is_x86_feature_detected!("popcnt")
        && let Ok(exe) = std::env::current_exe()
        && let Ok(mut child) = Command::new(exe.with_file_name("vocal-type-avx2.exe"))
            .args(std::env::args_os().skip(1))
            .spawn()
    {
        // Never retry after a running process exits. It may have already typed.
        std::process::exit(child.wait().ok().and_then(|s| s.code()).unwrap_or(1));
    }
}
