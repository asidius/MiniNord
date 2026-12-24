use std::{env, path::PathBuf, process::Command};

fn main() {
    slint_build::compile_with_config("ui/main.slint", slint_build::CompilerConfiguration::new().with_style("fluent-dark".into())).unwrap();
    println!("cargo:rerun-if-changed=assets");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    // Embed the manifest (run as administrator, needed for drivers and firewall).
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("app.o");
    let windres = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    let ok = Command::new(windres).args(["--include-dir", "assets", "assets/app.rc", "-O", "coff", "-o"]).arg(&out).status();
    assert!(ok.map(|s| s.success()).unwrap_or(false), "windres failed");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
