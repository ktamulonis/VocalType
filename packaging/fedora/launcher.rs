// This process always uses baseline x86-64. Never load accelerated code before detection.
use std::{env, os::unix::process::CommandExt, process::Command};

fn optimized() -> bool {
    is_x86_feature_detected!("avx")
        && is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("fma")
        && is_x86_feature_detected!("f16c")
        && is_x86_feature_detected!("bmi2")
        && is_x86_feature_detected!("sse4.2")
}

fn main() {
    let variant = if optimized() && env::var_os("VOCALTYPE_GENERIC").is_none() {
        "avx2"
    } else {
        "generic"
    };
    let mut argv = env::args_os().skip(1);
    if argv.next().as_deref() == Some(std::ffi::OsStr::new("--cpu")) {
        println!("{variant}");
        return;
    }
    let mut app = Command::new(format!("/usr/libexec/vocaltype/vocal-type-{variant}"));
    // Work around the Fedora 44 WebKitGTK accessibility crash in this process tree only.
    if env::var_os("NO_AT_BRIDGE").is_none()
        && env::var_os("VOCALTYPE_NATIVE_ACCESSIBILITY").is_none()
    {
        app.env("NO_AT_BRIDGE", "1");
    }
    let error = app.args(env::args_os().skip(1)).exec();
    eprintln!("Cannot start VocalType ({variant}): {error}");
    std::process::exit(1);
}
