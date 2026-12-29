//! Notification area icon with a right-click menu.
use super::{bubble, wide};
use crate::{config::{TrayMenu, PAUSES}, icon::Mood};
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "MiniNordTray";
pub const WM_SHOW: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;

#[derive(Clone, Copy)]
pub enum TrayEvent {
    Open,
    Toggle,
    Quit,
    /// Connect from the speech bubble.
    Connect,
    /// Windows is shutting down or signing out. Handled before returning.
    Shutdown,
    Pick(usize),
    Pause(u32),
    Resume,
}

struct State {
    icons: [HICON; 3],
    mood: Mood,
    busy: bool,
    tip: String,
    menu: TrayMenu,
    taskbar_created: u32,
    handler: Box<dyn Fn(TrayEvent)>,
}
thread_local!(static STATE: RefCell<Option<State>> = const { RefCell::new(None) });

const LOOKS: [Mood; 3] = [Mood::Off, Mood::NoNet, Mood::Secured];

fn make_icons(size: u32) -> [HICON; 3] {
    LOOKS.map(|m| make_icon(size, m))
}

fn make_icon(size: u32, mood: Mood) -> HICON {
    // A user's own tray-on.ico / tray-off.ico in the settings folder wins.
    let custom = crate::config::dir().join(if mood == Mood::Secured { "tray-on.ico" } else { "tray-off.ico" });
    if custom.exists() {
        let p = wide(&custom.to_string_lossy());
        let h = unsafe { LoadImageW(null_mut(), p.as_ptr(), IMAGE_ICON, size as i32, size as i32, LR_LOADFROMFILE) };
        if !h.is_null() {
            return h as HICON;
        }
    }
    let logo = std::fs::read(crate::config::dir().join("tray-logo.png")).ok();
    let mut bgra = logo.and_then(|d| crate::icon::from_png(&d, size, mood)).unwrap_or_else(|| crate::icon::rgba(size, mood));
    for p in bgra.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    unsafe {
        let mut bi: BITMAPV5HEADER = std::mem::zeroed();
        bi.bV5Size = std::mem::size_of::<BITMAPV5HEADER>() as u32;
        bi.bV5Width = size as i32;
        bi.bV5Height = -(size as i32);
        bi.bV5Planes = 1;
        bi.bV5BitCount = 32;
        bi.bV5Compression = BI_BITFIELDS;
        bi.bV5RedMask = 0x00ff_0000;
        bi.bV5GreenMask = 0x0000_ff00;
        bi.bV5BlueMask = 0x0000_00ff;
        bi.bV5AlphaMask = 0xff00_0000;
        let mut bits: *mut core::ffi::c_void = null_mut();
        let color = CreateDIBSection(null_mut(), (&bi as *const BITMAPV5HEADER).cast(), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if color.is_null() {
            return null_mut();
        }
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits.cast::<u8>(), bgra.len());
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, std::ptr::null());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color as _);
        DeleteObject(mask as _);
        icon
    }
}

fn data(hwnd: HWND, s: &State) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = 1;
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = s.icons[LOOKS.iter().position(|m| m.colour() == s.mood.colour()).unwrap_or(0)];
    for (dst, c) in d.szTip.iter_mut().zip(s.tip.encode_utf16().take(127)) {
        *dst = c;
    }
    d
}

unsafe fn menu(hwnd: HWND, busy: bool, extra: TrayMenu) -> Option<TrayEvent> {
    const PICK: usize = 100;
    const PAUSE: usize = 200;
    let add = |m: HMENU, id: usize, label: &str| {
        // A single & would underline the next letter.
        let w = wide(&label.replace('&', "&&"));
        AppendMenuW(m, MF_STRING, id, w.as_ptr());
    };
    let line = |m: HMENU| {
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
    };
    let m = CreatePopupMenu();
    add(m, 1, "Open MiniNord");
    add(m, 2, if busy { "Disconnect" } else { "Connect" });
    if extra.paused {
        add(m, 4, "Resume now");
    }
    if extra.connected {
        let sub = CreatePopupMenu();
        for (i, minutes) in PAUSES.iter().enumerate() {
            add(sub, PAUSE + i, &format!("{minutes} minutes"));
        }
        let w = wide("Pause (VPN off)");
        AppendMenuW(m, MF_POPUP, sub as usize, w.as_ptr());
    }
    if !extra.picks.is_empty() {
        line(m);
        for (i, label) in extra.picks.iter().enumerate() {
            add(m, PICK + i, label);
        }
        line(m);
    }
    add(m, 3, "Quit");
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    SetForegroundWindow(hwnd);
    let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, std::ptr::null()) as usize;
    // Submenus go with it.
    DestroyMenu(m);
    match id {
        1 => Some(TrayEvent::Open),
        2 => Some(TrayEvent::Toggle),
        3 => Some(TrayEvent::Quit),
        4 => Some(TrayEvent::Resume),
        i if (PICK..PICK + extra.picks.len()).contains(&i) => Some(TrayEvent::Pick(i - PICK)),
        i if (PAUSE..PAUSE + PAUSES.len()).contains(&i) => Some(TrayEvent::Pause(PAUSES[i - PAUSE])),
        _ => None,
    }
}

