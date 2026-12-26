//! The user-session side: tray, auto start, single instance, app list.
use super::bubble::{Bubble, Click};
use crate::{config::{TrayMenu, PAUSES}, icon::Mood};
use ksni::blocking::TrayMethods;
use std::{io::Write, os::unix::{fs::MetadataExt, net::{UnixListener, UnixStream}}, path::PathBuf, process::Command, sync::{Arc, OnceLock}};

#[derive(Clone, Copy)]
#[allow(dead_code)] // some only happen on Windows
pub enum TrayEvent {
    Open,
    Toggle,
    Quit,
    Connect,
    Disconnect,
    Shutdown,
    Pick(usize),
    Pause(u32),
    Resume,
}

type Handler = Arc<dyn Fn(TrayEvent) + Send + Sync>;
static HANDLER: OnceLock<Handler> = OnceLock::new();

struct Item {
    mood: Mood,
    busy: bool,
    tip: String,
    menu: TrayMenu,
    handler: Handler,
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "mininord".into()
    }
    fn title(&self) -> String {
        self.tip.clone()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: self.tip.clone(), ..Default::default() }
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let logo = std::fs::read(crate::config::dir().join("tray-logo.png")).ok();
        [16, 32, 64]
            .map(|n| {
                let mut data = logo.as_deref().and_then(|d| crate::icon::from_png(d, n, self.mood)).unwrap_or_else(|| crate::icon::rgba(n, self.mood));
                for p in data.chunks_exact_mut(4) {
                    p.rotate_right(1); // RGBA to ARGB
                }
                ksni::Icon { width: n as i32, height: n as i32, data }
            })
            .into()
    }
    fn activate(&mut self, _: i32, _: i32) {
        (self.handler)(TrayEvent::Open)
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{StandardItem, SubMenu};
        fn item(label: &str, e: TrayEvent) -> ksni::MenuItem<Item> {
            StandardItem { label: label.replace('_', "__"), activate: Box::new(move |t: &mut Item| (t.handler)(e)), ..Default::default() }.into()
        }
        let mut menu = vec![item("Open MiniNord", TrayEvent::Open), item(if self.busy { "Disconnect" } else { "Connect" }, TrayEvent::Toggle)];
        if self.menu.paused {
            menu.push(item("Resume now", TrayEvent::Resume));
        }
        if self.menu.connected {
            let submenu = PAUSES.iter().map(|&m| item(&format!("{m} minutes"), TrayEvent::Pause(m))).collect();
            menu.push(SubMenu { label: "Pause (VPN off)".into(), submenu, ..Default::default() }.into());
        }
        if !self.menu.picks.is_empty() {
            menu.push(ksni::MenuItem::Separator);
            menu.extend(self.menu.picks.iter().enumerate().map(|(i, l)| item(l, TrayEvent::Pick(i))));
            menu.push(ksni::MenuItem::Separator);
        }
        menu.push(item("Quit", TrayEvent::Quit));
        menu
    }
}

/// None when no tray host is running.
pub struct Tray(Option<ksni::blocking::Handle<Item>>, std::cell::Cell<bool>, Option<Bubble>);

impl Tray {
    pub fn new(handler: impl Fn(TrayEvent) + Send + Sync + 'static) -> Tray {
        let handler: Handler = Arc::new(handler);
        let _ = HANDLER.set(handler.clone());
        let clicked = handler.clone();
        let bubble = Bubble::start(move |click| {
            clicked(match click {
                Click::Open => TrayEvent::Open,
                Click::Connect => TrayEvent::Connect,
            })
        });
        let item = Item { mood: Mood::Off, busy: false, tip: "MiniNord: not connected".into(), menu: TrayMenu::default(), handler };
        // Waybar may start after us, so don't give up without a host.
        Tray(item.assume_sni_available(true).spawn().ok(), Default::default(), bubble)
    }
    pub fn set(&self, mood: Mood, busy: bool, tip: &str) {
        if let Some(b) = &self.2 {
            b.mood(mood);
        }
        if let Some(h) = &self.0 {
            h.update(|t| {
                t.mood = mood;
                t.busy = busy;
                t.tip = tip.into();
            });
        }
    }
    /// Her bubble says so. Without one (no layer shell) it's a notification.
    pub fn offer_update(&self, version: &str) {
        if self.1.get() {
            return;
        }
        if let Some(b) = &self.2 {
            return b.news();
        }
        let body = format!("Version {version} is here. Open MiniNord and press Install Update.");
        if let Ok(mut child) = std::process::Command::new("notify-send").args(["--app-name=MiniNord", "--icon=mininord", "Mini", &body]).spawn() {
            std::thread::spawn(move || child.wait());
        }
    }
    pub fn set_menu(&self, menu: TrayMenu) {
        if let Some(h) = &self.0 {
            h.update(|t| t.menu = menu);
        }
    }
    pub fn set_quiet(&self, on: bool) {
        self.1.set(on);
        if let Some(b) = &self.2 {
            b.quiet(on);
        }
    }
    pub fn reload_icons(&self) {
        if let Some(h) = &self.0 {
            h.update(|_| {});
        }
    }
}

