//! Settings (plain JSON) and the account secret (encrypted with Windows DPAPI).
use crate::nord::{Country, Server};
use serde::{Deserialize, Serialize};
use std::{io::Write, path::{Path, PathBuf}};

/// What the tray menu offers besides connecting and quitting.
#[derive(Clone, Default, PartialEq)]
pub struct TrayMenu {
    /// Favourites and recent servers, by label.
    pub picks: Vec<String>,
    pub connected: bool,
    pub paused: bool,
}

/// Minutes offered for a pause.
pub const PAUSES: [u32; 3] = [5, 15, 60];

/// What "Connect" picks when no server was chosen by hand.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub enum Target {
    #[default]
    Fastest,
    Country(u32, String),
    Server(Server),
    /// Measured from this computer: anywhere, or in one country.
    LowestPing(Option<(u32, String)>),
}

impl Target {
    /// The country a server has to be in, if this asks for one.
    pub fn country(&self) -> Option<u32> {
        match self {
            Target::Country(id, _) | Target::LowestPing(Some((id, _))) => Some(*id),
            _ => None,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Target::Fastest => "Fastest server".into(),
            Target::Country(_, n) => format!("Fastest in {n}"),
            Target::Server(s) => s.name.clone(),
            Target::LowestPing(None) => "Lowest ping".into(),
            Target::LowestPing(Some((_, n))) => format!("Lowest ping in {n}"),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub default_target: Target,
    pub auto_start: bool,
    pub auto_connect: bool,
    pub kill_switch: bool,
    pub leak_protection: bool,
    pub allow_lan: bool,
    /// Keep the kill switch on from start-up until the VPN connects.
    pub boot_block: bool,
    pub split_enabled: bool,
    pub split_apps: Vec<String>,
    /// Resolve through `custom_dns` instead of Nord's servers.
    pub custom_dns_on: bool,
    pub custom_dns: String,
    /// Last server that worked. Lets a reconnect happen without the API.
    pub last_server: Option<Server>,
    /// Last server that matched the default country, for when the block is on
    /// and Nord can't be asked.
    pub default_server: Option<Server>,
    /// Starred in the server list, and offered in the tray menu.
    pub favourites: Vec<Target>,
    /// The last few servers connected to, newest first.
    pub recent: Vec<Server>,
    /// No speech bubbles or notifications from Mini.
    pub quiet: bool,
    /// Windows: keep the taskbar hidden while MiniNord runs.
    pub hide_taskbar: bool,
    /// Windows: a tap of the Windows key sends Alt+Space.
    pub win_launcher: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            default_target: Target::Fastest,
            auto_start: false,
            auto_connect: false,
            kill_switch: true,
            leak_protection: true,
            allow_lan: true,
            boot_block: false,
            split_enabled: false,
            custom_dns_on: false,
            custom_dns: "9.9.9.9".into(),
            split_apps: Vec::new(),
            last_server: None,
            default_server: None,
            favourites: Vec::new(),
            recent: Vec::new(),
            quiet: false,
            hide_taskbar: false,
            win_launcher: false,
        }
    }
}

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    PathBuf::from(base).join("MiniNord")
}

/// Settings decide which server the elevated app uses and what skips the VPN,
/// so on Windows they live where only an administrator can write.
fn settings_dir() -> PathBuf {
    #[cfg(windows)]
    return crate::platform::install_dir();
    #[cfg(not(windows))]
    dir()
}

/// Files are private from the moment they exist, not locked down afterwards.
fn write_in(dir: &Path, name: &str, data: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{name}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        options.mode(0o600);
    }
    options.open(&tmp)?.write_all(data)?;
    std::fs::rename(tmp, dir.join(name))
}

fn write(name: &str, data: &[u8]) -> std::io::Result<()> {
    write_in(&dir(), name, data)
}

fn read_settings(dir: &Path) -> Option<Settings> {
    std::fs::read(dir.join("settings.json")).ok().and_then(|d| serde_json::from_slice(&d).ok())
}

