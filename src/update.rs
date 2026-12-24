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

/// CI stamps each build with its run number; local builds are 0.
pub fn build() -> u32 {
    option_env!("MININORD_BUILD").and_then(|b| b.parse().ok()).unwrap_or(0)
}

#[derive(Clone, Debug)]
pub struct Release {
    pub build: u32,
    url: String,
    sha256: String,
}

fn parse(json: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let build = v["tag_name"].as_str().and_then(|t| t.strip_prefix('b')).and_then(|n| n.parse().ok()).ok_or("Unexpected release tag")?;
    let asset = v["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"] == ASSET)).ok_or("Release has no build for this system")?;
    let url = asset["browser_download_url"].as_str().filter(|u| u.starts_with(DOWNLOADS)).ok_or("Unexpected download address")?;
    let sha256 = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or("Release has no checksum")?;
    Ok(Release { build, url: url.into(), sha256: sha256.to_lowercase() })
}

/// The newer release, if there is one.
pub fn check() -> Result<Option<Release>, String> {
    let body = crate::nord::agent()?.get(LATEST).call().map_err(|e| format!("Update check failed: {e}"))?.into_string().map_err(|e| e.to_string())?;
    let r = parse(&body)?;
    Ok((r.build > build()).then_some(r))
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

/// Download, verify and hand the package to pacman, which asks for the password.
#[cfg(target_os = "linux")]
pub fn install(r: &Release) -> Result<PathBuf, String> {
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR isn't set")?);
    let file = dir.join(ASSET);
    std::fs::write(&file, download(r)?).map_err(|e| format!("Can't write the update: {e}"))?;
    let status = std::process::Command::new("pkexec").args(["pacman", "-U", "--noconfirm"]).arg(&file).status();
    let _ = std::fs::remove_file(&file);
    match status {
        Ok(s) if s.success() => Ok("/usr/bin/mininord".into()),
        Ok(_) => Err("The update wasn't installed".into()),
        Err(e) => Err(format!("Can't run pkexec: {e}")),
    }
}

/// Download, verify and swap the running exe. Windows lets a running program be
/// renamed, just not overwritten. Returns the path to start.
#[cfg(not(target_os = "linux"))]
pub fn install(r: &Release) -> Result<PathBuf, String> {
    let data = download(r)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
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
    let stamp = config::dir().join("installed-build");
    let installed: u32 = std::fs::read_to_string(&stamp).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    if build() >= installed && crate::platform::set_auto_start(true).is_ok() {
        let _ = std::fs::write(stamp, build().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_release_and_refuses_foreign_downloads() {
        let ok = format!(r#"{{"tag_name":"b12","assets":[{{"name":"{ASSET}","browser_download_url":"{DOWNLOADS}b12/x","digest":"sha256:AB"}}]}}"#);
        let r = parse(&ok).unwrap();
        assert_eq!((r.build, r.sha256.as_str()), (12, "ab"));
        assert!(parse(&ok.replace("github.com/asidius", "example.com/x")).is_err());
    }
}
