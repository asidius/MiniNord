//! Puts the speech bubble by the tray icon, in a click-through-safe layered
//! window that never takes focus.
use super::wide;
use crate::{bubble::{pick, render, H, W}, icon::Mood};
use std::{cell::RefCell, ptr::null_mut, time::{Instant, SystemTime, UNIX_EPOCH}};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TIMER: usize = 1;
const FRAME_MS: u32 = 60;
/// How long the good-news bubble stays. Bad news stays until it changes.
const LINGER_MS: u64 = 8000;

struct State {
    mood: Mood,
    /// Showing the update news rather than something about the mood.
    news: bool,
    saying: usize,
    /// Set when the mood changes; the bubble waits a moment before showing, so
    /// states that flash past (start-up, reconnects) stay quiet.
    since: Instant,
    owner: HWND,
    clicked: fn(HWND, bool),
}

thread_local!(static STATE: RefCell<Option<State>> = const { RefCell::new(None) });
// Update news she still has to get across: kept until it's clicked.
thread_local!(static PENDING: std::cell::Cell<Option<fn(HWND, bool)>> = const { std::cell::Cell::new(None) });
thread_local!(static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// No bubbles at all while on. What she'd say is still tracked, so switching
/// back on picks up from the current state.
pub fn quiet(on: bool) {
    if QUIET.replace(on) == on {
        return;
    }
    let hwnd = window();
    unsafe {
        if on {
            KillTimer(hwnd, TIMER);
            ShowWindow(hwnd, SW_HIDE);
        } else if STATE.with(|s| s.borrow().as_ref().is_some_and(|s| !matches!(s.mood, Mood::Busy | Mood::Checking | Mood::Secured))) {
            SetTimer(hwnd, TIMER, FRAME_MS, None);
        }
    }
}
thread_local!(static SAID: RefCell<Vec<(Mood, usize)>> = const { RefCell::new(Vec::new()) });

/// Something new to say for this mood.
fn choose(mood: Mood) -> usize {
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as usize);
    SAID.with(|said| {
        let mut said = said.borrow_mut();
        let i = said.iter().position(|s| s.0 == mood);
        let saying = pick(mood, i.map(|i| said[i].1), seed);
        match i {
            Some(i) => said[i].1 = saying,
            None => said.push((mood, saying)),
        }
        saying
    })
}
thread_local!(static WINDOW: std::cell::Cell<HWND> = const { std::cell::Cell::new(null_mut()) });

/// `owner` is the tray icon's window; `clicked` runs on a click, with true for
/// the red bubble (connect) and false otherwise (open the window).
pub fn set(owner: HWND, mood: Mood, clicked: fn(HWND, bool)) {
    let changed = STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.as_ref().is_some_and(|s| s.mood == mood) {
            return false;
        }
        *s = Some(State { mood, news: false, saying: choose(mood), since: Instant::now(), owner, clicked });
        true
    });
    if !changed || QUIET.get() {
        return;
    }
    let hwnd = window();
    unsafe {
        ShowWindow(hwnd, SW_HIDE);
        if matches!(mood, Mood::Busy | Mood::Checking) {
            KillTimer(hwnd, TIMER);
        } else {
            SetTimer(hwnd, TIMER, FRAME_MS, None);
        }
    }
}

/// Show the update news now, and again after later good news until clicked.
pub fn offer(owner: HWND, clicked: fn(HWND, bool)) {
    PENDING.set(Some(clicked));
    show_news(owner);
}

fn show_news(owner: HWND) {
    if QUIET.get() {
        return;
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let mood = s.as_ref().map_or(Mood::Off, |s| s.mood);
        let clicked = s.as_ref().map_or(PENDING.get(), |s| Some(s.clicked));
        if let Some(clicked) = clicked {
            *s = Some(State { mood, news: true, saying: 0, since: Instant::now(), owner, clicked });
        }
    });
    let hwnd = window();
    unsafe {
        ShowWindow(hwnd, SW_HIDE);
        SetTimer(hwnd, TIMER, FRAME_MS, None);
    }
}

fn window() -> HWND {
    let mut hwnd = WINDOW.get();
    if !hwnd.is_null() {
        return hwnd;
    }
    unsafe {
        let class = wide("MiniNordBubble");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = GetModuleHandleW(std::ptr::null());
        wc.hCursor = LoadCursorW(null_mut(), IDC_HAND);
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), wc.hInstance, std::ptr::null());
    }
    WINDOW.set(hwnd);
    hwnd
}

