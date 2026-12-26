//! DPAPI, auto start, single instance, file picker, running apps.
use super::{extract, install_dir, wide};
use std::{ffi::c_void, os::windows::process::CommandExt, ptr::null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Cryptography::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn crypt(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    unsafe {
        let ok = if protect {
            CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as *mut c_void);
        Some(v)
    }
}

pub fn protect(d: &[u8]) -> Option<Vec<u8>> {
    crypt(d, true)
}
pub fn unprotect(d: &[u8]) -> Option<Vec<u8>> {
    crypt(d, false)
}

pub fn flush_dns() {
    let exe = super::system32().join("ipconfig.exe");
    let _ = std::process::Command::new(exe).arg("/flushdns").stdout(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW).status();
}

/// A folder that only administrators and Windows can open. The rights are set
/// before anything is written into it.
pub fn admin_only(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Can't create a private folder: {e}"))?;
    let ok = std::process::Command::new(super::system32().join("icacls.exe"))
        .arg(dir)
        .args(["/inheritance:r", "/grant:r", "*S-1-5-18:(OI)(CI)F", "*S-1-5-32-544:(OI)(CI)F"])
        .stdout(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success());
    ok.then_some(()).ok_or_else(|| "Windows couldn't lock the key folder".into())
}

pub fn has_key() -> bool {
    crate::config::load_key().is_some()
}

pub fn store_key(key: &str, _: &std::sync::mpsc::Sender<crate::engine::Command>) -> Result<(), String> {
    crate::config::save_key(key)
}

pub fn drop_key(_: &std::sync::mpsc::Sender<crate::engine::Command>) {
    crate::config::forget_key();
}

fn schtasks(args: &[&str]) -> bool {
    let exe = super::system32().join("schtasks.exe");
    std::process::Command::new(exe).args(args).creation_flags(CREATE_NO_WINDOW).status().map(|s| s.success()).unwrap_or(false)
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// A logon task runs the app elevated without a UAC prompt. It points at a copy
/// in Program Files so that nothing unprivileged can swap the program.
pub fn set_auto_start(on: bool) -> Result<(), String> {
    if !on {
        schtasks(&["/Delete", "/TN", "MiniNord", "/F"]);
        return Ok(());
    }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let target = install_dir().join("MiniNord.exe");
    if me != target {
        extract("MiniNord.exe", &std::fs::read(&me).map_err(|e| e.to_string())?)?;
    }
    let user = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    let task = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<Triggers><LogonTrigger><UserId>{u}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="a"><UserId>{u}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
<Settings><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy></Settings>
<Actions Context="a"><Exec><Command>{c}</Command><Arguments>--tray</Arguments></Exec></Actions>
</Task>"#,
        u = xml(&user),
        c = xml(&target.to_string_lossy())
    );
    let file = install_dir().join("task.xml");
    let bytes: Vec<u8> = std::iter::once(0xfeff_u16).chain(task.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
    let ok = schtasks(&["/Create", "/TN", "MiniNord", "/XML", &file.to_string_lossy(), "/F"]);
    let _ = std::fs::remove_file(file);
    if ok {
        Ok(())
    } else {
        Err("Windows refused to create the start-up task".into())
    }
}

fn elevated() -> bool {
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut info = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0;
        let ok = GetTokenInformation(token, TokenElevation, (&mut info as *mut TOKEN_ELEVATION).cast(), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len);
        CloseHandle(token);
        ok != 0 && info.TokenIsElevated != 0
    }
}

/// MiniNord needs administrator rights, but asking a running copy to show its
/// window doesn't. So it starts without them and asks only when it has to.
/// True if this copy should exit.
pub fn hand_over(args: &[String]) -> bool {
    const MARK: &str = "--elevated";
    if elevated() || args.iter().any(|a| a == MARK) {
        return false;
    }
    let has = |f: &str| args.iter().any(|a| a == f);
    // These have work to do whether or not a copy is running.
    if !["--connect", "--disconnect", "--cleanup", "--updated"].into_iter().any(has) {
        let class = wide(super::tray::CLASS);
        unsafe {
            let w = FindWindowW(class.as_ptr(), std::ptr::null());
            if !w.is_null() {
                if !has("--tray") {
                    let mut pid = 0;
                    GetWindowThreadProcessId(w, &mut pid);
                    AllowSetForegroundWindow(pid);
                    PostMessageW(w, super::tray::WM_SHOW, 0, 0);
                }
                return true;
            }
        }
    }
    let Ok(me) = std::env::current_exe() else { return false };
    let path = wide(&me.to_string_lossy());
    let verb = wide("runas");
    // Only our own flags are passed on, none of which need quoting.
    let known = ["--tray", "--connect", "--disconnect", "--cleanup", "--updated"];
    let params = wide(&known.into_iter().filter(|f| has(f)).chain([MARK]).collect::<Vec<_>>().join(" "));
    unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(null_mut(), verb.as_ptr(), path.as_ptr(), params.as_ptr(), std::ptr::null(), SW_SHOWNORMAL) };
    // Refused or not, there is nothing this copy can do.
    true
}

/// False if MiniNord already runs; its window is asked to show instead.
pub fn acquire_single_instance() -> bool {
    unsafe {
        let name = wide("Global\\MiniNord-single");
        let mutex = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        CloseHandle(mutex);
        let class = wide(super::tray::CLASS);
        let w = FindWindowW(class.as_ptr(), std::ptr::null());
        if !w.is_null() {
            PostMessageW(w, super::tray::WM_SHOW, 0, 0);
        }
        false
    }
}

pub fn pick_exe() -> Option<String> {
    pick_file("Programs (*.exe)\0*.exe\0\0")
}

pub fn pick_logo() -> Option<String> {
    pick_file("Images (*.png;*.ico)\0*.png;*.ico\0\0")
}

fn pick_file(filter: &str) -> Option<String> {
    let mut file = [0u16; 1024];
    let filter: Vec<u16> = filter.encode_utf16().collect();
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    o.lpstrFilter = filter.as_ptr();
    o.lpstrFile = file.as_mut_ptr();
    o.nMaxFile = file.len() as u32;
    o.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if unsafe { GetOpenFileNameW(&mut o) } == 0 {
        return None;
    }
    let end = file.iter().position(|&c| c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&file[..end]))
}

/// Executables of programs that currently have a visible window.
pub fn running_apps() -> Vec<String> {
    unsafe extern "system" fn each(w: HWND, out: LPARAM) -> BOOL {
        let out = &mut *(out as *mut Vec<String>);
        if IsWindowVisible(w) != 0 && GetWindowTextLengthW(w) > 0 {
            let mut pid = 0;
            GetWindowThreadProcessId(w, &mut pid);
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !p.is_null() {
                let mut buf = [0u16; 2048];
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0 {
                    out.push(String::from_utf16_lossy(&buf[..len as usize]));
                }
                CloseHandle(p);
            }
        }
        1
    }
    let mut out: Vec<String> = Vec::new();
    unsafe { EnumWindows(Some(each), &mut out as *mut _ as LPARAM) };
    let me = std::env::current_exe().ok().map(|p| p.to_string_lossy().to_lowercase());
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase();
    out.retain(|p| {
        let l = p.to_lowercase();
        Some(&l) != me.as_ref() && !l.starts_with(&windows)
    });
    out.sort_by_key(|p| p.to_lowercase());
    out.dedup();
    out
}
