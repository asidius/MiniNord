//! The wall clock in local time, for the log and for what Mini notices.
pub struct Local {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

#[cfg(windows)]
pub fn now() -> Local {
    // SAFETY: GetLocalTime only fills the structure it's given.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t
    };
    Local { year: t.wYear.into(), month: t.wMonth.into(), day: t.wDay.into(), hour: t.wHour.into(), minute: t.wMinute.into(), second: t.wSecond.into() }
}

#[cfg(not(windows))]
pub fn now() -> Local {
    // SAFETY: both calls only write to the values passed in.
    let t = unsafe {
        let secs = libc::time(std::ptr::null_mut());
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&secs, &mut t);
        t
    };
    Local { year: t.tm_year + 1900, month: (t.tm_mon + 1) as u32, day: t.tm_mday as u32, hour: t.tm_hour as u32, minute: t.tm_min as u32, second: t.tm_sec as u32 }
}
