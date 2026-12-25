//! Connection worker: owns the tunnel on its own thread so the UI never blocks.
use crate::{config::{self, Settings, Target}, nord::{self, Server}, platform};
use std::{sync::mpsc::{Receiver, RecvTimeoutError}, time::{Duration, Instant}};

#[derive(serde::Serialize, serde::Deserialize)]
pub enum Command {
    Connect(Settings),
    Disconnect,
    /// Settings that apply to a live connection changed.
    Update(Settings),
    Quit,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Status {
    Off,
    Connecting(String),
    Connected(Server),
    /// Retrying. `blocked` means the kill switch is holding traffic.
    Waiting { reason: String, blocked: bool },
}

const FIX_COUNTRY: u32 = 153;
/// A YouTube page this quick is good enough to stop looking.
const QUICK: Duration = Duration::from_millis(2500);

/// The Google fix covers "Fastest" and that country, never a hand-picked
/// server or another country.
fn google_fix(s: &Settings) -> bool {
    s.google_fix && matches!(s.default_target, Target::Fastest | Target::Country(FIX_COUNTRY, _))
}

/// How long the YouTube front page takes through the current tunnel.
fn youtube_time() -> Option<Duration> {
    if cfg!(feature = "demo") {
        return Some(Duration::from_secs(1));
    }
    let start = Instant::now();
    let response = nord::agent().ok()?.get("https://www.youtube.com/").timeout(Duration::from_secs(8)).call().ok()?;
    std::io::copy(&mut std::io::Read::take(response.into_reader(), 8 << 20), &mut std::io::sink()).ok()?;
    Some(start.elapsed())
}

/// Connect to each server in turn and time YouTube through it. Returns them
/// quickest first, or the command that interrupted the search.
fn rank(rx: &Receiver<Command>, mut list: Vec<Server>, s: &Settings, key: &str, report: &impl Fn(Status, Option<String>)) -> Result<Vec<Server>, Command> {
    // Last time's server goes first: if it's still quick there's no search.
    let last = s.last_server.as_ref().map(|l| l.hostname.as_str());
    list.sort_by_key(|x| (Some(x.hostname.as_str()) != last, x.load));
    // Split tunnelling isn't needed for a test and is slow to set up.
    let probe = Settings { split_enabled: false, ..s.clone() };
    let mut timed: Vec<(Duration, usize)> = Vec::new();
    for (i, server) in list.iter().enumerate() {
        if let Ok(command) = rx.try_recv() {
            return Err(command);
        }
        report(Status::Connecting(format!("{} · timing YouTube {}/{}", server.name, i + 1, list.len())), None);
        let Ok(session) = platform::Session::connect(server, key, &probe) else { continue };
        let time = youtube_time();
        drop(session);
        let Some(time) = time else { continue };
        timed.push((time, i));
        if (i == 0 && Some(server.hostname.as_str()) == last && time < QUICK) || timed.iter().filter(|t| t.0 < QUICK).count() >= 3 {
            break;
        }
    }
    timed.sort();
    // Untimed servers stay on the end as fallbacks.
    let mut out: Vec<Server> = timed.iter().map(|&(_, i)| list[i].clone()).collect();
    out.extend(list.into_iter().enumerate().filter(|(i, _)| !timed.iter().any(|t| t.1 == *i)).map(|(_, x)| x));
    Ok(out)
}

fn candidates(s: &Settings) -> Result<Vec<Server>, String> {
    let fetched = match &s.default_target {
        _ if google_fix(s) => nord::servers(Some(FIX_COUNTRY), 50),
        Target::Server(x) => return Ok(vec![x.clone()]),
        Target::Fastest => nord::servers(None, 5),
        Target::Country(id, _) => nord::servers(Some(*id), 5),
    };
    // Offline or blocked: fall back to the last server that worked, but only
    // if it satisfies the chosen country.
    let last = s.last_server.clone().filter(|l| !matches!(&s.default_target, Target::Country(id, _) if l.country_id != *id));
    match (fetched, last) {
        (Ok(list), _) if !list.is_empty() => Ok(list),
        (_, Some(l)) => Ok(vec![l]),
        (Ok(_), None) => Err("No servers available there".into()),
        (Err(e), None) => Err(e),
    }
}

pub fn run(rx: Receiver<Command>, report: impl Fn(Status, Option<String>)) {
    let mut wanted: Option<Settings> = None;
    let mut session: Option<platform::Session> = None;
    let mut queue: Vec<Server> = Vec::new();
    let mut failures = 0u32;
    let mut retry_at = Instant::now();
    // True once the kill switch rules are actually in place.
    let mut blocked = false;
    // Whether `queue` is already in YouTube order.
    let mut ranked = false;
    // A command that arrived during a server search.
    let mut pending: Option<Command> = None;
    loop {
        let wait = match (&wanted, &session) {
            (None, _) => Duration::from_secs(3600),
            (Some(_), Some(_)) => Duration::from_secs(3),
            (Some(_), None) => retry_at.saturating_duration_since(Instant::now()),
        };
        match pending.take().map_or_else(|| rx.recv_timeout(wait), Ok) {
            Ok(Command::Connect(s)) => {
                // Look servers up while the old tunnel can still reach the API.
                queue = candidates(&s).unwrap_or_default();
                session = None;
                if !s.kill_switch {
                    platform::unblock();
                    blocked = false;
                }
                wanted = Some(s);
                ranked = false;
                failures = 0;
                retry_at = Instant::now();
                continue;
            }
            Ok(Command::Update(s)) => {
                if wanted.is_some() {
                    if let Some(live) = &mut session {
                        let apps = if s.split_enabled { s.split_apps.as_slice() } else { &[] };
                        if let Err(e) = live.set_split(apps) {
                            let current = queue.first().cloned();
                            if let Some(c) = current {
                                report(Status::Connected(c), Some(e));
                            }
                        }
                    }
                    wanted = Some(s);
                }
                continue;
            }
            Ok(cmd @ (Command::Disconnect | Command::Quit)) => {
                wanted = None;
                session = None;
                platform::unblock();
                blocked = false;
                report(Status::Off, None);
                if matches!(cmd, Command::Quit) {
                    return;
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let Some(s) = wanted.clone() else { continue };
        if let Some(live) = &mut session {
            if !live.healthy() {
                session = None;
                if !queue.is_empty() {
                    queue.rotate_left(1);
                }
                retry_at = Instant::now() + Duration::from_secs(2);
                report(Status::Waiting { reason: "Connection lost, reconnecting".into(), blocked }, None);
            }
            continue;
        }
        if Instant::now() < retry_at {
            continue;
        }
        if google_fix(&s) && !ranked {
            if let Some(key) = config::load_key() {
                if queue.is_empty() {
                    queue = candidates(&s).unwrap_or_default();
                }
                if !queue.is_empty() {
                    blocked |= s.kill_switch;
                    match rank(&rx, queue.clone(), &s, &key, &report) {
                        Ok(list) => (queue, ranked) = (list, true),
                        Err(command) => {
                            pending = Some(command);
                            continue;
                        }
                    }
                }
            }
        }
        let attempt = (|| {
            let key = config::load_key().ok_or("Add your access token first")?;
            if queue.is_empty() {
                queue = candidates(&s)?;
            }
            let server = queue[0].clone();
            report(Status::Connecting(server.name.clone()), None);
            let result = platform::Session::connect(&server, &key, &s);
            // A failure after the rules went in leaves them in place.
            blocked |= s.kill_switch;
            result.map(|live| (live, server))
        })();
        match attempt {
            Ok((live, server)) => {
                let warning = live.warning.clone();
                session = Some(live);
                failures = 0;
                if let Some(w) = &mut wanted {
                    w.last_server = Some(server.clone());
                }
                report(Status::Connected(server), warning);
            }
            Err(e) => {
                failures += 1;
                if !queue.is_empty() {
                    queue.rotate_left(1);
                }
                // Refetch after trying every candidate.
                if failures as usize % queue.len().max(1) == 0 {
                    queue.clear();
                    ranked = false;
                }
                retry_at = Instant::now() + Duration::from_secs((2u64 << failures.min(4)).min(30));
                report(Status::Waiting { reason: e, blocked }, None);
            }
        }
    }
}
