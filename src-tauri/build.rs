fn main() {
    println!("cargo:rerun-if-changed=mac.m");
    cc::Build::new()
        .file("mac.m")
        .flag("-fobjc-arc")
        .compile("mac");
    for framework in ["AppKit", "ApplicationServices", "AVFoundation"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    tauri_build::build();
}