fn emit(event: TrayEvent) {
    STATE.with(|s| {
        if let Some(s) = s.borrow().as_ref() {
            (s.handler)(event)
        }
    });
}

fn bubble_clicked(_: HWND, connect: bool) {
    emit(if connect { TrayEvent::Connect } else { TrayEvent::Open });
}

/// Her update news only opens the window: installing stays a button press.
fn news_clicked(_: HWND, _: bool) {
    emit(TrayEvent::Open);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let mut event = None;
    if msg == WM_ENDSESSION {
        // Without this the VPN is killed mid-flight, and Fast Startup carries
        // its leftovers into the next boot.
        if w != 0 {
            emit(TrayEvent::Shutdown);
        }
        return 0;
    }
    if msg == WM_SHOW || (msg == WM_TRAY && l as u32 == WM_LBUTTONUP) {
        event = Some(TrayEvent::Open);
    } else if msg == WM_TRAY && l as u32 == WM_RBUTTONUP {
        // Don't hold the borrow while the menu runs its own message loop.
        let (busy, extra) = STATE.with(|s| s.borrow().as_ref().map(|s| (s.busy, s.menu.clone())).unwrap_or_default());
        event = menu(hwnd, busy, extra);
    } else {
        STATE.with(|s| {
            if let Some(s) = s.borrow().as_ref() {
                if msg == s.taskbar_created {
                    Shell_NotifyIconW(NIM_ADD, &data(hwnd, s)); // Explorer restarted
                }
            }
        });
    }
    if let Some(e) = event {
        emit(e);
        return 0;
    }
    DefWindowProcW(hwnd, msg, w, l)
}

/// Lives on the UI thread; that thread's message loop drives it.
pub struct Tray(HWND);

impl Tray {
    pub fn new(handler: impl Fn(TrayEvent) + 'static) -> Tray {
        unsafe {
            let class = wide(CLASS);
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(proc);
            wc.hInstance = GetModuleHandleW(std::ptr::null());
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), wc.hInstance, std::ptr::null());
            let size = GetSystemMetrics(SM_CXSMICON).max(16) as u32;
            let tb = wide("TaskbarCreated");
            let state = State {
                icons: make_icons(size),
                mood: Mood::Busy,
                busy: false,
                tip: "MiniNord: not connected".into(),
                menu: TrayMenu::default(),
                taskbar_created: RegisterWindowMessageW(tb.as_ptr()),
                handler: Box::new(handler),
            };
            // Started elevated, Explorer's "I restarted" must be let through.
            ChangeWindowMessageFilterEx(hwnd, state.taskbar_created, MSGFLT_ALLOW, null_mut());
            // And "show your window", from a second copy that isn't elevated.
            // Nothing else is let through.
            ChangeWindowMessageFilterEx(hwnd, WM_SHOW, MSGFLT_ALLOW, null_mut());
            Shell_NotifyIconW(NIM_ADD, &data(hwnd, &state));
            STATE.with(|s| *s.borrow_mut() = Some(state));
            Tray(hwnd)
        }
    }

    pub fn set_menu(&self, menu: TrayMenu) {
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.menu = menu;
            }
        });
    }

    pub fn set_quiet(&self, on: bool) {
        bubble::quiet(on);
    }

    /// Have her say that a newer version is out.
    pub fn offer_update(&self, _version: &str) {
        bubble::offer(self.0, news_clicked);
    }

    /// Put the icon back if the taskbar has lost it: it wasn't ready when we
    /// started, or a replacement taskbar restarted without saying so.
    pub fn keep(&self) {
        STATE.with(|s| {
            if let Some(s) = s.borrow().as_ref() {
                unsafe {
                    if Shell_NotifyIconW(NIM_MODIFY, &data(self.0, s)) == 0 {
                        Shell_NotifyIconW(NIM_ADD, &data(self.0, s));
                    }
                }
            }
        });
    }

    /// Pick up a newly chosen logo.
    pub fn reload_icons(&self) {
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as u32;
                let old = std::mem::replace(&mut s.icons, make_icons(size));
                unsafe {
                    Shell_NotifyIconW(NIM_MODIFY, &data(self.0, s));
                    for i in old { DestroyIcon(i); }
                }
            }
        });
    }

    pub fn set(&self, mood: Mood, busy: bool, tip: &str) {
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.mood = mood;
                s.busy = busy;
                s.tip = tip.into();
                unsafe { Shell_NotifyIconW(NIM_MODIFY, &data(self.0, s)) };
            }
        });
        bubble::set(self.0, mood, bubble_clicked);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        STATE.with(|s| {
            if let Some(s) = s.borrow().as_ref() {
                unsafe { Shell_NotifyIconW(NIM_DELETE, &data(self.0, s)) };
            }
        });
    }
}
