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
    /// Stop for an update or a shutdown, leaving the kill switch in place.
    Handover,
    /// Only the Linux service uses these two.
    SetKey(String),
    ForgetKey,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Status {
    Off,
    Connecting(String),
    Connected(Server),
    /// Retrying. `blocked` means the kill switch is holding traffic.
    Waiting { reason: String, blocked: bool },
}

/// What `Session::connect` says when there's no network to connect through.
pub const NO_NETWORK: &str = "No network connection";

/// Seconds to wait after this many failures in a row.
fn backoff(failures: u32) -> u64 {
    1 << failures.clamp(1, 4) - 1
}

/// The server list, given up on after `wait`. The HTTP client's own timeout
/// doesn't cover name resolution, hence the thread.
fn lookup(country: Option<u32>, wait: Duration) -> Result<Vec<Server>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(nord::servers(country, 5));
    });
    rx.recv_timeout(wait).unwrap_or_else(|_| Err("Can't reach Nord".into()))
}

fn candidates(s: &Settings) -> Result<Vec<Server>, String> {
    // Offline or blocked: fall back to the last server that worked, but only
    // if it satisfies the chosen country.
    let fits = |l: &&Server| !matches!(&s.default_target, Target::Country(id, _) if l.country_id != *id);
    let last = s.last_server.iter().chain(&s.default_server).find(fits).cloned();
    let country = match &s.default_target {
        Target::Server(x) => return Ok(vec![x.clone()]),
        Target::Fastest => None,
        Target::Country(id, _) => Some(*id),
    };
    // With something to fall back on, don't sit waiting: at start-up the kill
    // switch or a half-ready network can leave the lookup hanging.
    let fetched = lookup(country, Duration::from_secs(if last.is_some() { 2 } else { 20 }));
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
    // The last attempt found no network, as at start-up before Wi-Fi is up.
    let mut offline = false;
    loop {
        let wait = match (&wanted, &session) {
            (None, _) => Duration::from_secs(3600),
            (Some(_), Some(_)) => Duration::from_secs(3),
            (Some(_), None) => retry_at.saturating_duration_since(Instant::now()),
        };
        match rx.recv_timeout(wait) {
            Ok(Command::Connect(s)) => {
                // Look servers up while the old tunnel can still reach the API.
                queue = candidates(&s).unwrap_or_default();
                session = None;
                if !s.kill_switch {
                    platform::unblock();
                    blocked = false;
                }
                wanted = Some(s);
                failures = 0;
                offline = false;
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
            Ok(Command::Handover) => {
                drop(session);
                return;
            }
            Ok(Command::SetKey(_) | Command::ForgetKey) => continue,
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
        // Waiting for a network isn't a failure: look again every second.
        if offline && !platform::network_up() {
            retry_at = Instant::now() + Duration::from_secs(1);
            continue;
        }
        offline = false;
        let attempt = (|| {
            let key = config::load_key().ok_or("Add your access token first")?;
            if queue.is_empty() {
                queue = candidates(&s)?;
            }
            let server = queue[0].clone();
            report(Status::Connecting(server.name.clone()), None);
            // Sets `blocked` once the rules are really in; they stay on failure.
            let result = platform::Session::connect(&server, &key, &s, &mut blocked);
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
            Err(e) if e == NO_NETWORK => {
                offline = true;
                retry_at = Instant::now() + Duration::from_secs(1);
                report(Status::Waiting { reason: e, blocked }, None);
            }
            Err(e) => {
                failures += 1;
                if !queue.is_empty() {
                    queue.rotate_left(1);
                }
                // Refetch after trying every candidate.
                if failures as usize % queue.len().max(1) == 0 {
                    queue.clear();
                }
                retry_at = Instant::now() + Duration::from_secs(backoff(failures));
                report(Status::Waiting { reason: e, blocked }, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn retries_quickly_at_first_and_never_waits_long() {
        let waits: Vec<u64> = [1, 2, 3, 4, 50].into_iter().map(super::backoff).collect();
        assert_eq!(waits, [1, 2, 4, 8, 8]);
    }
}
