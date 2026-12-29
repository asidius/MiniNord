#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(feature = "demo", allow(dead_code, unused_imports))]

mod anim;
mod app;
mod clock;
mod log;
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
mod bubble;
mod config;
#[cfg(feature = "demo")]
mod demo;
#[cfg(all(target_os = "linux", not(feature = "demo")))]
mod linux;
mod engine;
mod icon;
mod mini;
mod nord;
#[cfg_attr(not(windows), allow(dead_code))]
mod split_proto;
mod story;
mod update;
#[cfg(windows)]
mod win;

#[cfg(feature = "demo")]
use demo as platform;
#[cfg(all(target_os = "linux", not(feature = "demo")))]
use linux as platform;
#[cfg(windows)]
use win as platform;

fn main() {
    #[cfg(windows)]
    win::harden();
    let args: Vec<String> = std::env::args().collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    #[cfg(windows)]
    if win::hand_over(&args) {
        return;
    }
    // The root service that does the networking on Linux.
    #[cfg(all(target_os = "linux", not(feature = "demo")))]
    if has("--daemon") {
        if let Err(e) = linux::daemon() {
            eprintln!("mininordd: {e}");
            std::process::exit(1);
        }
        return;
    }
    // Run through pkexec by the Update button.
    #[cfg(target_os = "linux")]
    if has("--self-update") {
        if let Err(e) = update::self_update() {
            eprintln!("MiniNord: {e}");
            std::process::exit(1);
        }
        return;
    }
    // Used by the uninstaller.
    if has("--cleanup") {
        platform::cleanup_leftovers(false);
        let _ = platform::set_auto_start(false);
        return;
    }
    // After an update the previous copy may still be shutting down.
    let mut tries = if has("--updated") { 300 } else { 1 };
    while !platform::acquire_single_instance() {
        tries -= 1;
        if tries > 0 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        }
        return;
    }
    // No window to tell. On Linux the service may still hold the tunnel up.
    if has("--disconnect") {
        #[cfg(all(target_os = "linux", not(feature = "demo")))]
        if let Err(e) = linux::disconnect() {
            eprintln!("MiniNord: {e}");
            std::process::exit(1);
        }
        return;
    }
    // Don't lift a block that the connection about to be made will replace.
    let settings = config::load();
    let hold = settings.kill_switch && (settings.auto_connect || has("--connect")) && platform::has_key();
    platform::cleanup_leftovers(hold);
    if let Err(e) = app::run(has("--tray"), has("--connect")) {
        // The kill switch stays on, as after a crash; opening again lifts it.
        eprintln!("MiniNord: {e}");
    }
}
