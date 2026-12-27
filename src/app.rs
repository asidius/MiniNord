//! UI glue. Everything here runs on the UI thread.
use crate::{clock, config::{self, Settings, Target, TrayMenu}, engine::{Command, Status}, icon::Mood, log, nord::{self, Country, Server}, mini, story, platform, update, platform::{Tray, TrayEvent}};
use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{cell::RefCell, rc::Rc, sync::{atomic::{AtomicU64, Ordering}, mpsc::{channel, Sender}}, time::{Duration, Instant, SystemTime}};

/// Bumped to stop the internet check belonging to an old connection.
static CHECK: AtomicU64 = AtomicU64::new(0);

slint::include_modules!();

struct App {
    window: Option<MainWindow>,
    tray: Tray,
    engine: Sender<Command>,
    worker: Option<std::thread::JoinHandle<()>>,
    settings: Settings,
    countries: Vec<Country>,
    /// Country whose servers are listed, with those servers once loaded.
    open: Option<(u32, Vec<Server>)>,
    search: String,
    status: Status,
    message: String,
    busy: bool,
    release: Option<update::Release>,
    /// The version she has already announced, and whether that was brushed off.
    announced: update::Version,
    brushed_off: bool,
    /// When the last update check finished, and whether it failed.
    checked: Option<(Instant, bool)>,
    checking: bool,
    update_timer: slint::Timer,
    update_note: String,
    /// Whether traffic gets through the current connection; None until checked.
    online: Option<bool>,
    retrying: bool,
    /// Which line Mini is saying, and for which mood.
    said: std::cell::Cell<Option<(Mood, usize)>>,
    /// Her expression; `ticker` redraws it while the window is open.
    face: RefCell<mini::Mini>,
    clock: std::time::Instant,
    ticker: slint::Timer,
    /// Waiting for the tunnel to come down before doing this.
    after_off: Option<After>,
    /// What the current connection was asked for, to go back to after a pause.
    requested: Target,
    /// When the pause ends. Wall clock, so time asleep counts.
    paused: Option<SystemTime>,
    /// When the current server connected, and the address it gives us.
    since: Option<Instant>,
    ip: Option<String>,
    /// Automatic server changes since traffic last got through.
    switches: u32,
    /// Runs the pause countdown and the connection details.
    clockwork: slint::Timer,
    /// Occasions already clicked past, with the day of the month.
    remarked: Vec<(&'static str, u32)>,
    /// The tray menu as last built, and what each of its picks connects to.
    menu: RefCell<(TrayMenu, Vec<Target>)>,
    /// Programs listed to pick from for split tunnel.
    running: Vec<String>,
}

#[derive(Clone, Copy)]
enum After {
    Quit,
    SignOut,
}

/// The Linux service wanted a password and didn't get it: show what still applies.
#[cfg(all(target_os = "linux", not(feature = "demo")))]
pub fn refused(kept: Settings, why: String) {
    later(move |a| {
        a.after_off = None;
        let s = &mut a.settings;
        s.kill_switch = kept.kill_switch;
        s.leak_protection = kept.leak_protection;
        s.allow_lan = kept.allow_lan;
        s.custom_dns_on = kept.custom_dns_on;
        s.custom_dns = kept.custom_dns;
        s.split_enabled = kept.split_enabled;
        s.split_apps = kept.split_apps;
        s.boot_block = kept.boot_block;
        config::save(&a.settings);
        a.message = why;
        a.paused = None;
        a.refresh();
    });
}

thread_local!(static APP: RefCell<Option<Rc<RefCell<App>>>> = const { RefCell::new(None) });

/// Run `f` against the app. Safe to queue from any thread via `later`.
fn with(f: impl FnOnce(&mut App)) {
    let app = APP.with(|a| a.borrow().clone());
    if let Some(app) = app {
        // Busy only if a modal dialog re-entered the event loop; drop the event.
        if let Ok(mut a) = app.try_borrow_mut() {
            f(&mut a);
        }
    }
}

fn later(f: impl FnOnce(&mut App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || with(f));
}

fn row(title: impl Into<SharedString>, detail: impl Into<SharedString>, kind: i32, id: i32, default: bool) -> Row {
    Row { title: title.into(), detail: detail.into(), kind, id, default, tag: SharedString::new(), load: -1, can_fav: false, fav: false }
}

/// The same choice, even if a server's load has changed since.
fn same(a: &Target, b: &Target) -> bool {
    match (a, b) {
        (Target::Server(x), Target::Server(y)) => x.hostname == y.hostname,
        (Target::Country(x, _), Target::Country(y, _)) => x == y,
        _ => a == b,
    }
}

/// Favourites first, then the latest servers that aren't already among them.
fn picks(s: &Settings) -> Vec<(String, Target)> {
    let mut out: Vec<(String, Target)> = s.favourites.iter().take(8).map(|t| (t.label(), t.clone())).collect();
    let recent = s.recent.iter().map(|r| Target::Server(r.clone())).filter(|t| !s.favourites.iter().any(|f| same(f, t)));
    out.extend(recent.take(3).map(|t| (format!("Recent: {}", t.label()), t)));
    out
}

/// Newest first, one entry per server, five at most.
fn remember(recent: &mut Vec<Server>, server: &Server) {
    recent.retain(|r| r.hostname != server.hostname);
    recent.insert(0, Server { ping: None, ..server.clone() });
    recent.truncate(5);
}

fn size(bytes: u64) -> String {
    match bytes {
        0..=999_999 => format!("{} KB", bytes / 1000),
        1_000_000..=999_999_999 => format!("{} MB", bytes / 1_000_000),
        _ => format!("{:.1} GB", bytes as f64 / 1e9),
    }
}

fn clock_text(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

fn os_name() -> String {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let cmd = crate::win::system32().join("cmd.exe");
        let out = std::process::Command::new(cmd).args(["/c", "ver"]).creation_flags(0x0800_0000).output();
        out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|_| "Windows".into())
    }
    #[cfg(not(windows))]
    {
        let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
        let name = release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).unwrap_or("Linux").trim_matches('"').to_string();
        let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
        format!("{name}, kernel {}", kernel.trim())
    }
}

