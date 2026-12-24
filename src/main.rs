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
#[cfg(windows)]
mod win;

#[cfg(not(windows))]
use demo as platform;
#[cfg(windows)]
use win as platform;

fn main() {
    if !platform::acquire_single_instance() {
        return;
    }
    platform::cleanup_leftovers();
    if let Err(e) = app::run(std::env::args().any(|a| a == "--tray")) {
        eprintln!("MiniNord: {e}");
        platform::unblock();
    }
}