pub fn load() -> Settings {
    if settings_dir().join("settings.json").exists() {
        return read_settings(&settings_dir()).unwrap_or_default();
    }
    // Older builds kept them in the user's own folder. Taken over once.
    let s = read_settings(&dir()).unwrap_or_default();
    save(&s);
    s
}

pub fn save(s: &Settings) {
    if let Ok(d) = serde_json::to_vec_pretty(s) {
        let _ = write_in(&settings_dir(), "settings.json", &d);
    }
}

/// The look is kept in a file of its own, in the user's folder, so the Omarchy
/// theme's installer can change it too.
pub fn load_style() -> u8 {
    match std::fs::read_to_string(dir().join("style")).as_deref().map(str::trim) {
        Ok("vinyl") => crate::icon::VINYL,
        Ok("gruvbox") => crate::icon::GRUVBOX,
        _ => crate::icon::NORD,
    }
}

pub fn save_style(style: u8) {
    let _ = match style {
        crate::icon::VINYL => write("style", b"vinyl\n"),
        crate::icon::GRUVBOX => write("style", b"gruvbox\n"),
        _ => {
            let _ = std::fs::remove_file(dir().join("style"));
            Ok(())
        }
    };
}

pub fn load_countries() -> Vec<Country> {
    std::fs::read(dir().join("countries.json")).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

pub fn save_countries(c: &[Country]) {
    if let Ok(d) = serde_json::to_vec(c) {
        let _ = write("countries.json", &d);
    }
}

/// On Windows only an administrator can read the folder, so other programs
/// running as the user can't take the key. On Linux only the service has it.
fn key_dir() -> PathBuf {
    #[cfg(windows)]
    return crate::platform::install_dir().join("private");
    #[cfg(not(windows))]
    dir()
}

/// The WireGuard private key. The access token itself is never stored.
pub fn load_key() -> Option<String> {
    let read = |d: PathBuf| String::from_utf8(crate::platform::unprotect(&std::fs::read(d.join("key.bin")).ok()?)?).ok();
    if let Some(key) = read(key_dir()) {
        return Some(key);
    }
    // Older builds left it in the user's own folder: move it.
    #[cfg(windows)]
    if let Some(key) = read(dir()) {
        if save_key(&key).is_ok() {
            let _ = std::fs::remove_file(dir().join("key.bin"));
        }
        return Some(key);
    }
    None
}

pub fn save_key(key: &str) -> Result<(), String> {
    let blob = crate::platform::protect(key.as_bytes()).ok_or("Windows couldn't encrypt the key")?;
    #[cfg(windows)]
    crate::platform::admin_only(&key_dir())?;
    write_in(&key_dir(), "key.bin", &blob).map_err(|e| e.to_string())
}

pub fn forget_key() {
    let _ = std::fs::remove_file(key_dir().join("key.bin"));
    let _ = std::fs::remove_file(dir().join("key.bin"));
}

/// The Linux service's own records, in its root-only folder.
#[cfg(all(target_os = "linux", not(feature = "demo")))]
pub fn load_record<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    std::fs::read(dir().join(name)).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

#[cfg(all(target_os = "linux", not(feature = "demo")))]
pub fn save_record(name: &str, value: &impl Serialize) {
    if let Ok(d) = serde_json::to_vec(value) {
        let _ = write(name, &d);
    }
}

#[cfg(all(target_os = "linux", not(feature = "demo")))]
pub fn save_text(name: &str, text: Option<&str>) {
    match text {
        Some(t) => {
            let _ = write(name, t.as_bytes());
        }
        None => {
            let _ = std::fs::remove_file(dir().join(name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_or_partial_settings_files_keep_safe_defaults() {
        let s: Settings = serde_json::from_str(r#"{"auto_connect":true}"#).unwrap();
        assert!(s.auto_connect && s.kill_switch && s.leak_protection);
        assert_eq!(s.default_target, Target::Fastest);
    }
}