/// Something that differs from one call to the next, to vary what Mini says.
fn seed() -> usize {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize / 100 + d.as_secs() as usize)
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// Servers to move through by itself before leaving it to you.
const SWITCHES: u32 = 2;

const KIND_FASTEST: i32 = 0;
const KIND_COUNTRY: i32 = 1;
const KIND_SERVER: i32 = 2;
const KIND_FAVOURITE: i32 = 3;
const KIND_PING: i32 = 4;

impl App {
    fn rows(&self) -> Vec<Row> {
        let q = self.search.to_lowercase();
        let target = &self.settings.default_target;
        let starred = |t: &Target| self.settings.favourites.iter().any(|f| same(f, t));
        let mut out = Vec::new();
        if let Some((id, servers)) = &self.open {
            let (name, code) = self.countries.iter().find(|c| c.id == *id).map(|c| (c.name.clone(), c.code.clone())).unwrap_or_default();
            let fastest = Target::Country(*id, name.clone());
            out.push(Row { tag: code.as_str().into(), can_fav: true, fav: starred(&fastest), ..row(format!("Fastest in {name}"), "Picked by Nord", KIND_COUNTRY, *id as i32, same(target, &fastest)) });
            out.push(Row { tag: code.as_str().into(), ..row(format!("Lowest ping in {name}"), "Measured from here", KIND_PING, *id as i32, matches!(target, Target::LowestPing(Some((c, _))) if c == id)) });
            for (i, s) in servers.iter().enumerate() {
                if q.is_empty() || s.name.to_lowercase().contains(&q) || s.city.to_lowercase().contains(&q) || s.hostname.contains(&q) {
                    let this = Target::Server(s.clone());
                    out.push(Row { tag: code.as_str().into(), load: s.load as i32, can_fav: true, fav: starred(&this), ..row(&s.name, format!("{} {}%", s.city, s.load), KIND_SERVER, i as i32, same(target, &this)) });
                }
            }
        } else {
            if q.is_empty() {
                for (i, f) in self.settings.favourites.iter().enumerate() {
                    out.push(Row { tag: "<3".into(), can_fav: true, fav: true, ..row(f.label(), "Favourite", KIND_FAVOURITE, i as i32, same(target, f)) });
                }
                out.push(Row { tag: "**".into(), ..row("Fastest server", "Anywhere, picked by Nord", KIND_FASTEST, 0, *target == Target::Fastest) });
                out.push(Row { tag: "ms".into(), ..row("Lowest ping", "For gaming", KIND_PING, 0, *target == Target::LowestPing(None)) });
            }
            // Already alphabetical: `nord::countries` sorts them.
            let list: Vec<&Country> = self.countries.iter().filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q) || c.code.to_lowercase() == q || c.cities.iter().any(|x| x.name.to_lowercase().contains(&q))).collect();
            for c in list {
                let detail = if c.server_count == 1 { "1 server".into() } else { format!("{} servers", c.server_count) };
                let fastest = Target::Country(c.id, c.name.clone());
                out.push(Row { tag: c.code.as_str().into(), can_fav: true, fav: starred(&fastest), ..row(&c.name, detail, KIND_COUNTRY, c.id as i32, same(target, &fastest)) });
            }
        }
        out
    }

    fn refresh(&self) {
        let (state, title, detail) = match &self.status {
            Status::Off => (0, "Not connected".to_string(), format!("Default: {}", self.settings.default_target.label())),
            Status::Connecting(n) => (1, "Connecting".to_string(), n.clone()),
            Status::Connected(s) => (2, "Connected".to_string(), format!("{} · {}", s.name, s.city)),
            Status::Waiting { reason, blocked } => (1, if *blocked { "Internet blocked" } else { "Reconnecting" }.to_string(), reason.clone()),
        };
        let mood = match &self.status {
            Status::Off => Mood::Off,
            Status::Waiting { .. } => Mood::Retry,
            Status::Connecting(_) if self.retrying => Mood::Retry,
            Status::Connecting(_) => Mood::Busy,
            Status::Connected(_) => match self.online {
                None => Mood::Checking,
                Some(true) => Mood::Secured,
                Some(false) => Mood::NoNet,
            },
        };
        let note = if mood == Mood::NoNet { " (no internet)" } else { "" };
        let note = if self.paused.is_some() && self.status == Status::Off { " (paused)" } else { note };
        self.tray.set(mood, state != 0, &format!("MiniNord: {title}{note}"));
        self.update_menu();
        let Some(w) = &self.window else { return };
        let (scene, tag, note) = match mood {
            Mood::Off => (0, "NOT CONNECTED · EXPOSED".to_string(), String::new()),
            Mood::Busy => (1, format!("CONNECTING · {detail}"), String::new()),
            Mood::Checking => (2, format!("CONNECTED · {detail}"), String::new()),
            Mood::Secured => (3, format!("SECURED · {detail}"), String::new()),
            Mood::NoNet => (4, "CONNECTED · NO INTERNET".to_string(), String::new()),
            Mood::Retry => (5, title.to_uppercase(), detail),
        };
        let index = match self.said.get() {
            Some((m, i)) if m == mood => i,
            last => story::pick(mood, last.map(|l| l.1), seed()),
        };
        self.said.set(Some((mood, index)));
        w.set_mood(scene);
        w.set_tag(tag.to_uppercase().into());
        // A new build is worth mentioning when nothing is going wrong.
        let remark = self.occasion(mood);
        let line = match (&self.release, remark) {
            (Some(r), _) if !self.brushed_off && matches!(mood, Mood::Off | Mood::Secured) => story::update_ready(&update::show(r.version)),
            (_, Some((_, _, remark))) => remark.to_string(),
            _ => story::lines(mood)[index % story::lines(mood).len()].to_string(),
        };
        self.face.borrow_mut().say(self.now(), mood, &line);
        self.draw_face();
        // A warning, if there is one, matters more than the retry reason.
        w.set_note(if self.message.is_empty() { note } else { self.message.clone() }.into());
        w.set_default_label(self.settings.default_target.label().to_uppercase().into());
        w.set_message(self.message.as_str().into());
        w.set_busy(self.busy);
        w.set_update_ready(self.release.is_some());
        w.set_update_note(self.update_note.as_str().into());
        w.set_version(format!("version {}", update::show(update::version())).into());
        w.set_logged_in(platform::has_key());
        let s = &self.settings;
        w.set_auto_start(s.auto_start);
        w.set_auto_connect(s.auto_connect);
        w.set_kill_switch(s.kill_switch);
        w.set_leak_protection(s.leak_protection);
        w.set_allow_lan(s.allow_lan);
        w.set_boot_block(s.boot_block);
        w.set_quiet(s.quiet);
        w.set_hide_taskbar(s.hide_taskbar);
        w.set_win_launcher(s.win_launcher);
        w.set_can_pause(self.status != Status::Off);
        self.draw_details();
        w.set_split_enabled(s.split_enabled);
        w.set_custom_dns_on(s.custom_dns_on);
        w.set_split_apps(model(s.split_apps.iter().map(|p| row(file_name(p), p.as_str(), 0, 0, false)).collect()));
        w.set_running(model(self.running.iter().map(|p| row(file_name(p), p.as_str(), 0, 0, s.split_apps.iter().any(|a| a.eq_ignore_ascii_case(p)))).collect()));
        w.set_country_open(self.open.is_some());
        w.set_list_title(self.open.as_ref().and_then(|(id, _)| self.countries.iter().find(|c| c.id == *id)).map(|c| c.name.clone()).unwrap_or_default().into());
        w.set_rows(model(self.rows()));
    }

    fn connect(&mut self, target: Option<Target>) {
        if !platform::has_key() {
            self.message = "Add your access token first".into();
        } else {
            let mut s = self.settings.clone();
            if let Some(t) = target {
                s.default_target = t;
            }
            self.message.clear();
            self.paused = None;
            self.switches = 0;
            self.requested = s.default_target.clone();
            log::add(&format!("connect: {}", self.requested.label()));
            let _ = self.engine.send(Command::Connect(s));
        }
        self.refresh();
    }

    fn toggle(&mut self) {
        if self.status == Status::Off {
            self.connect(None);
        } else {
            self.paused = None;
            log::add("disconnect");
            let _ = self.engine.send(Command::Disconnect);
        }
    }

    /// Drop the VPN, kill switch included, and come back by itself.
    fn pause(&mut self, minutes: u32) {
        if self.status == Status::Off {
            return;
        }
        log::add(&format!("paused for {minutes} minutes"));
        self.paused = Some(SystemTime::now() + Duration::from_secs(u64::from(minutes) * 60));
        let _ = self.engine.send(Command::Disconnect);
        self.refresh();
    }

    fn resume(&mut self) {
        if self.paused.take().is_some() {
            let back = self.requested.clone();
            self.connect(Some(back));
        }
    }

    /// Once a second.
    fn second(&mut self) {
        // The Omarchy installer changes the look while we run.
        let style = config::load_style();
        if style != crate::icon::style() {
            self.restyle(style);
        }
        if let Some(until) = self.paused {
            if SystemTime::now() >= until {
                self.resume();
            }
        }
        if self.window.as_ref().is_some_and(|w| !w.window().is_minimized()) {
            self.draw_details();
        }
    }

    fn hours_up(&self) -> u64 {
        self.since.map_or(0, |s| s.elapsed().as_secs() / 3600)
    }

    /// Something about the date or the hour, when things are calm, until it's
    /// clicked past.
    fn occasion(&self, mood: Mood) -> Option<(&'static str, u32, &'static str)> {
        if !matches!(mood, Mood::Off | Mood::Secured) {
            return None;
        }
        let t = clock::now();
        let (key, line) = story::occasion(t.month, t.day, t.hour, self.hours_up())?;
        (!self.remarked.contains(&(key, t.day))).then_some((key, t.day, line))
    }

    /// The line under the picture: address, time, ping and data used.
    fn draw_details(&self) {
        let Some(w) = &self.window else { return };
        let mut parts = Vec::new();
        if let Some(until) = self.paused.filter(|_| self.status == Status::Off) {
            let left = until.duration_since(SystemTime::now()).map_or(0, |d| d.as_secs());
            parts.push(format!("PAUSED, VPN OFF · back in {}", clock_text(left)));
        } else if let Status::Connected(s) = &self.status {
            parts.extend(self.ip.clone());
            parts.extend(self.since.map(|t| clock_text(t.elapsed().as_secs())));
            parts.extend(s.ping.map(|p| format!("{p} ms")));
            parts.extend(platform::traffic().map(|(rx, tx)| format!("↓{} ↑{}", size(rx), size(tx))));
        }
        w.set_details(parts.join(" · ").into());
    }

    fn update_menu(&self) {
        let (labels, targets): (Vec<_>, Vec<_>) = picks(&self.settings).into_iter().unzip();
        let menu = TrayMenu { picks: labels, connected: self.status != Status::Off, paused: self.paused.is_some() && self.status == Status::Off };
        let mut last = self.menu.borrow_mut();
        last.1 = targets;
        if last.0 != menu {
            last.0 = menu.clone();
            self.tray.set_menu(menu);
        }
    }

    fn pick_from_tray(&mut self, i: usize) {
        let target = self.menu.borrow().1.get(i).cloned();
        if let Some(t) = target {
            if platform::has_key() {
                self.connect(Some(t));
            } else {
                self.show();
            }
        }
    }

    fn toggle_favourite(&mut self, kind: i32, id: i32) {
        if let Some(t) = self.target_of(kind, id) {
            self.change(false, |s| {
                let had = s.favourites.len();
                s.favourites.retain(|f| !same(f, &t));
                if s.favourites.len() == had {
                    s.favourites.push(match t {
                        Target::Server(x) => Target::Server(Server { ping: None, ..x }),
                        other => other,
                    });
                }
            });
        }
    }

    /// Everything useful for working out what went wrong. No keys, no tokens,
    /// none of your own addresses.
    fn report(&self) -> String {
        let s = &self.settings;
        let on = |b: bool| if b { "on" } else { "off" };
        let status = match &self.status {
            Status::Off => "off".to_string(),
            Status::Connecting(n) => format!("connecting to {n}"),
            Status::Connected(x) => format!("connected to {} ({}), internet {}", x.name, x.city, match self.online {
                Some(true) => "working",
                Some(false) => "NOT working",
                None => "not checked",
            }),
            Status::Waiting { reason, blocked } => format!("waiting: {reason}{}", if *blocked { " (blocked)" } else { "" }),
        };
        format!(
            "MiniNord {} on {}\nStatus: {status}\nDefault: {}\nKill switch {}, leak protection {}, local network {}, block until connected {}\nStart at sign-in {}, auto connect {}, quiet {}\nCustom DNS: {}\nSplit tunnel {} ({} apps)\n\nRecent events:\n{}\n",
            update::show(update::version()),
            os_name(),
            s.default_target.label(),
            on(s.kill_switch), on(s.leak_protection), on(s.allow_lan), on(s.boot_block),
            on(s.auto_start), on(s.auto_connect), on(s.quiet),
            if s.custom_dns_on { s.custom_dns.as_str() } else { "off" },
            on(s.split_enabled), s.split_apps.len(),
            log::tail(80),
        )
    }

    fn copy_report(&mut self) {
        let text = self.report();
        if let Some(w) = &self.window {
            w.set_report(text.into());
            w.invoke_copy_report_text();
            self.update_note = "Report copied, paste it to send".into();
        }
        self.refresh();
    }

    fn target_of(&self, kind: i32, id: i32) -> Option<Target> {
        match kind {
            KIND_FASTEST => Some(Target::Fastest),
            KIND_FAVOURITE => self.settings.favourites.get(id as usize).cloned(),
            KIND_PING if id == 0 => Some(Target::LowestPing(None)),
            KIND_PING => self.countries.iter().find(|c| c.id as i32 == id).map(|c| Target::LowestPing(Some((c.id, c.name.clone())))),
            KIND_COUNTRY => self.countries.iter().find(|c| c.id as i32 == id).map(|c| Target::Country(c.id, c.name.clone())),
            _ => self.open.as_ref().and_then(|(_, s)| s.get(id as usize)).map(|s| Target::Server(s.clone())),
        }
    }

    fn open_country(&mut self, id: u32) {
        self.open = Some((id, Vec::new()));
        self.search.clear();
        self.busy = true;
        self.message.clear();
        if let Some(w) = &self.window {
            w.set_search(SharedString::new());
        }
        std::thread::spawn(move || {
            let result = nord::servers(Some(id), 5000);
            later(move |a| {
                if a.open.as_ref().is_some_and(|o| o.0 == id) {
                    a.busy = false;
                    match result {
                        Ok(mut list) => {
                            list.sort_by(|x, y| (x.load, &x.name).cmp(&(y.load, &y.name)));
                            a.open = Some((id, list));
                        }
                        Err(e) => a.message = e,
                    }
                    a.refresh();
                }
            });
        });
        self.refresh();
    }

    fn fetch_countries(&self) {
        std::thread::spawn(|| {
            let result = nord::countries();
            later(move |a| {
                match result {
                    Ok(c) => {
                        config::save_countries(&c);
                        a.countries = c;
                    }
                    Err(e) if a.countries.is_empty() => a.message = e,
                    Err(_) => {}
                }
                a.refresh();
            });
        });
    }

    /// Runs every minute, so a build published while we sit in the tray is
    /// noticed, and a check the kill switch or a slow network ate is retried.
    fn check_update_if_due(&mut self) {
        if self.release.is_none() && self.checked.is_some_and(|(at, failed)| update_due(at.elapsed(), failed)) {
            self.check_update(false);
        }
    }

    fn check_update(&mut self, asked: bool) {
        if self.checking && !asked {
            return;
        }
        self.checking = true;
        if asked {
            self.update_note = "Checking...".into();
            self.refresh();
        }
        std::thread::spawn(move || {
            let result = update::check();
            later(move |a| {
                a.checking = false;
                a.checked = Some((Instant::now(), result.is_err()));
                match result {
                    Ok(Some(r)) => {
                        a.update_note = format!("Version {} is available", update::show(r.version));
                        // Once per version, however often it's seen.
                        if r.version > a.announced {
                            a.announced = r.version;
                            a.brushed_off = false;
                            a.tray.offer_update(&update::show(r.version));
                        }
                        a.release = Some(r);
                    }
                    Ok(None) if asked => a.update_note = "Up to date".into(),
                    Err(e) if asked => a.update_note = e,
                    _ => {}
                }
                a.refresh();
            });
        });
    }

    fn install_update(&mut self) {
        let Some(release) = self.release.take() else { return };
        self.update_note = "Downloading...".into();
        self.refresh();
        std::thread::spawn(move || {
            let result = update::install(&release);
            later(move |a| match result {
                Ok(exe) => {
                    let mut cmd = std::process::Command::new(exe);
                    cmd.arg("--updated");
                    let live = a.status != Status::Off;
                    if live {
                        cmd.arg("--connect");
                    }
                    match cmd.spawn() {
                        Ok(_) if live && a.settings.kill_switch => a.stop(Command::Handover),
                        Ok(_) => a.quit(),
                        Err(e) => {
                            a.update_note = format!("Updated. Restart MiniNord ({e})");
                            a.refresh();
                        }
                    }
                }
                Err(e) => {
                    a.update_note = e;
                    a.release = Some(release);
                    a.refresh();
                }
            });
        });
    }

    fn set_logo(&mut self, path: &str) {
        let target = config::dir().join(if path.to_lowercase().ends_with(".ico") { "tray-on.ico" } else { "tray-logo.png" });
        let _ = std::fs::create_dir_all(config::dir());
        let usable = std::fs::read(path).ok().filter(|d| path.to_lowercase().ends_with(".ico") || crate::icon::from_png(d, 16, Mood::Secured).is_some());
        match usable {
            Some(data) => {
                self.reset_logo();
                if let Err(e) = std::fs::write(&target, &data) {
                    self.message = format!("Can't save the logo: {e}");
                } else if target.ends_with("tray-on.ico") {
                    // One .ico serves both states; a PNG is tinted instead.
                    let _ = std::fs::write(config::dir().join("tray-off.ico"), &data);
                }
                self.tray.reload_icons();
            }
            None => self.message = "That image can't be read. Use a PNG or ICO file".into(),
        }
        self.refresh();
    }

    fn reset_logo(&mut self) {
        for f in ["tray-logo.png", "tray-on.ico", "tray-off.ico"] {
            let _ = std::fs::remove_file(config::dir().join(f));
        }
        self.tray.reload_icons();
    }

    fn login(&mut self, token: String) {
        if token.trim().is_empty() || self.busy {
            return;
        }
        self.busy = true;
        self.message.clear();
        self.refresh();
        std::thread::spawn(move || {
            let result = nord::private_key(&token);
            later(move |a| {
                a.busy = false;
                match result.and_then(|k| platform::store_key(&k, &a.engine)) {
                    Ok(()) => {
                        if a.countries.is_empty() {
                            a.fetch_countries();
                        }
                    }
                    Err(e) => a.message = e,
                }
                a.refresh();
            });
        });
    }

    /// Save a settings change and push it to a live connection.
    fn change(&mut self, reconnect: bool, f: impl FnOnce(&mut Settings)) {
        f(&mut self.settings);
        config::save(&self.settings);
        if self.status != Status::Off {
            let cmd = if reconnect {
                // Stay on the current server.
                let mut s = self.settings.clone();
                if let Some(l) = &s.last_server {
                    s.default_target = Target::Server(l.clone());
                }
                Command::Connect(s)
            } else {
                Command::Update(self.settings.clone())
            };
            let _ = self.engine.send(cmd);
        }
        self.refresh();
    }

    fn set_option(&mut self, name: &str, on: bool) {
        match name {
            "auto-start" => match platform::set_auto_start(on) {
                Ok(()) => {
                    if !on && self.settings.boot_block {
                        self.set_boot_block(false);
                    }
                    self.change(false, |s| s.auto_start = on)
                }
                Err(e) => {
                    self.message = e;
                    self.refresh();
                }
            },
            "auto-connect" => {
                if !on && self.settings.boot_block {
                    self.set_boot_block(false);
                }
                self.change(false, |s| s.auto_connect = on)
            }
            "kill-switch" => self.change(true, |s| {
                s.kill_switch = on;
                s.boot_block &= on;
            }),
            "leak-protection" => self.change(true, |s| s.leak_protection = on),
            "allow-lan" => self.change(true, |s| s.allow_lan = on),
            "boot-block" => self.set_boot_block(on),
            "split" => self.change(false, |s| s.split_enabled = on),
            "quiet" => {
                self.tray.set_quiet(on);
                self.change(false, |s| s.quiet = on)
            }
            "style0" | "style1" | "style2" => {
                let style = name.as_bytes()[5] - b'0';
                config::save_style(style);
                self.restyle(style);
            }
            "hide-taskbar" => {
                platform::set_taskbar_hidden(on);
                self.change(false, |s| s.hide_taskbar = on)
            }
            "win-launcher" => {
                platform::set_win_launcher(on);
                self.change(false, |s| s.win_launcher = on)
            }
            "custom-dns" => self.change(true, |s| s.custom_dns_on = on),
            _ => {}
        }
    }

    /// Blocking from start-up only makes sense if MiniNord then starts and
    /// connects by itself, so turning it on turns those on too.
    fn set_boot_block(&mut self, on: bool) {
        if on {
            if !self.settings.kill_switch {
                self.message = "Turn the kill switch on first".into();
                return self.refresh();
            }
            if let Err(e) = platform::set_auto_start(true) {
                self.message = e;
                return self.refresh();
            }
        }
        self.change(true, |s| {
            s.boot_block = on;
            s.auto_start |= on;
            s.auto_connect |= on;
        });
        // The Linux service needs to hear about it even when not connected.
        if self.status == Status::Off {
            let _ = self.engine.send(Command::Update(self.settings.clone()));
        }
    }

    fn set_dns(&mut self, text: &str) {
        if nord::parse_dns(text).is_none() {
            self.message = "Enter one or two public DNS addresses, like 9.9.9.9".into();
            self.refresh();
        } else {
            self.message.clear();
            let text = text.trim().to_string();
            self.change(true, |s| s.custom_dns = text);
        }
    }

    fn add_app(&mut self, path: String) {
        if !self.settings.split_apps.iter().any(|p| p.eq_ignore_ascii_case(&path)) {
            self.change(false, |s| s.split_apps.push(path));
        }
    }

    fn status_changed(&mut self, status: Status, warning: Option<String>) {
        if let Status::Connected(server) = &status {
            let kept = Server { ping: None, ..server.clone() };
            remember(&mut self.settings.recent, &kept);
            if self.settings.default_target.country() == Some(server.country_id) {
                self.settings.default_server = Some(kept.clone());
            }
            self.settings.last_server = Some(kept);
            config::save(&self.settings);
        }
        self.message = warning.unwrap_or_default();
        match &status {
            Status::Waiting { .. } => self.retrying = true,
            Status::Connected(_) | Status::Off => self.retrying = false,
            Status::Connecting(_) => {}
        }
        if status != self.status {
            self.online = None;
            self.ip = None;
            self.since = matches!(status, Status::Connected(_)).then(Instant::now);
            log::add(&match &status {
                Status::Off => "off".to_string(),
                Status::Connecting(n) => format!("connecting: {n}"),
                Status::Connected(s) => format!("connected: {} ({})", s.name, s.city),
                Status::Waiting { reason, blocked } => format!("waiting: {reason}{}", if *blocked { " (blocked)" } else { "" }),
            });
            if !self.message.is_empty() {
                log::add(&format!("note: {}", self.message));
            }
            let id = CHECK.fetch_add(1, Ordering::SeqCst) + 1;
            if matches!(status, Status::Connected(_)) {
                watch_internet(id);
            }
        }
        self.status = status;
        self.refresh();
        if self.status == Status::Off {
            match self.after_off.take() {
                Some(After::Quit) => self.stop(Command::Quit),
                Some(After::SignOut) => {
                    platform::drop_key(&self.engine);
                    self.refresh();
                }
                None => {}
            }
        }
    }

    /// The result of checking the current connection.
    fn internet(&mut self, id: u64, ok: bool) {
        if self.online == Some(ok) {
            return;
        }
        log::add(if ok { "internet working" } else { "no internet through this server" });
        if ok {
            self.switches = 0;
            if self.ip.is_none() {
                std::thread::spawn(move || {
                    let ip = nord::public_ip();
                    later(move |a| {
                        if CHECK.load(Ordering::SeqCst) == id {
                            a.ip = ip;
                            a.draw_details();
                        }
                    });
                });
            }
        } else if self.switches < SWITCHES && platform::network_up() {
            // Only worth it while the network underneath is there.
            self.switches += 1;
            log::add(&format!("trying another server ({} of {SWITCHES})", self.switches));
            let _ = self.engine.send(Command::NextServer);
        }
    }

    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    fn next_line(&mut self) {
        // The first click past the update news leaves a remark still to be said.
        if self.release.is_none() || self.brushed_off {
            if let Some((key, day, _)) = self.said.get().and_then(|(mood, _)| self.occasion(mood)) {
                self.remarked.push((key, day));
            }
        }
        // Clicking past the update news shows her usual lines again.
        self.brushed_off = self.release.is_some();
        if let Some((mood, last)) = self.said.get() {
            self.said.set(Some((mood, story::pick(mood, Some(last), seed()))));
            self.refresh();
        }
    }

    fn draw_face(&self) {
        let Some(w) = &self.window else { return };
        let face = self.face.borrow_mut().frame(self.now());
        let g = w.global::<Mini>();
        g.set_eyes(face.eyes as i32);
        g.set_mouth(face.mouth as i32);
        g.set_blush(face.blush);
        g.set_sweat(face.sweat);
        g.set_sparkles(face.sparkles);
        g.set_asleep(face.asleep);
        g.set_bob(face.bob);
        g.set_look_x(face.look.0);
        g.set_look_y(face.look.1);
        w.set_line(face.line.into());
    }

    fn tick(&mut self) {
        match &self.window {
            Some(w) if !w.window().is_minimized() => self.draw_face(),
            Some(_) => {}
            // Closed to the tray: nothing to animate.
            None => self.ticker.stop(),
        }
    }

    /// Put a look on everything: the window, the tray icon and her bubbles.
    fn restyle(&mut self, style: u8) {
        crate::icon::set_style(style);
        platform::app_icon(style);
        if let Some(w) = &self.window {
            dress(w);
        }
        self.tray.reload_icons();
        self.refresh();
    }

    fn show(&mut self) {
        if self.window.is_none() {
            match build_window() {
                Ok(w) => {
                    w.set_custom_dns(self.settings.custom_dns.as_str().into());
                    self.window = Some(w);
                }
                Err(e) => {
                    eprintln!("MiniNord: {e}");
                    return;
                }
            }
        }
        self.refresh();
        if let Some(w) = &self.window {
            let _ = w.show();
            w.window().set_minimized(false);
            self.ticker.start(slint::TimerMode::Repeated, Duration::from_millis(60), || with(App::tick));
        }
    }

    /// Windows is going down: disconnect properly before we're killed.
    #[cfg(windows)]
    fn shutdown(&mut self) {
        platform::set_taskbar_hidden(false);
        let hold = self.settings.kill_switch && self.settings.boot_block;
        let _ = self.engine.send(if hold { Command::Handover } else { Command::Quit });
        if let Some(worker) = self.worker.take() {
            // Windows only waits about five seconds.
            let deadline = Instant::now() + Duration::from_secs(4);
            while !worker.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        if !hold {
            platform::unblock();
        }
    }

    fn quit(&mut self) {
        // On Linux the service may ask for a password first.
        if cfg!(all(target_os = "linux", not(feature = "demo"))) && self.status != Status::Off {
            self.after_off = Some(After::Quit);
            let _ = self.engine.send(Command::Disconnect);
            return;
        }
        self.stop(Command::Quit);
    }

    fn stop(&mut self, last: Command) {
        let _ = self.engine.send(last);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
        let _ = slint::quit_event_loop();
    }
}

