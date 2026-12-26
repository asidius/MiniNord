//! Self-update from this repository's GitHub releases.
use crate::config;
use sha2::{Digest, Sha256};
use std::{io::Read, path::PathBuf};

const LATEST: &str = "https://api.github.com/repos/asidius/MiniNord/releases/latest";
#[cfg(not(target_os = "linux"))]
const ASSET: &str = "MiniNord.exe";
#[cfg(target_os = "linux")]
const ASSET: &str = "mininord-x86_64.pkg.tar.zst";
const DOWNLOADS: &str = "https://github.com/asidius/MiniNord/releases/download/";

pub type Version = (u32, u32, u32);

fn number(s: &str) -> Option<Version> {
    let mut parts = s.split('.').map(|p| p.parse().ok());
    let v = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(v)
}

pub fn show((major, minor, patch): Version) -> String {
    format!("{major}.{minor}.{patch}")
}

/// CI stamps each release with its version; local builds are 0.0.0.
pub fn version() -> Version {
    option_env!("MININORD_VERSION").and_then(number).unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: Version,
    url: String,
    sha256: String,
}

fn parse(json: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let version = v["tag_name"].as_str().and_then(|t| t.strip_prefix('v')).and_then(number).ok_or("Unexpected release tag")?;
    let asset = v["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"] == ASSET)).ok_or("Release has no build for this system")?;
    let url = asset["browser_download_url"].as_str().filter(|u| u.starts_with(DOWNLOADS)).ok_or("Unexpected download address")?;
    let sha256 = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or("Release has no checksum")?;
    Ok(Release { version, url: url.into(), sha256: sha256.to_lowercase() })
}

/// The newer release, if there is one.
pub fn check() -> Result<Option<Release>, String> {
    let body = crate::nord::agent()?.get(LATEST).call().map_err(|e| format!("Update check failed: {e}"))?.into_string().map_err(|e| e.to_string())?;
    let r = parse(&body)?;
    Ok((r.version > version()).then_some(r))
}

#[cfg(not(target_os = "linux"))]
fn old_path(exe: &std::path::Path) -> PathBuf {
    exe.with_extension("old.exe")
}

fn download(r: &Release) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    let response = crate::nord::agent()?.get(&r.url).call().map_err(|e| format!("Download failed: {e}"))?;
    response.into_reader().take(100 << 20).read_to_end(&mut data).map_err(|e| format!("Download failed: {e}"))?;
    let got: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if got != r.sha256 {
        return Err("Download didn't match its checksum".into());
    }
    Ok(data)
}

/// Ask for the password and let the root copy do the whole update. Nothing this
/// user can write is ever handed to pacman.
#[cfg(target_os = "linux")]
pub fn install(_: &Release) -> Result<PathBuf, String> {
    match std::process::Command::new("pkexec").args(["/usr/bin/mininord", "--self-update"]).status() {
        Ok(s) if s.success() => Ok("/usr/bin/mininord".into()),
        Ok(_) => Err("The update wasn't installed".into()),
        Err(e) => Err(format!("Can't run pkexec: {e}")),
    }
}

/// Runs as root: fetch the newest release, verify it and install it.
#[cfg(target_os = "linux")]
pub fn self_update() -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } != 0 {
        return Err("The update needs administrator rights".into());
    }
    let release = check()?.ok_or("Already up to date")?;
    let data = download(&release)?;
    let dir = std::path::Path::new("/var/cache/mininord");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).map_err(|e| e.to_string())?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    let file = dir.join(ASSET);
    std::fs::write(&file, data).map_err(|e| format!("Can't write the update: {e}"))?;
    let status = std::process::Command::new("/usr/bin/pacman").args(["-U", "--noconfirm"]).arg(&file).status();
    let _ = std::fs::remove_file(&file);
    match status {
        Ok(s) if s.success() => Ok(()),
        _ => Err("pacman didn't install the update".into()),
    }
}

/// Download, verify and swap the running exe. Windows lets a running program be
/// renamed, just not overwritten. Returns the path to start.
#[cfg(not(target_os = "linux"))]
pub fn install(r: &Release) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Anywhere else, another program could swap the file before it runs elevated.
    let installed = crate::platform::install_dir().join("MiniNord.exe");
    if !exe.to_string_lossy().eq_ignore_ascii_case(&installed.to_string_lossy()) {
        return Err("Run MiniNord-Setup.exe from the releases page to update this copy".into());
    }
    let data = download(r)?;
    let new = exe.with_extension("new.exe");
    std::fs::write(&new, &data).map_err(|e| format!("Can't write the update: {e}"))?;
    let old = old_path(&exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| format!("Can't replace the app: {e}"))?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(format!("Can't replace the app: {e}"));
    }
    Ok(exe)
}

/// Run at start: remove the previous version and keep the auto-start copy
/// current, without ever replacing a newer copy with an older one.
pub fn tidy(auto_start: bool) {
    #[cfg(not(target_os = "linux"))]
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_path(&exe));
    }
    if !auto_start {
        return;
    }
    let stamp = config::dir().join("installed-version");
    let installed = std::fs::read_to_string(&stamp).ok().and_then(|s| number(s.trim())).unwrap_or_default();
    if version() >= installed && crate::platform::set_auto_start(true).is_ok() {
        let _ = std::fs::write(stamp, show(version()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_release_and_refuses_foreign_downloads() {
        let ok = format!(r#"{{"tag_name":"v1.2.10","assets":[{{"name":"{ASSET}","browser_download_url":"{DOWNLOADS}v1.2.10/x","digest":"sha256:AB"}}]}}"#);
        let r = parse(&ok).unwrap();
        assert_eq!((r.version, r.sha256.as_str()), ((1, 2, 10), "ab"));
        assert!(r.version > (1, 2, 9) && r.version < (1, 3, 0));
        assert!(parse(&ok.replace("\"v1.2.10\"", "\"b12\"")).is_err());
        assert!(parse(&ok.replace("github.com/asidius", "example.com/x")).is_err());
    }
}
