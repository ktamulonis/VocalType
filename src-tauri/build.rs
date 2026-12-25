fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "linux" {
        let mut c = cc::Build::new();
        for lib in ["gtk+-3.0", "atspi-2"] {
            c.includes(
                pkg_config::Config::new()
                    .cargo_metadata(false)
                    .probe(lib)
                    .unwrap()
                    .include_paths,
            );
        }
        println!("cargo:rerun-if-changed=linux.c");
        c.file("linux.c")
            .flag("-Wno-unused-parameter")
            .compile("linux");
        for lib in ["gtk+-3.0", "atspi-2"] {
            pkg_config::probe_library(lib).unwrap();
        }
    } else {
        println!("cargo:rerun-if-changed=mac.m");
        println!("cargo:rerun-if-changed=terminal.h");
        cc::Build::new()
            .file("mac.m")
            .flag("-fobjc-arc")
            .compile("mac");
        for framework in ["AppKit", "ApplicationServices", "AVFoundation", "Carbon"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
    tauri_build::build();
}
