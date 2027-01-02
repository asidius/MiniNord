//! `mininord --daemon`: runs as root, started by systemd when the window connects.
//!
//! Any program running as the user can reach the socket, so nothing from it is
//! taken on trust: lowering protection needs a password, and a server is only
//! used once Nord itself has confirmed it.
use super::{tunnel, Reply};
use crate::{config::{self, Settings, Target}, engine::{self, Command, Status}, nord::{self, Server}};
use std::{io::{BufRead, BufReader, Read, Write}, os::{fd::{AsRawFd, FromRawFd}, unix::net::{UnixListener, UnixStream}}, net::Shutdown, sync::{mpsc::{channel, Sender}, Arc, Mutex}, time::Duration};

/// Every window or command connected now, oldest first.
type Clients = Arc<Mutex<Vec<(u64, UnixStream)>>>;

/// Far more than a person uses. The oldest is dropped past this.
const MAX_CLIENTS: usize = 16;

/// The connected server, readable by desktop widgets. Renamed into place, so a
/// widget never reads half a file.
fn publish(status: &Status) {
    const FILE: &str = "/run/mininord.status";
    match status {
        Status::Connected(s) => {
            let tmp = format!("{FILE}.tmp");
            if std::fs::write(&tmp, format!("{}\n{}\n", s.hostname, s.name)).is_ok() {
                let _ = std::fs::rename(tmp, FILE);
            }
        }
        _ => {
            let _ = std::fs::remove_file(FILE);
        }
    }
}

/// To one client, or to all of them. One that stops reading is dropped.
fn send(clients: &Clients, only: Option<u64>, reply: &Reply) {
    let Ok(text) = serde_json::to_string(reply) else { return };
    clients.lock().unwrap().retain_mut(|(id, s)| {
        let ok = only.is_some_and(|o| o != *id) || writeln!(s, "{text}").is_ok();
        if !ok {
            let _ = s.shutdown(Shutdown::Both);
        }
        ok
    });
}

/// True if `new` leaves the computer less protected than `old`.
fn weakens(old: &Settings, new: &Settings) -> bool {
    let skipping = |s: &Settings| if s.split_enabled { s.split_apps.clone() } else { Vec::new() };
    (old.kill_switch && !new.kill_switch)
        || (old.leak_protection && !new.leak_protection)
        || (!old.allow_lan && new.allow_lan)
        || (old.boot_block && !new.boot_block)
        || (new.custom_dns_on && (!old.custom_dns_on || old.custom_dns != new.custom_dns))
        || skipping(new).iter().any(|a| !skipping(old).contains(a))
}

/// Ask polkit, which prompts for an administrator password.
fn authorised(client: &UnixStream) -> bool {
    // SAFETY: getsockopt fills a ucred of the size we pass.
    let mut peer: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    if unsafe { libc::getsockopt(client.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&mut peer as *mut libc::ucred).cast(), &mut len) } != 0 {
        return false;
    }
    if peer.uid == 0 {
        return true;
    }
    // The start time stops a reused process id from borrowing the answer.
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", peer.pid)).unwrap_or_default();
    let Some(start) = stat.rsplit(')').next().and_then(|s| s.split_whitespace().nth(19)) else { return false };
    std::process::Command::new("/usr/bin/pkcheck")
        .args(["--action-id", "io.github.asidius.mininord.change", "--allow-user-interaction", "--process"])
        .arg(format!("{},{start},{}", peer.pid, peer.uid))
        .status()
        .is_ok_and(|s| s.success())
}

/// Servers Nord has vouched for, so a reconnect works while traffic is blocked.
#[derive(Default)]
struct Known(Vec<Server>);

impl Known {
    fn has(&self, s: &Server) -> bool {
        self.0.iter().any(|k| k.hostname == s.hostname && k.station == s.station && k.public_key == s.public_key)
    }
    fn add(&mut self, s: &Server) {
        if !self.has(s) {
            self.0.retain(|k| k.hostname != s.hostname);
            self.0.push(s.clone());
            if self.0.len() > 100 {
                self.0.remove(0);
            }
            config::save_record("known.json", &self.0);
        }
    }
    /// Look the server up with Nord if it hasn't been seen before.
    fn confirm(&mut self, s: &Server) -> bool {
        if !self.has(s) {
            if let Ok(list) = nord::servers(Some(s.country_id), 5000) {
                if let Some(real) = list.iter().find(|r| r.hostname == s.hostname && r.station == s.station && r.public_key == s.public_key) {
                    self.add(real);
                }
            }
        }
        self.has(s)
    }
}

