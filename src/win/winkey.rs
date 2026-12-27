//! A lone tap of the Windows key sends Alt+Space, the launcher's hotkey,
//! instead of opening Start. The keyboard hook looks only at whether each key
//! is the Windows key; nothing is kept.
use crate::wintap::Tap;
use std::cell::{Cell, RefCell};
use std::sync::{mpsc, Mutex};
use std::thread::JoinHandle;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Marks the keys sent here, so the hook lets them through.
const OURS: usize = 0x4D4E_574B;
/// A key code nothing uses. Seen before Win is released, it keeps Start shut.
const MASK: u16 = 0xE8;

static HOOK: Mutex<Option<(u32, JoinHandle<()>)>> = Mutex::new(None);

thread_local! {
    static TAP: RefCell<Tap> = RefCell::new(Tap::default());
    static WIN: Cell<u16> = const { Cell::new(VK_LWIN) };
}

fn key(vk: u16, up: bool) -> INPUT {
    let mut flags = if up { KEYEVENTF_KEYUP } else { 0 };
    if vk == VK_LWIN || vk == VK_RWIN {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: OURS } },
    }
}

unsafe extern "system" fn hook(code: i32, wparam: usize, lparam: isize) -> isize {
    if code == HC_ACTION as i32 {
        let event = &*(lparam as *const KBDLLHOOKSTRUCT);
        if event.dwExtraInfo != OURS {
            let vk = event.vkCode as u16;
            let is_win = vk == VK_LWIN || vk == VK_RWIN;
            let pressed = wparam == WM_KEYDOWN as usize || wparam == WM_SYSKEYDOWN as usize;
            if is_win {
                WIN.with(|w| w.set(vk));
            }
            let held = GetAsyncKeyState(WIN.with(|w| w.get()) as i32) < 0;
            if TAP.with(|t| t.borrow_mut().key(is_win, pressed, held)) {
                // Swallow this release and send it again after the mask key.
                let keys = [
                    key(MASK, false), key(MASK, true), key(vk, true),
                    key(VK_LMENU, false), key(VK_SPACE, false), key(VK_SPACE, true), key(VK_LMENU, true),
                ];
                let sent = SendInput(keys.len() as u32, keys.as_ptr(), std::mem::size_of::<INPUT>() as i32);
                if sent > 0 {
                    return 1;
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

pub fn set_win_launcher(on: bool) {
    let mut running = HOOK.lock().unwrap_or_else(|e| e.into_inner());
    if !on {
        if let Some((id, thread)) = running.take() {
            unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) };
            let _ = thread.join();
        }
        return;
    }
    if running.is_some() {
        return;
    }
    let (ready, started) = mpsc::channel();
    // The hook gets a thread of its own, so a busy window never delays typing.
    let thread = std::thread::spawn(move || unsafe {
        let mut message: MSG = std::mem::zeroed();
        // Creates the message queue that WM_QUIT will be posted to.
        PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        let handle = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), std::ptr::null_mut(), 0);
        let _ = ready.send(GetCurrentThreadId());
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {}
        if !handle.is_null() {
            UnhookWindowsHookEx(handle);
        }
    });
    if let Ok(id) = started.recv() {
        *running = Some((id, thread));
    }
}
