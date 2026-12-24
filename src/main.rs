#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod app;
mod config;
#[cfg(not(windows))]
mod demo;
mod engine;
mod icon;
mod nord;
#[cfg_attr(not(windows), allow(dead_code))]
mod split_proto;
mod update;
#[cfg(windows)]
mod win;

#[cfg(not(windows))]
use demo as platform;
#[cfg(windows)]
use win as platform;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    // Used by the uninstaller.
    if has("--cleanup") {
        platform::cleanup_leftovers();
        let _ = platform::set_auto_start(false);
        return;
    }
    // After an update the previous copy may still be shutting down.
    let mut tries = if has("--updated") { 50 } else { 1 };
    while !platform::acquire_single_instance() {
        tries -= 1;
        if tries > 0 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        }
        return;
    }
    platform::cleanup_leftovers();
    if let Err(e) = app::run(has("--tray"), has("--connect")) {
        eprintln!("MiniNord: {e}");
        platform::unblock();
    }
}
