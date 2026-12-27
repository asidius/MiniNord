//! Keeps the Windows taskbar hidden while MiniNord runs. No injection: a small
//! thread hides Explorer's taskbar windows again whenever Windows shows them.
use super::{install_dir, wide};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread::JoinHandle;
use std::time::Duration;
use windows_sys::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static KEEPER: Mutex<Option<(Arc<AtomicBool>, JoinHandle<()>)>> = Mutex::new(None);

/// The auto-hide setting from before, kept on disk so a crash doesn't lose it.
fn saved() -> std::path::PathBuf {
    install_dir().join("taskbar_was")
}

fn bar_data() -> APPBARDATA {
    let mut data: APPBARDATA = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
    data
}

/// Auto-hide gives the taskbar's strip of the screen back to other windows.
fn set_state(state: u32) {
    let mut data = bar_data();
    data.lParam = state as _;
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut data) };
}

/// Explorer's taskbars only: other programs use the same window class for
/// their own trays.
fn show(command: i32) {
    unsafe {
        let mut explorer = 0;
        GetWindowThreadProcessId(GetShellWindow(), &mut explorer);
        for class in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
            let class = wide(class);
            let mut window = std::ptr::null_mut();
            loop {
                window = FindWindowExW(std::ptr::null_mut(), window, class.as_ptr(), std::ptr::null());
                if window.is_null() {
                    break;
                }
                let mut pid = 0;
                GetWindowThreadProcessId(window, &mut pid);
                let visible = IsWindowVisible(window) != 0;
                if pid == explorer && visible == (command == SW_HIDE) {
                    ShowWindow(window, command);
                }
            }
        }
    }
}

pub fn set_taskbar_hidden(hidden: bool) {
    let mut keeper = KEEPER.lock().unwrap_or_else(|e| e.into_inner());
    if hidden {
        if keeper.is_some() {
            return;
        }
        if !saved().exists() {
            let was = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut bar_data()) } as u32;
            let _ = std::fs::create_dir_all(install_dir());
            let _ = std::fs::write(saved(), if was & ABS_AUTOHIDE != 0 { "1" } else { "0" });
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::spawn(move || {
            while !stopped.load(Ordering::Relaxed) {
                set_state_if_needed();
                show(SW_HIDE);
                std::thread::park_timeout(Duration::from_millis(500));
            }
        });
        *keeper = Some((stop, thread));
    } else {
        if let Some((stop, thread)) = keeper.take() {
            stop.store(true, Ordering::Relaxed);
            thread.thread().unpark();
            let _ = thread.join();
        }
        // Without the note there is nothing of ours to undo.
        if let Ok(was) = std::fs::read_to_string(saved()) {
            show(SW_SHOWNA);
            set_state(if was == "1" { ABS_AUTOHIDE } else { 0 });
            let _ = std::fs::remove_file(saved());
        }
    }
}

/// A restarted Explorer can come back without auto-hide.
fn set_state_if_needed() {
    if unsafe { SHAppBarMessage(ABM_GETSTATE, &mut bar_data()) } as u32 & ABS_AUTOHIDE == 0 {
        set_state(ABS_AUTOHIDE);
    }
}