/// Every six hours, or ten minutes after a check that failed.
fn update_due(since: Duration, failed: bool) -> bool {
    since >= Duration::from_secs(if failed { 600 } else { 6 * 3600 })
}

/// True if a secure page loads within `limit`. A real TLS exchange, so it also
/// catches connections that pass pings and lookups but stall on anything bigger.
/// Timed here because a stuck name lookup ignores the request's own timeout.
fn internet_works(limit: Duration) -> bool {
    let (tx, rx) = channel();
    for url in ["https://www.cloudflare.com/cdn-cgi/trace", "https://api.nordvpn.com/v1/helpers/ips/insights"] {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let ok = nord::agent().is_ok_and(|agent| match agent.get(url).timeout(limit).call() {
                Ok(r) => r.into_string().is_ok(),
                // Any answer at all means traffic gets through.
                Err(e) => matches!(e, ureq::Error::Status(..)),
            });
            let _ = tx.send(ok);
        });
    }
    drop(tx);
    let deadline = Instant::now() + limit;
    while let Ok(ok) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        if ok {
            return true;
        }
    }
    false
}

/// Which layer is failing, so a screenshot says where to look.
fn diagnose() -> &'static str {
    use std::net::{TcpStream, ToSocketAddrs};
    let names = "www.cloudflare.com:443".to_socket_addrs().is_ok();
    let link = TcpStream::connect_timeout(&([1, 1, 1, 1], 443).into(), Duration::from_secs(5)).is_ok();
    match (names, link) {
        (false, true) => "No internet: name lookups (DNS) are failing",
        (false, false) => "No internet: nothing gets through the tunnel",
        (true, false) => "No internet: names resolve, connections fail",
        (true, true) => "No internet: connections open, pages don't load",
    }
}