/// A full-screen game, video or presentation is in front.
fn busy_screen() -> bool {
    let mut state = 0;
    unsafe { SHQueryUserNotificationState(&mut state) == 0 && matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE) }
}

/// The tray icon's rectangle, or the bottom right corner if Windows won't say.
fn anchor(owner: HWND) -> RECT {
    unsafe {
        let mut id: NOTIFYICONIDENTIFIER = std::mem::zeroed();
        id.cbSize = std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32;
        id.hWnd = owner;
        id.uID = 1;
        let mut r: RECT = std::mem::zeroed();
        if Shell_NotifyIconGetRect(&id, &mut r) != 0 {
            let mut work: RECT = std::mem::zeroed();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
            r = RECT { left: work.right - 60, right: work.right - 40, top: work.bottom, bottom: work.bottom };
        }
        r
    }
}

unsafe fn draw(hwnd: HWND, mood: Mood, news: bool, saying: usize, t: u64, owner: HWND) {
    let icon = anchor(owner);
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromRect(&icon, MONITOR_DEFAULTTONEAREST), &mut info);
    let work = info.rcWork;
    // Whole-number scaling keeps the pixels square.
    let scale = ((GetSystemMetrics(SM_CXSMICON) as f32 / 16.0).round() as i32).clamp(1, 4);
    let (w, h) = (W as i32 * scale, H as i32 * scale);
    let centre = (icon.left + icon.right) / 2;
    let below = icon.top < (work.top + work.bottom) / 2;
    let x = (centre - w / 2).clamp(work.left, (work.right - w).max(work.left));
    let y = if below { icon.bottom.max(work.top) } else { icon.top.min(work.bottom) - h };
    let art = render(mood, news, saying, t, (centre - x) / scale, below, scale as usize);

    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = w;
    bi.bmiHeader.biHeight = -h;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    let screen = GetDC(null_mut());
    let dc = CreateCompatibleDC(screen);
    let mut bits: *mut core::ffi::c_void = null_mut();
    let bitmap = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if !bitmap.is_null() {
        let out = std::slice::from_raw_parts_mut(bits.cast::<u8>(), (w * h * 4) as usize);
        for (i, px) in out.chunks_exact_mut(4).enumerate() {
            let s = i * 4;
            // Premultiplied BGRA; alpha is only ever 0 or 255.
            px.copy_from_slice(&if art[s + 3] == 0 { [0; 4] } else { [art[s + 2], art[s + 1], art[s], 255] });
        }
        let old = SelectObject(dc, bitmap as _);
        let size = SIZE { cx: w, cy: h };
        let (to, from) = (POINT { x, y }, POINT { x: 0, y: 0 });
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        UpdateLayeredWindow(hwnd, screen, &to, &size, dc, &from, 0, &blend, ULW_ALPHA);
        SelectObject(dc, old);
        DeleteObject(bitmap as _);
    }
    DeleteDC(dc);
    ReleaseDC(null_mut(), screen);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let current = || STATE.with(|s| s.borrow().as_ref().map(|s| (s.mood, s.since, s.owner, s.clicked, s.saying, s.news)));
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_TIMER => {
            if let Some((mood, since, owner, _, saying, news)) = current() {
                let persists = news || mood != Mood::Secured;
                let delay = if !news && matches!(mood, Mood::Off | Mood::Retry) { 1500 } else { 300 };
                let age = since.elapsed().as_millis() as u64;
                if age >= delay {
                    if !persists && age - delay > LINGER_MS {
                        KillTimer(hwnd, TIMER);
                        ShowWindow(hwnd, SW_HIDE);
                        // Good news is over, so she can mention the other.
                        if PENDING.get().is_some() {
                            show_news(owner);
                        }
                    } else if busy_screen() {
                        ShowWindow(hwnd, SW_HIDE);
                    } else {
                        draw(hwnd, mood, news, saying, age - delay, owner);
                        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    }
                }
            }
            return 0;
        }
        WM_LBUTTONUP => {
            if let Some((mood, _, owner, clicked, _, news)) = current() {
                if news {
                    KillTimer(hwnd, TIMER);
                    ShowWindow(hwnd, SW_HIDE);
                    if let Some(open) = PENDING.take() {
                        open(owner, false);
                    }
                } else if matches!(mood, Mood::Off | Mood::Retry) {
                    clicked(owner, true);
                } else {
                    KillTimer(hwnd, TIMER);
                    ShowWindow(hwnd, SW_HIDE);
                    clicked(owner, false);
                }
            }
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, w, l)
}
