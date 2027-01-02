//! Split tunnelling: listed apps bypass the VPN, via Mullvad's signed driver.
use super::{extract, firewall, last_error, wide};
use crate::split_proto as proto;
use std::{net::Ipv4Addr, ptr::null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Services::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::IO::DeviceIoControl;

const SERVICE: &str = "mullvad-split-tunnel";
const DEVICE: &str = r"\\.\MULLVADSPLITTUNNEL";
const SYS: &[u8] = include_bytes!("../../vendor/mullvad-split-tunnel.sys");

fn service(start: bool) -> Result<(), String> {
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if scm.is_null() {
            return Err(last_error("Opening the service manager"));
        }
        let name = wide(SERVICE);
        let mut svc = OpenServiceW(scm, name.as_ptr(), SERVICE_ALL_ACCESS);
        let result = if start {
            (|| {
                let path = extract("mullvad-split-tunnel.sys", SYS)?;
                let path = wide(&path.to_string_lossy());
                if svc.is_null() {
                    svc = CreateServiceW(scm, name.as_ptr(), name.as_ptr(), SERVICE_ALL_ACCESS, SERVICE_KERNEL_DRIVER, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL, path.as_ptr(), std::ptr::null(), null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null());
                    if svc.is_null() {
                        return Err(last_error("Installing the split tunnel driver"));
                    }
                }
                if StartServiceW(svc, 0, std::ptr::null()) == 0 && GetLastError() != ERROR_SERVICE_ALREADY_RUNNING {
                    return Err(last_error("Starting the split tunnel driver"));
                }
                Ok(())
            })()
        } else {
            if !svc.is_null() {
                let mut status: SERVICE_STATUS = std::mem::zeroed();
                ControlService(svc, SERVICE_CONTROL_STOP, &mut status);
                DeleteService(svc);
            }
            Ok(())
        };
        if !svc.is_null() {
            CloseServiceHandle(svc);
        }
        CloseServiceHandle(scm);
        result
    }
}

/// The official Mullvad app owns the same driver; refuse rather than fight it.
fn mullvad_installed() -> bool {
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return false;
        }
        let name = wide("MullvadVPN");
        let svc = OpenServiceW(scm, name.as_ptr(), SERVICE_QUERY_STATUS);
        let found = !svc.is_null();
        if found {
            CloseServiceHandle(svc);
        }
        CloseServiceHandle(scm);
        found
    }
}

fn device_path(exe: &str) -> Option<String> {
    let w = wide(exe);
    unsafe {
        let h = CreateFileW(w.as_ptr(), FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, std::ptr::null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, null_mut());
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut buf = vec![0u16; 4096];
        let n = GetFinalPathNameByHandleW(h, buf.as_mut_ptr(), buf.len() as u32, VOLUME_NAME_NT);
        CloseHandle(h);
        (n > 0 && (n as usize) < buf.len()).then(|| String::from_utf16_lossy(&buf[..n as usize]))
    }
}