/// Load or clear the rules that systemd applies at start-up.
fn set_boot_rules(s: &Settings) {
    let rules = (s.kill_switch && s.boot_block).then(|| tunnel::boot_rules(s.allow_lan));
    config::save_text("boot.nft", rules.as_deref());
}

/// What the clients share.
struct State {
    /// The protection in force, which only a password lowers.
    accepted: Settings,
    engaged: bool,
    engine: Sender<Command>,
    worker: Option<std::thread::JoinHandle<()>>,
}

struct Service {
    state: Mutex<State>,
    clients: Clients,
    last: Arc<Mutex<(Status, Option<String>)>>,
    known: Arc<Mutex<Known>>,
}

/// Whether the administrator has to agree. `key` is the one already stored.
fn needs_password(command: &Command, accepted: &Settings, engaged: bool, key: Option<&str>) -> bool {
    match command {
        Command::Connect(s) | Command::Update(s) => weakens(accepted, s),
        Command::Disconnect | Command::Quit => engaged,
        // The block stays, so nothing is exposed.
        Command::Handover => engaged && !accepted.kill_switch,
        // Moves between servers Nord itself listed.
        Command::NextServer => false,
        // A first sign-in is free; replacing or removing the account is not.
        Command::SetKey(new) => key.is_some_and(|old| old != new),
        Command::ForgetKey => key.is_some(),
    }
}

impl Service {
    fn status(&self, to: Option<u64>, warning: &str) {
        let (status, _) = self.last.lock().unwrap().clone();
        send(&self.clients, to, &Reply::Status(status, Some(warning.into())));
    }

    /// One command from one client.
    fn handle(&self, id: u64, peer: &UnixStream, command: Command) {
        let refuses = |state: &State| needs_password(&command, &state.accepted, state.engaged, config::load_key().as_deref());
        // Asked without holding the lock, so a prompt left open blocks nobody.
        let ask = refuses(&self.state.lock().unwrap());
        let allowed = ask && authorised(peer);
        // Nord is asked outside the lock too.
        if let Command::Connect(s) | Command::Update(s) = &command {
            if let Target::Server(x) = &s.default_target {
                if !self.known.lock().unwrap().confirm(x) {
                    return self.status(Some(id), "Nord couldn't confirm that server");
                }
            }
        }
        let mut state = self.state.lock().unwrap();
        // Checked again: another client may have changed things meanwhile.
        if !allowed && refuses(&state) {
            let kept = state.accepted.clone();
            return send(&self.clients, Some(id), &Reply::Refused(kept, "Password not given, so nothing changed".into()));
        }
        let connecting = matches!(command, Command::Connect(_));
        let command = match command {
            // Both decide where the next connection goes.
            Command::Connect(mut s) | Command::Update(mut s) => {
                let known = self.known.lock().unwrap();
                s.last_server = s.last_server.filter(|l| known.has(l));
                s.default_server = s.default_server.filter(|l| known.has(l));
                state.accepted = s.clone();
                if connecting {
                    state.engaged = true;
                    Command::Connect(s)
                } else {
                    Command::Update(s)
                }
            }
            Command::SetKey(key) => {
                if let Err(e) = config::save_key(&key) {
                    self.status(Some(id), &e);
                }
                return send(&self.clients, None, &Reply::SignedIn(config::load_key().is_some()));
            }
            Command::ForgetKey => {
                config::forget_key();
                return send(&self.clients, None, &Reply::SignedIn(false));
            }
            Command::Disconnect => {
                state.engaged = false;
                Command::Disconnect
            }
            other => other,
        };
        config::save_record("accepted.json", &state.accepted);
        set_boot_rules(&state.accepted);
        let stop = matches!(command, Command::Quit | Command::Handover);
        let _ = state.engine.send(command);
        if stop {
            if let Some(worker) = state.worker.take() {
                let _ = worker.join();
            }
            // systemd starts the service again when the window next connects.
            std::process::exit(0);
        }
    }

    fn serve(&self, id: u64, stream: UnixStream) {
        let Ok(peer) = stream.try_clone() else { return };
        let mut reader = BufReader::new(stream);
        loop {
            // No command is anywhere near this long.
            let mut line = String::new();
            if !matches!((&mut reader).take(1 << 18).read_line(&mut line), Ok(n) if n > 0) {
                break;
            }
            if let Ok(command) = serde_json::from_str::<Command>(&line) {
                self.handle(id, &peer, command);
            }
        }
        self.clients.lock().unwrap().retain(|c| c.0 != id);
    }
}

