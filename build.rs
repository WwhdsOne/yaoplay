use std::{fs, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-env-changed=PYTHON");
    let built = Command::new("bash")
        .arg("native/build.sh")
        .status()
        .expect("需要 bash");
    assert!(built.success(), "构建 libchiaki 失败");

    let mut native = cc::Build::new();
    for flag in fs::read_to_string("target/chiaki/cflags").unwrap().lines() {
        native.flag(flag);
    }
    // Resolve the same OpenSSL and curl as CMake before SDL's general Homebrew prefix.
    for flag in fs::read_to_string("target/chiaki/flags").unwrap().lines() {
        if let Some(path) = flag.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={path}");
        } else if let Some(lib) = flag.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={lib}");
        } else {
            panic!("未知链接参数 {flag}");
        }
    }
    for package in ["sdl2", "libavcodec", "libavutil"] {
        let lib = pkg_config::probe_library(package).expect("需要 SDL2 和 FFmpeg");
        native.includes(lib.include_paths);
    }
    native
        .file("native/pair.c")
        .file("native/player.c")
        .file("target/chiaki/src/lib/src/ffmpegdecoder.c")
        .compile("yao");
    println!("cargo:rustc-link-lib=framework=CoreServices");
}
