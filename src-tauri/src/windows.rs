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
