//! A short history of what the VPN did, for the "copy report" button.
//! Keys, tokens and your own IP address are never written here.
use std::{io::Write, path::{Path, PathBuf}};

/// Past this the older half is dropped.
const LIMIT: u64 = 128 * 1024;

fn path() -> PathBuf {
    // On Windows the app is elevated, so the log stays where only an
    // administrator can write: nothing else can point it at another file.
    #[cfg(windows)]
    return crate::platform::install_dir().join("mininord.log");
    #[cfg(not(windows))]
    crate::config::dir().join("mininord.log")
}

/// Folders under the user's home would carry their name.
fn scrub(line: &str, home: &str) -> String {
    let line = line.replace(['\r', '\n'], " ");
    if home.len() < 4 { line } else { line.replace(home, "~") }
}

fn append(file: &Path, line: &str) {
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(file).is_ok_and(|m| m.len() > LIMIT) {
        if let Ok(old) = std::fs::read_to_string(file) {
            let lines: Vec<&str> = old.lines().collect();
            let _ = std::fs::write(file, lines[lines.len() / 2..].join("\n") + "\n");
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(file) {
        let _ = writeln!(f, "{line}");
    }
}

pub fn add(text: &str) {
    let t = crate::clock::now();
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    append(&path(), &format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}  {}", t.year, t.month, t.day, t.hour, t.minute, t.second, scrub(text, &home)));
}

/// The newest `n` lines.
pub fn tail(n: usize) -> String {
    let all = std::fs::read_to_string(path()).unwrap_or_default();
    let lines: Vec<&str> = all.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_names_out_and_stays_small() {
        assert_eq!(scrub("Can't write /home/sam/x\nnow", "/home/sam"), "Can't write ~/x now");
        let file = std::env::temp_dir().join(format!("mininord-log-test-{}", std::process::id()));
        for i in 0..3000 {
            append(&file, &format!("line {i} {}", "x".repeat(90)));
        }
        let size = std::fs::metadata(&file).unwrap().len();
        let text = std::fs::read_to_string(&file).unwrap();
        let _ = std::fs::remove_file(&file);
        assert!(size <= LIMIT + 200 && text.contains("line 2999 ") && !text.contains("line 0 "));
    }
}
