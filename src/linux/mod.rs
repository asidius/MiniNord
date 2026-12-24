//! Linux: the window runs as the user, a small root service does the networking.
mod client;
mod desktop;
mod service;
mod tunnel;

pub use client::run_engine;
pub use desktop::{acquire_single_instance, pick_exe, pick_logo, protect, running_apps, set_auto_start, unprotect, Tray, TrayEvent};
pub use service::daemon;
pub use tunnel::{unblock, Session};

pub const SOCKET: &str = "/run/mininord.sock";

/// Only root has anything to remove (package removal runs `--cleanup`); the
/// service also cleans up when it starts.
pub fn cleanup_leftovers() {
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        tunnel::remove_leftovers();
    }
}
