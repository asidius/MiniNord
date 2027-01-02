//! Everything that talks to Windows.
pub mod firewall;
pub mod split;
pub mod system;
pub mod bubble;
mod tray;
pub mod tunnel;

pub use system::{hand_over, acquire_single_instance, admin_only, drop_key, has_key, store_key, pick_exe, pick_logo, protect, running_apps, set_auto_start, unprotect};
pub use tray::{Tray, TrayEvent};
pub use tunnel::{cleanup_leftovers, network_up, traffic, unblock, Session};

pub use crate::engine::run as run_engine;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn check(code: u32, what: &str) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("{what} failed (0x{code:08x})"))
    }
}

pub fn last_error(what: &str) -> String {
    format!("{what} failed (0x{:08x})", unsafe { windows_sys::Win32::Foundation::GetLastError() })
}

/// Asked of the kernel directly, so nothing has to be started.
pub fn version() -> String {
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(info: *mut OSVERSIONINFOW) -> i32;
    }
    // SAFETY: a zeroed struct of the size it states.
    let mut v: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
    v.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
    if unsafe { RtlGetVersion(&mut v) } != 0 {
        return "Windows".into();
    }
    format!("Windows {}.{}.{}", v.dwMajorVersion, v.dwMinorVersion, v.dwBuildNumber)
}

/// Libraries asked for by name come from Windows only, never from the folder
/// the program was started in.
pub fn harden() {
    use windows_sys::Win32::System::LibraryLoader::*;
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_USER_DIRS) };
}

// Both folders come from Windows itself. Environment variables such as
// SystemRoot can be overridden by any program running as the user, which would
// hand it this app's administrator rights.

pub fn system32() -> std::path::PathBuf {
    let mut buf = [0u16; 260];
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return r"C:\Windows\System32".into();
    }
    String::from_utf16_lossy(&buf[..n]).into()
}

fn program_files() -> std::path::PathBuf {
    use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath}};
    unsafe {
        let mut p: *mut u16 = std::ptr::null_mut();
        let ok = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, std::ptr::null_mut(), &mut p) == 0;
        let path = (ok && !p.is_null()).then(|| {
            let len = (0..).take_while(|&i| *p.add(i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
        });
        CoTaskMemFree(p.cast());
        path.unwrap_or_else(|| r"C:\Program Files".into()).into()
    }
}

/// Admin-only folder for the drivers and the auto-start copy of the app.
pub fn install_dir() -> std::path::PathBuf {
    program_files().join("MiniNord")
}

/// Write an embedded file into the install folder unless it is already identical.
pub fn extract(name: &str, data: &[u8]) -> Result<std::path::PathBuf, String> {
    let path = install_dir().join(name);
    if std::fs::read(&path).map(|d| d == data).unwrap_or(false) {
        return Ok(path);
    }
    std::fs::create_dir_all(install_dir()).map_err(|e| format!("Can't create install folder: {e}"))?;
    std::fs::write(&path, data).map_err(|e| format!("Can't write {name}: {e}"))?;
    Ok(path)
}

/// The taskbar and shortcuts use the icon built into the exe.
pub fn own_title_bar() {}