pub fn daemon() -> Result<(), String> {
    // Keeps its files in /var/lib/MiniNord, readable by root only.
    std::env::set_var("APPDATA", "/var/lib");
    let listener = if std::env::var("LISTEN_FDS").as_deref() == Ok("1") {
        // SAFETY: systemd passes the listening socket as descriptor 3.
        unsafe { UnixListener::from_raw_fd(3) }
    } else {
        let path = std::env::var("MININORD_SOCKET").unwrap_or_else(|_| super::SOCKET.into());
        let _ = std::fs::remove_file(&path);
        UnixListener::bind(&path).map_err(|e| format!("Can't listen on {path}: {e}"))?
    };
    // A block left by a crash, an update or start-up stays until replaced or
    // lifted on purpose.
    tunnel::routes_down();
    let accepted: Settings = config::load_record("accepted.json");
    if !accepted.kill_switch {
        tunnel::unblock();
    }
    let engaged = tunnel::is_blocking();
    let start = if engaged { Status::Waiting { reason: "The kill switch is still on".into(), blocked: true } } else { Status::Off };

    let clients: Clients = Arc::default();
    let last: Arc<Mutex<(Status, Option<String>)>> = Arc::new(Mutex::new((start, None)));
    let known = Arc::new(Mutex::new(Known(config::load_record("known.json"))));
    let (tx, rx) = channel();
    let worker = {
        let (clients, last, known) = (clients.clone(), last.clone(), known.clone());
        std::thread::spawn(move || {
            engine::run(rx, |status, warning| {
                publish(&status);
                if let Status::Connected(s) = &status {
                    // Picked by the engine or confirmed below.
                    known.lock().unwrap().add(s);
                }
                *last.lock().unwrap() = (status.clone(), warning.clone());
                send(&clients, None, &Reply::Status(status, warning));
            })
        })
    };
    let service = Arc::new(Service { state: Mutex::new(State { accepted, engaged, engine: tx, worker: Some(worker) }), clients, last, known });

    // Each client on its own thread: one that just sits there holds up nobody.
    for (id, stream) in (0u64..).zip(listener.incoming()) {
        let Ok(stream) = stream else { continue };
        let Ok(writer) = stream.try_clone() else { continue };
        let _ = writer.set_write_timeout(Some(Duration::from_secs(2)));
        {
            let mut clients = service.clients.lock().unwrap();
            if clients.len() >= MAX_CLIENTS {
                let _ = clients.remove(0).1.shutdown(Shutdown::Both);
            }
            clients.push((id, writer));
        }
        let (status, warning) = service.last.lock().unwrap().clone();
        send(&service.clients, Some(id), &Reply::Status(status, warning));
        send(&service.clients, Some(id), &Reply::SignedIn(config::load_key().is_some()));
        let service = service.clone();
        std::thread::spawn(move || service.serve(id, stream));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lowering_protection_needs_a_password() {
        let old = Settings::default();
        let with = |f: fn(&mut Settings)| {
            let mut s = old.clone();
            f(&mut s);
            s
        };
        assert!(!weakens(&old, &old));
        assert!(!weakens(&old, &with(|s| s.boot_block = true)));
        assert!(!weakens(&old, &with(|s| s.allow_lan = false)));
        assert!(!weakens(&old, &with(|s| s.split_apps.push("/usr/bin/x".into()))));
        assert!(weakens(&old, &with(|s| s.kill_switch = false)));
        assert!(weakens(&old, &with(|s| s.leak_protection = false)));
        assert!(weakens(&old, &with(|s| s.custom_dns_on = true)));
        assert!(weakens(&old, &with(|s| {
            s.split_enabled = true;
            s.split_apps.push("/usr/bin/x".into());
        })));
    }

    #[test]
    fn replacing_or_removing_the_account_needs_a_password() {
        let s = Settings::default();
        let ask = |c: Command, key: Option<&str>| needs_password(&c, &s, false, key);
        assert!(!ask(Command::SetKey("a".into()), None));
        assert!(!ask(Command::SetKey("a".into()), Some("a")));
        assert!(ask(Command::SetKey("b".into()), Some("a")));
        assert!(ask(Command::ForgetKey, Some("a")));
        assert!(!ask(Command::ForgetKey, None));
    }
}
