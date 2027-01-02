//! Linux: the window runs as the user, a small root service does the networking.
mod bubble;
mod client;
mod desktop;
mod service;
mod tunnel;

pub use client::{disconnect, drop_key, has_key, run_engine, store_key};
pub use desktop::{acquire_single_instance, own_title_bar, pick_exe, pick_logo, protect, running_apps, set_auto_start, unprotect, Tray, TrayEvent};
pub use service::daemon;
pub use tunnel::{network_up, traffic, unblock, Session};

pub const SOCKET: &str = "/run/mininord.sock";

/// What the service sends the window.
#[derive(serde::Serialize, serde::Deserialize)]
// One at a time over a socket, so the size difference costs nothing.
#[allow(clippy::large_enum_variant)]
pub enum Reply {
    Status(crate::engine::Status, Option<String>),
    /// A password was needed: the settings that still apply, and why.
    Refused(crate::config::Settings, String),
    /// Whether the service holds an account key.
    SignedIn(bool),
}

/// Only root has anything to remove (package removal runs `--cleanup`); the
/// service also cleans up when it starts.
pub fn cleanup_leftovers(_: bool) {
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        tunnel::remove_leftovers();
    }
}
