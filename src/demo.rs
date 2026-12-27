//! Non-Windows stand-in so the UI can be run and screenshotted on Linux.
//! It never touches the network.
use crate::{config::Settings, nord::Server};

pub use crate::engine::run as run_engine;

#[derive(Clone, Copy)]
#[allow(dead_code)] // some only happen on Windows
pub enum TrayEvent {
    Open,
    Toggle,
    Quit,
    Connect,
    Shutdown,
    Pick(usize),
    Pause(u32),
    Resume,
}
pub struct Tray;
impl Tray {
    pub fn new(_: impl Fn(TrayEvent) + 'static) -> Tray {
        Tray
    }
    pub fn set(&self, _: crate::icon::Mood, _: bool, _: &str) {}
    pub fn reload_icons(&self) {}
    pub fn offer_update(&self, _: &str) {}
    pub fn set_menu(&self, _: crate::config::TrayMenu) {}
    pub fn set_quiet(&self, _: bool) {}
}
pub struct Session {
    pub warning: Option<String>,
}
impl Session {
    pub fn connect(_: &Server, _: &str, _: &Settings, _: &mut bool) -> Result<Session, String> {
        Ok(Session { warning: None })
    }
    pub fn set_split(&mut self, _: &[String]) -> Result<(), String> {
        Ok(())
    }
    pub fn healthy(&mut self) -> bool {
        true
    }
}
pub fn unblock() {}
pub fn network_up() -> bool { true }
pub fn traffic() -> Option<(u64, u64)> {
    Some((187_400_000, 12_600_000))
}
pub fn cleanup_leftovers(_: bool) {}
pub fn has_key() -> bool {
    crate::config::load_key().is_some()
}
pub fn store_key(key: &str, _: &std::sync::mpsc::Sender<crate::engine::Command>) -> Result<(), String> {
    crate::config::save_key(key)
}
pub fn drop_key(_: &std::sync::mpsc::Sender<crate::engine::Command>) {
    crate::config::forget_key();
}
pub fn acquire_single_instance() -> bool {
    true
}
pub fn set_taskbar_hidden(_: bool) {}
pub fn set_win_launcher(_: bool) {}
pub fn set_auto_start(_: bool) -> Result<(), String> {
    Ok(())
}
pub fn protect(d: &[u8]) -> Option<Vec<u8>> {
    Some(d.to_vec())
}
pub fn unprotect(d: &[u8]) -> Option<Vec<u8>> {
    Some(d.to_vec())
}
pub fn pick_exe() -> Option<String> {
    None
}
pub fn pick_logo() -> Option<String> {
    None
}
pub fn running_apps() -> Vec<String> {
    vec![r"C:\Users\me\AppData\Local\Discord\app-1.0\Discord.exe".into(), r"C:\Program Files (x86)\Steam\steam.exe".into()]
}

pub fn app_icon(_style: u8) {}
pub fn own_title_bar() {}
