fn main() {
    println!("cargo:rerun-if-changed=mac.m");
    println!("cargo:rerun-if-changed=terminal.h");
    cc::Build::new()
        .file("mac.m")
        .flag("-fobjc-arc")
        .compile("mac");
    for framework in ["AppKit", "ApplicationServices", "AVFoundation", "Carbon"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    tauri_build::build();
}