/// Check the connection now and then until it changes. Two misses in a row,
/// about ten seconds, before saying it's down.
fn watch_internet(id: u64) {
    let current = move || CHECK.load(Ordering::SeqCst) == id;
    std::thread::spawn(move || {
        let mut misses = 0;
        while current() {
            let ok = cfg!(feature = "demo") || internet_works(Duration::from_secs(4));
            misses = if ok { 0 } else { misses + 1 };
            if ok || misses == 2 {
                later(move |a| {
                    if current() {
                        a.internet(id, ok);
                        a.online = Some(ok);
                        if ok && a.checked.is_some_and(|c| c.1) {
                            a.check_update(false);
                        }
                        if ok && a.message.starts_with("No internet:") {
                            a.message.clear();
                        }
                        a.refresh();
                    }
                });
            }
            if misses == 2 {
                // Slower to work out than to notice, so it follows.
                let fault = diagnose();
                log::add(fault);
                later(move |a| {
                    if current() && a.online == Some(false) {
                        a.message = fault.into();
                        a.refresh();
                    }
                });
            }
            let next = Instant::now() + Duration::from_secs(if ok { 15 } else { 1 });
            while current() && Instant::now() < next {
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    });
}

fn dress(w: &MainWindow) {
    let style = crate::icon::style();
    let face: &[u8] = match style {
        crate::icon::VINYL => include_bytes!("../assets/vinyl/mascot.rgba"),
        crate::icon::GRUVBOX => include_bytes!("../assets/gruvbox/mascot.rgba"),
        _ => include_bytes!("../assets/mascot.rgba"),
    };
    let pixels = slint::SharedPixelBuffer::clone_from_slice(face, 80, 80);
    w.set_mascot(slint::Image::from_rgba8(pixels));
    w.global::<C>().set_style(style.into());
}

fn build_window() -> Result<MainWindow, slint::PlatformError> {
    let w = MainWindow::new()?;
    #[cfg(target_os = "linux")]
    let _ = slint::set_xdg_app_id("mininord");
    w.set_linux(cfg!(target_os = "linux"));
    dress(&w);
    w.on_toggle(|| with(App::toggle));
    let face = w.global::<Mini>();
    face.on_hovered(|pose, x, y| {
        with(|a| {
            let now = a.now();
            a.face.get_mut().hover(now, pose, x, y);
        })
    });
    face.on_left(|| with(|a| a.face.get_mut().leave()));
    face.on_clicked(|pose, x, y| {
        with(|a| {
            let now = a.now();
            if a.face.get_mut().click(now, pose, x, y) {
                a.next_line();
            }
            a.draw_face();
        })
    });
    face.on_next(|| {
        with(|a| {
            let now = a.now();
            a.face.get_mut().next(now);
            a.next_line();
        })
    });
    w.on_login(|t| with(|a| a.login(t.into())));
    w.on_logout(|| {
        with(|a| {
            a.after_off = Some(After::SignOut);
            a.paused = None;
            let _ = a.engine.send(Command::Disconnect);
        })
    });
    w.on_search_edited(|s| {
        with(|a| {
            a.search = s.into();
            if let Some(w) = &a.window {
                w.set_rows(model(a.rows()));
            }
        })
    });
    w.on_back(|| {
        with(|a| {
            a.open = None;
            a.busy = false;
            a.search.clear();
            if let Some(w) = &a.window {
                w.set_search(SharedString::new());
            }
            a.refresh();
        })
    });
    // Clicking a country opens it; anything else connects.
    w.on_pick(|kind, id| {
        later(move |a| {
            if kind == KIND_COUNTRY && a.open.is_none() {
                a.open_country(id as u32);
            } else if let Some(t) = a.target_of(kind, id) {
                a.connect(Some(t));
                if let Some(w) = &a.window {
                    w.set_tab(0);
                }
            }
        })
    });
    w.on_make_default(|kind, id| {
        later(move |a| {
            if let Some(t) = a.target_of(kind, id) {
                a.change(false, |s| s.default_target = t);
            }
        })
    });
    w.on_toggle_favourite(|kind, id| later(move |a| a.toggle_favourite(kind, id)));
    w.on_pause(|minutes| with(|a| a.pause(minutes as u32)));
    w.on_copy_report(|| later(App::copy_report));
    w.on_set_option(|name, on| with(|a| a.set_option(&name, on)));
    w.on_set_dns(|text| with(|a| a.set_dns(&text)));
    // The file dialog runs its own message loop, so the app isn't borrowed here.
    w.on_browse_app(|| {
        if let Some(p) = platform::pick_exe() {
            with(|a| a.add_app(p));
        }
    });
    w.on_list_running(|| {
        let apps = platform::running_apps();
        with(|a| {
            a.running = apps;
            a.refresh();
        })
    });
    w.on_add_app(|p| later(move |a| a.add_app(p.into())));
    w.on_remove_app(|p| {
        let p = String::from(p);
        later(move |a| a.change(false, |s| s.split_apps.retain(|x| *x != p)))
    });
    w.on_check_update(|| with(|a| a.check_update(true)));
    w.on_install_update(|| later(App::install_update));
    w.on_choose_logo(|| {
        if let Some(p) = platform::pick_logo() {
            with(|a| a.set_logo(&p));
        }
    });
    w.on_reset_logo(|| with(|a| a.reset_logo()));
    let weak = w.as_weak();
    w.on_drag_window(move || {
        if let Some(w) = weak.upgrade() {
            w.window().with_winit_window(|win: &slint::winit_030::winit::window::Window| {
                let _ = win.drag_window();
            });
            // The system swallows the button release during a drag.
            w.window().dispatch_event(slint::platform::WindowEvent::PointerReleased { position: Default::default(), button: slint::platform::PointerEventButton::Left });
            w.window().dispatch_event(slint::platform::WindowEvent::PointerExited);
        }
    });
    let weak = w.as_weak();
    w.on_minimize(move || {
        if let Some(w) = weak.upgrade() {
            w.window().set_minimized(true);
        }
    });
    w.on_close_window(|| {
        later(|a| {
            if let Some(w) = a.window.take() {
                let _ = w.hide();
            }
            a.open = None;
            a.search.clear();
        })
    });
    // Closing drops the window to free its memory; the tray keeps running.
    w.window().on_close_requested(|| {
        later(|a| {
            a.window = None;
            a.open = None;
            a.search.clear();
        });
        slint::CloseRequestResponse::HideWindow
    });
    Ok(w)
}

pub fn run(start_in_tray: bool, reconnect: bool) -> Result<(), Box<dyn std::error::Error>> {
    // Start the UI backend first: until it runs, work queued with `later` is
    // dropped, and starting in the tray creates no window to start it.
    slint::BackendSelector::new().select()?;
    let (tx, rx) = channel();
    let worker = std::thread::spawn(move || platform::run_engine(rx, |status, warning| later(move |a| a.status_changed(status, warning))));
    crate::icon::set_style(config::load_style());
    platform::app_icon(config::load_style());
    platform::own_title_bar();
    let tray = Tray::new(|event| {
        // Can't wait for the event loop: Windows kills us once this returns.
        #[cfg(windows)]
        if matches!(event, TrayEvent::Shutdown) {
            return with(App::shutdown);
        }
        // Deferred: the tray window procedure must not be re-entered.
        later(move |a| match event {
            TrayEvent::Open => a.show(),
            TrayEvent::Toggle => a.toggle(),
            TrayEvent::Pick(i) => a.pick_from_tray(i),
            TrayEvent::Pause(minutes) => a.pause(minutes),
            TrayEvent::Resume => a.resume(),
            TrayEvent::Quit => a.quit(),
            TrayEvent::Connect if !platform::has_key() => a.show(),
            TrayEvent::Connect => a.connect(None),
            #[cfg(all(target_os = "linux", not(feature = "demo")))]
            TrayEvent::Disconnect => {
                if a.status != Status::Off {
                    let _ = a.engine.send(Command::Disconnect);
                }
            }
            TrayEvent::Shutdown => {}
        })
    });
    let settings = config::load();
    let auto = (settings.auto_connect || reconnect) && platform::has_key();
    update::tidy(settings.auto_start);
    platform::set_taskbar_hidden(settings.hide_taskbar);
    platform::set_win_launcher(settings.win_launcher);
    tray.set_quiet(settings.quiet);
    log::add(&format!("MiniNord {} started", update::show(update::version())));
    let requested = settings.default_target.clone();
    let app = Rc::new(RefCell::new(App { window: None, tray, engine: tx, worker: Some(worker), settings, countries: config::load_countries(), open: None, search: String::new(), status: Status::Off, message: String::new(), busy: false, release: None, announced: Default::default(), brushed_off: false, checked: None, checking: false, update_timer: Default::default(), update_note: String::new(), online: None, retrying: false, said: Default::default(), face: RefCell::new(mini::Mini::new(seed())), clock: std::time::Instant::now(), ticker: Default::default(), after_off: None, requested, paused: None, since: None, ip: None, switches: 0, clockwork: Default::default(), remarked: Vec::new(), menu: Default::default(), running: Vec::new() }));
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));
    {
        let mut a = app.borrow_mut();
        if !start_in_tray || !platform::has_key() {
            a.show();
            // Make sure the window exists before the loop starts.
            if a.window.is_none() {
                return Err("The window couldn't be created".into());
            }
        } else {
            a.refresh();
        }
    }
    // Queued so they run inside the event loop.
    later(move |a| {
        a.fetch_countries();
        a.check_update(false);
        a.clockwork.start(slint::TimerMode::Repeated, Duration::from_secs(1), || with(App::second));
        a.update_timer.start(slint::TimerMode::Repeated, Duration::from_secs(60), || with(App::check_update_if_due));
        if auto {
            a.connect(None);
        }
    });
    let ran = slint::run_event_loop_until_quit();
    platform::set_taskbar_hidden(false);
    platform::set_win_launcher(false);
    ran?;
    APP.with(|a| a.borrow_mut().take());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_offers_favourites_then_recent_servers() {
        let server = |h: &str| Server { name: h.into(), hostname: h.into(), station: String::new(), load: 0, city: String::new(), country_id: 1, public_key: String::new(), ping: Some(9) };
        let mut s = Settings::default();
        for h in ["a", "b", "c", "d", "e", "f", "b"] {
            remember(&mut s.recent, &server(h));
        }
        assert_eq!(s.recent.iter().map(|r| r.hostname.as_str()).collect::<Vec<_>>(), ["b", "f", "e", "d", "c"]);
        assert!(s.recent.iter().all(|r| r.ping.is_none()));
        s.favourites = vec![Target::Server(server("f")), Target::Country(1, "X".into())];
        let labels: Vec<String> = picks(&s).into_iter().map(|p| p.0).collect();
        assert_eq!(labels, ["f", "Fastest in X", "Recent: b", "Recent: e", "Recent: d"]);
    }

    #[test]
    fn details_read_easily() {
        assert_eq!((size(9_500), size(187_400_000), size(2_500_000_000)), ("9 KB".into(), "187 MB".into(), "2.5 GB".into()));
        assert_eq!((clock_text(299), clock_text(3723)), ("4:59".into(), "1:02:03".into()));
    }

    #[test]
    fn looks_for_updates_again_later_or_soon_after_a_failure() {
        let mins = |m: u64| Duration::from_secs(m * 60);
        assert!(!update_due(mins(9), true) && update_due(mins(10), true));
        assert!(!update_due(mins(359), false) && update_due(mins(360), false));
    }
}