fn runtime_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(crate::config::dir)
}

/// False if MiniNord already runs; it is asked to show its window, or to
/// connect or disconnect when started with `--connect` or `--disconnect`.
pub fn acquire_single_instance() -> bool {
    let path = runtime_dir().join("mininord-gui.sock");
    if let Ok(mut other) = UnixStream::connect(&path) {
        let has = |f: &str| std::env::args().any(|a| a == f);
        // An update restarts with `--connect` while the old copy is closing.
        let ask: &[u8] = match () {
            _ if has("--updated") => b"show",
            _ if has("--disconnect") => b"disconnect",
            _ if has("--connect") => b"connect",
            _ => b"show",
        };
        let _ = other.write_all(ask);
        return false;
    }
    let _ = std::fs::create_dir_all(runtime_dir());
    let _ = std::fs::remove_file(&path);
    if let Ok(listener) = UnixListener::bind(&path) {
        std::thread::spawn(move || {
            for mut c in listener.incoming().flatten() {
                let mut text = String::new();
                if std::io::Read::read_to_string(&mut c, &mut text).is_ok() {
                    let event = match text.as_str() {
                        "show" => TrayEvent::Open,
                        "connect" => TrayEvent::Connect,
                        "disconnect" => TrayEvent::Disconnect,
                        _ => continue,
                    };
                    if let Some(h) = HANDLER.get() {
                        h(event);
                    }
                }
            }
        });
    }
    true
}

pub fn set_auto_start(on: bool) -> Result<(), String> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    let file = base.join("autostart/mininord.desktop");
    if !on {
        let _ = std::fs::remove_file(file);
        return Ok(());
    }
    std::fs::create_dir_all(base.join("autostart")).map_err(|e| e.to_string())?;
    std::fs::write(file, "[Desktop Entry]\nType=Application\nName=MiniNord\nExec=/usr/bin/mininord --tray\nIcon=mininord\n").map_err(|e| e.to_string())
}

/// The key file is already private to the user (mode 0600).
pub fn protect(d: &[u8]) -> Option<Vec<u8>> {
    Some(d.to_vec())
}
pub fn unprotect(d: &[u8]) -> Option<Vec<u8>> {
    Some(d.to_vec())
}

/// Linux apps are picked from the running list instead.
pub fn pick_exe() -> Option<String> {
    None
}

/// Mini draws her own title bar, so Omarchy's (floating windows get one) is turned
/// off for her window. A config reload drops runtime rules, so it is set again then.
pub fn own_title_bar() {
    const RULE: &str = r#"if hl.plugin and hl.plugin.hyprbars then hl.window_rule({ name = "mininord-own-titlebar", match = { class = "^mininord$" }, ["hyprbars:no_bar"] = true }) end"#;
    let Some(sig) = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE") else { return };
    let apply = || {
        let _ = Command::new("hyprctl").args(["eval", RULE]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    };
    apply();
    let runtime = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default());
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader};
        let Ok(events) = std::os::unix::net::UnixStream::connect(runtime.join("hypr").join(sig).join(".socket2.sock")) else { return };
        for line in BufReader::new(events).split(b'\n') {
            let Ok(line) = line else { return };
            if line.starts_with(b"configreloaded>>") {
                apply();
            }
        }
    });
}

pub fn app_icon(style: u8) {
    let env = |k| std::env::var_os(k).map(std::path::PathBuf::from);
    let Some(data) = env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share"))) else { return };
    write_app_icon(&data, style);
}

