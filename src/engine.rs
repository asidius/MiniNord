//! Connection worker: owns the tunnel on its own thread so the UI never blocks.
use crate::{config::{self, Settings, Target}, nord::{self, Server}, platform};
use std::{sync::{atomic::{AtomicUsize, Ordering}, mpsc::{Receiver, RecvTimeoutError}}, time::{Duration, Instant}};

#[derive(serde::Serialize, serde::Deserialize)]
pub enum Command {
    Connect(Settings),
    Disconnect,
    /// The connected server passes no traffic: move to another.
    NextServer,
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
    1 << (failures.clamp(1, 4) - 1)
}

/// Runs `f` on its own thread unless `max` from `count` are still going. Name
/// lookups can hang far past any timeout, and retries would pile them up.
pub fn spawn_bounded(count: &'static AtomicUsize, max: usize, f: impl FnOnce() + Send + 'static) {
    if count.fetch_add(1, Ordering::SeqCst) >= max {
        count.fetch_sub(1, Ordering::SeqCst);
        return;
    }
    std::thread::spawn(move || {
        f();
        count.fetch_sub(1, Ordering::SeqCst);
    });
}

/// The server list, given up on after `wait`. The HTTP client's own timeout
/// doesn't cover name resolution, hence the thread.
fn lookup(country: Option<u32>, limit: u32, wait: Duration) -> Result<Vec<Server>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    static LOOKUPS: AtomicUsize = AtomicUsize::new(0);
    spawn_bounded(&LOOKUPS, 4, move || {
        let _ = tx.send(nord::servers(country, limit));
    });
    rx.recv_timeout(wait).unwrap_or_else(|_| Err("Can't reach Nord".into()))
}

fn candidates(s: &Settings) -> Result<Vec<Server>, String> {
    // Offline or blocked: fall back to the last server that worked, but only
    // if it satisfies the chosen country.
    let fits = |l: &&Server| s.default_target.country().is_none_or(|id| l.country_id == id);
    let last = s.last_server.iter().chain(&s.default_server).find(fits).cloned();
    if let Target::Server(x) = &s.default_target {
        return Ok(vec![x.clone()]);
    }
    let country = s.default_target.country();
    let limit = if matches!(s.default_target, Target::LowestPing(_)) { 15 } else { 5 };
    // With something to fall back on, don't sit waiting: at start-up the kill
    // switch or a half-ready network can leave the lookup hanging.
    let fetched = lookup(country, limit, Duration::from_secs(if last.is_some() { 2 } else { 20 }));
    match (fetched, last) {
        (Ok(list), _) if !list.is_empty() => Ok(list),
        (_, Some(l)) => Ok(vec![l]),
        (Ok(_), None) => Err("No servers available there".into()),
        (Err(e), None) => Err(e),
    }
}

/// Somewhere else to go when the current server passes no traffic.
fn another(queue: &mut Vec<Server>, spares: &[Server]) -> bool {
    if queue.len() > 1 {
        queue.rotate_left(1);
        return true;
    }
    let current = queue.first().map(|s| s.hostname.clone()).unwrap_or_default();
    let list: Vec<Server> = spares.iter().filter(|s| s.hostname != current).cloned().collect();
    let found = !list.is_empty();
    if found {
        *queue = list;
    }
    found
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
    // Neighbours of a hand-picked server, fetched while the API is reachable.
    let mut spares: Vec<Server> = Vec::new();
    // The last lowest-ping result, for when there's no clear line to measure on.
    let mut measured: (Option<u32>, Vec<Server>) = (None, Vec::new());
    // Failures to sit through before leaving the server that was working.
    let mut stick = 0u32;
    // A note for the next successful connection.
    let mut note: Option<String> = None;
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
                spares = match &s.default_target {
                    Target::Server(x) => lookup(Some(x.country_id), 5, Duration::from_secs(2)).unwrap_or_default(),
                    _ => Vec::new(),
                };
                stick = 0;
                note = None;
                if let Target::LowestPing(_) = &s.default_target {
                    let country = s.default_target.country();
                    // Through a tunnel, or behind the block, timings mean nothing.
                    if session.is_none() && !blocked && !queue.is_empty() {
                        report(Status::Connecting("measuring ping".into()), None);
                        queue = nord::by_ping(std::mem::take(&mut queue));
                        if queue[0].ping.is_some() {
                            measured = (country, queue.clone());
                        } else {
                            note = Some("Couldn't measure ping, so Nord picked".into());
                        }
                    } else if measured.0 == country && !measured.1.is_empty() {
                        queue = measured.1.clone();
                    } else {
                        note = Some("Disconnect and connect again to measure ping".into());
                    }
                }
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
            Ok(Command::NextServer) => {
                if session.is_some() && another(&mut queue, &spares) {
                    session = None;
                    stick = 0;
                    retry_at = Instant::now();
                    report(Status::Waiting { reason: "No internet there, trying another server".into(), blocked }, None);
                }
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
                // Usually the computer slept: give the same server two goes.
                stick = 2;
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
                let warning = live.warning.clone().or_else(|| note.take());
                stick = 0;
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
                if stick > 0 {
                    stick -= 1;
                } else {
                    if !queue.is_empty() {
                        queue.rotate_left(1);
                    }
                    // Refetch after trying every candidate.
                    if (failures as usize).is_multiple_of(queue.len().max(1)) {
                        queue.clear();
                    }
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
    fn moves_to_a_different_server() {
        let server = |h: &str| crate::nord::Server { name: h.into(), hostname: h.into(), station: "1.1.1.1".into(), load: 0, city: String::new(), country_id: 1, public_key: String::new(), ping: None };
        let mut queue = vec![server("a")];
        assert!(!super::another(&mut queue, &[server("a")]));
        assert!(super::another(&mut queue, &[server("a"), server("b")]));
        assert_eq!(queue[0].hostname, "b");
        let mut queue = vec![server("a"), server("c")];
        assert!(super::another(&mut queue, &[]) && queue[0].hostname == "c");
    }

    #[test]
    fn retries_quickly_at_first_and_never_waits_long() {
        let waits: Vec<u64> = [1, 2, 3, 4, 50].into_iter().map(super::backoff).collect();
        assert_eq!(waits, [1, 2, 4, 8, 8]);
    }
}