fn snapshot() -> Vec<proto::Process> {
    // (pid, parent, created, path)
    let mut raw = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Vec::new();
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e);
        while more != 0 {
            let pid = e.th32ProcessID;
            if pid != 0 {
                let (mut created, mut path) = (0u64, String::new());
                let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if !p.is_null() {
                    let mut t: [FILETIME; 4] = std::mem::zeroed();
                    let [c, x, k, u] = &mut t;
                    if GetProcessTimes(p, c, x, k, u) != 0 {
                        created = (c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64;
                    }
                    let mut buf = vec![0u16; 4096];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(p, PROCESS_NAME_NATIVE, buf.as_mut_ptr(), &mut len) != 0 {
                        path = String::from_utf16_lossy(&buf[..len as usize]);
                    }
                    CloseHandle(p);
                }
                raw.push((pid, e.th32ParentProcessID, created, path));
            }
            more = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    // Drop parent links that can't be trusted (Windows reuses process ids).
    let born: std::collections::HashMap<u32, u64> = raw.iter().map(|r| (r.0, r.2)).collect();
    raw.into_iter()
        .map(|(pid, parent, created, path)| {
            let ok = parent != pid && born.get(&parent).is_some_and(|&p| p != 0 && created != 0 && p < created);
            proto::Process { pid, parent: if ok { parent } else { 0 }, path }
        })
        .collect()
}

pub struct Split(HANDLE);
unsafe impl Send for Split {}

impl Split {
    fn ioctl(&self, code: u32, input: &[u8], output: &mut [u8], what: &str) -> Result<(), String> {
        let mut n = 0u32;
        let ok = unsafe {
            DeviceIoControl(self.0, code, if input.is_empty() { std::ptr::null() } else { input.as_ptr().cast() }, input.len() as u32, if output.is_empty() { null_mut() } else { output.as_mut_ptr().cast() }, output.len() as u32, &mut n, null_mut())
        };
        if ok == 0 {
            Err(last_error(what))
        } else {
            Ok(())
        }
    }

    fn state(&self) -> Result<u64, String> {
        let mut b = [0u8; 8];
        self.ioctl(proto::GET_STATE, &[], &mut b, "Reading driver state")?;
        Ok(u64::from_le_bytes(b))
    }

    fn open_device() -> Result<Split, String> {
        let name = wide(DEVICE);
        let h = unsafe { CreateFileW(name.as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, std::ptr::null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, null_mut()) };
        if h == INVALID_HANDLE_VALUE {
            return Err(last_error("Opening the split tunnel driver"));
        }
        Ok(Split(h))
    }

    /// Start the driver and hand it our sublayers and the running processes.
    /// The sublayers must already exist.
    pub fn start() -> Result<Split, String> {
        if mullvad_installed() {
            return Err("Uninstall the Mullvad app first: it uses the same split tunnel driver".into());
        }
        service(true)?;
        let s = Self::open_device()?;
        if s.state()? != proto::STATE_STARTED {
            s.ioctl(proto::RESET, &[], &mut [], "Resetting the driver")?;
        }
        let mut layers = Vec::with_capacity(32);
        for g in [firewall::BASE, firewall::DNS] {
            layers.extend_from_slice(&g.data1.to_le_bytes());
            layers.extend_from_slice(&g.data2.to_le_bytes());
            layers.extend_from_slice(&g.data3.to_le_bytes());
            layers.extend_from_slice(&g.data4);
        }
        s.ioctl(proto::INITIALIZE, &layers, &mut [], "Initialising split tunnel")?;
        // Snapshot only now: the driver buffers process changes from here on.
        s.ioctl(proto::REGISTER_PROCESSES, &proto::processes(&snapshot()), &mut [], "Registering processes")?;
        Ok(s)
    }

    pub fn set_addresses(&self, tunnel: Ipv4Addr, internet: Ipv4Addr, tunnel6: [u8; 16], internet6: [u8; 16]) -> Result<(), String> {
        self.ioctl(proto::REGISTER_ADDRESSES, &proto::addresses(tunnel.octets(), internet.octets(), tunnel6, internet6), &mut [], "Registering addresses")
    }

    pub fn set_apps(&self, apps: &[String]) -> Result<(), String> {
        let paths: Vec<String> = apps.iter().filter_map(|a| device_path(a)).collect();
        if paths.is_empty() {
            self.ioctl(proto::CLEAR_CONFIGURATION, &[], &mut [], "Clearing split apps")
        } else {
            self.ioctl(proto::SET_CONFIGURATION, &proto::configuration(&paths), &mut [], "Setting split apps")
        }
    }

    /// Reset a driver left engaged by a crash, then unload it.
    pub fn remove_leftover() {
        if mullvad_installed() {
            return;
        }
        if let Ok(s) = Self::open_device() {
            drop(s); // drop resets and unloads
        }
    }
}

impl Drop for Split {
    fn drop(&mut self) {
        let _ = self.ioctl(proto::RESET, &[], &mut [], "reset");
        unsafe { CloseHandle(self.0) };
        let _ = service(false);
    }
}