/// The launcher, dock and title bars show the icon the package installed. In another
/// style, a copy of that one and a launcher entry of the user's own take their place.
/// Each style has its own file name, because title bars cache an icon by its path.
fn write_app_icon(data: &std::path::Path, style: u8) {
    const STYLES: [(&str, &[u8]); 2] = [("vinyl", include_bytes!("../../assets/vinyl/icon.png")), ("gruvbox", include_bytes!("../../assets/gruvbox/icon.png"))];
    const MARK: &str = "X-MiniNord-Style=";
    let icons = data.join("icons/hicolor/256x256/apps");
    let entry = data.join("applications/mininord.desktop");
    // a launcher entry the user made themselves is left alone
    let old = std::fs::read_to_string(&entry).ok();
    let ours = old.as_deref().is_none_or(|t| t.contains(MARK));
    let chosen = usize::from(style).checked_sub(1).and_then(|i| STYLES.get(i));

    // earlier versions wrote over the plain name
    let plain = icons.join("mininord.png");
    if std::fs::read(&plain).is_ok_and(|b| STYLES.iter().any(|(_, icon)| *icon == b.as_slice())) {
        let _ = std::fs::remove_file(&plain);
    }

    if let Some((name, icon)) = chosen {
        let file = icons.join(format!("mininord-{name}.png"));
        if std::fs::create_dir_all(&icons).and_then(|_| std::fs::write(&file, icon)).is_err() {
            return;
        }
        let text = include_str!("../../linux/mininord.desktop").replace("Icon=mininord", &format!("Icon={}", file.display()));
        let text = format!("{}\nTryExec=/usr/bin/mininord\n{MARK}{name}\n", text.trim_end());
        if ours && old.as_deref() != Some(text.as_str()) {
            // renamed into place: the title bars reread entries when the folder changes
            let tmp = entry.with_extension("tmp");
            let _ = entry.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &entry));
        }
    } else if ours && old.is_some() {
        let _ = std::fs::remove_file(&entry);
    }
}

pub fn pick_logo() -> Option<String> {
    let dialogs: [(&str, &[&str]); 2] = [("zenity", &["--file-selection", "--file-filter=Images | *.png *.ico"]), ("kdialog", &["--getopenfilename", ".", "*.png *.ico"])];
    let (name, args) = dialogs.into_iter().find(|(n, _)| std::path::Path::new("/usr/bin").join(n).exists())?;
    let out = Command::new(name).args(args).output().ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !path.is_empty()).then_some(path)
}

/// Programs this user is running, minus shells and desktop plumbing.
pub fn running_apps() -> Vec<String> {
    const SKIP: [&str; 14] = ["bash", "zsh", "fish", "sh", "dash", "systemd", "(sd-pam)", "dbus-daemon", "dbus-broker", "dbus-broker-launch", "pipewire", "wireplumber", "mininord", "Hyprland"];
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0);
    let Ok(dir) = std::fs::read_dir("/proc") else { return Vec::new() };
    let mut out: Vec<String> = dir
        .flatten()
        .filter(|e| e.metadata().is_ok_and(|m| m.uid() == uid))
        .filter_map(|e| super::tunnel::app_of(e.file_name().to_str()?.parse().ok()?))
        .filter(|a| {
            let name = a.rsplit('/').next().unwrap_or(a);
            !SKIP.contains(&name) && !name.starts_with("xdg-") && !a.starts_with("/usr/lib/systemd")
        })
        .collect();
    out.sort_by_key(|p| p.rsplit('/').next().unwrap_or(p).to_lowercase());
    out.dedup();
    out
}

#[cfg(test)]
mod icon_tests {
    #[test]
    fn style_icon_follows_the_style() {
        let data = std::env::temp_dir().join(format!("mininord-icon-{}", std::process::id()));
        let entry = data.join("applications/mininord.desktop");
        let text = || std::fs::read_to_string(&entry).unwrap_or_default();
        for (style, name) in [(1, "vinyl"), (2, "gruvbox")] {
            super::write_app_icon(&data, style);
            let file = data.join(format!("icons/hicolor/256x256/apps/mininord-{name}.png"));
            assert!(file.exists() && text().contains(&format!("Icon={}\n", file.display())));
        }
        super::write_app_icon(&data, 0);
        assert!(!entry.exists());
        std::fs::write(&entry, "[Desktop Entry]\nName=Mine\n").unwrap();
        for style in [1, 0] {
            super::write_app_icon(&data, style);
            assert_eq!(text(), "[Desktop Entry]\nName=Mine\n");
        }
        let _ = std::fs::remove_dir_all(&data);
    }
}
