//! Stands in for the engine in the window: forwards commands to the service.
use super::Reply;
use crate::{config, engine::{Command, Status}};
use std::{io::{BufRead, BufReader, Write}, os::unix::net::UnixStream, sync::{mpsc::{Receiver, Sender}, Arc}, time::Duration};

const NO_SERVICE: &str = "MiniNord service isn't running. Reinstall the package";
const NOT_ALLOWED: &str = "Your user needs to be in the wheel group to use MiniNord. Add it, then sign in again";

fn socket() -> String {
    std::env::var("MININORD_SOCKET").unwrap_or_else(|_| super::SOCKET.into())
}

/// Why the service can't be reached. The socket only lets the wheel group in.
fn unreachable() -> &'static str {
    match UnixStream::connect(socket()) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => NOT_ALLOWED,
        _ => NO_SERVICE,
    }
}

// The key lives with the service; the window only notes that one was given.
fn marker() -> std::path::PathBuf {
    config::dir().join("signed-in")
}

fn mark_signed_in() {
    let _ = std::fs::create_dir_all(config::dir());
    let _ = std::fs::write(marker(), "");
}

pub fn has_key() -> bool {
    marker().exists() || config::load_key().is_some()
}

pub fn store_key(key: &str, engine: &Sender<Command>) -> Result<(), String> {
    engine.send(Command::SetKey(key.into())).map_err(|_| NO_SERVICE.to_string())?;
    mark_signed_in();
    Ok(())
}

pub fn drop_key(engine: &Sender<Command>) {
    let _ = engine.send(Command::ForgetKey);
    let _ = std::fs::remove_file(marker());
    config::forget_key();
}

/// `--disconnect` with no window open: the tunnel belongs to the service, so ask it.
pub fn disconnect() -> Result<(), String> {
    let mut stream = UnixStream::connect(socket()).map_err(|_| unreachable().to_string())?;
    let line = serde_json::to_string(&Command::Disconnect).map_err(|e| e.to_string())?;
    writeln!(stream, "{line}").map_err(|_| NO_SERVICE.to_string())?;
    // Long enough to type the password, which the service checks against this process.
    stream.set_read_timeout(Some(Duration::from_secs(120))).map_err(|e| e.to_string())?;
    // The first line is the state as it was; the answer follows.
    for line in BufReader::new(stream).lines().skip(1).map_while(Result::ok) {
        match serde_json::from_str(&line) {
            Ok(Reply::Status(Status::Off, _)) => return Ok(()),
            Ok(Reply::Refused(_, why)) => return Err(why),
            _ => {}
        }
    }
    Err("The service didn't answer".into())
}

pub fn run_engine(rx: Receiver<Command>, report: impl Fn(Status, Option<String>) + Send + Sync + 'static) {
    let report = Arc::new(report);
    let connect = || -> Option<UnixStream> {
        let stream = UnixStream::connect(socket()).ok()?;
        let reader = BufReader::new(stream.try_clone().ok()?);
        let report = report.clone();
        std::thread::spawn(move || {
            for line in reader.lines().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(Reply::Status(status, warning)) => report(status, warning),
                    Ok(Reply::Refused(kept, why)) => crate::app::refused(kept, why),
                    Err(_) => {}
                }
            }
            // Never leave the window saying "Connected" with nothing behind it.
            report(Status::Off, Some("The VPN service stopped. Press Connect to restart it".into()));
        });
        Some(stream)
    };
    // Connecting up front shows the state of a tunnel that is already up.
    let mut link = connect();
    // Older builds kept the key in the user's folder: hand it over and delete it.
    if let Some(key) = config::load_key() {
        if let (Some(s), Ok(line)) = (link.as_mut(), serde_json::to_string(&Command::SetKey(key))) {
            if writeln!(s, "{line}").is_ok() {
                mark_signed_in();
                config::forget_key();
            }
        }
    }
    for command in rx {
        let quit = matches!(command, Command::Quit | Command::Handover);
        let signing_in = matches!(command, Command::SetKey(_));
        let Ok(line) = serde_json::to_string(&command) else { continue };
        let send = |s: &mut UnixStream| writeln!(s, "{line}").is_ok();
        let mut sent = link.as_mut().is_some_and(send);
        if !sent {
            link = connect();
            sent = link.as_mut().is_some_and(send);
        }
        if !sent && !quit {
            // The key never arrived, so don't claim to be signed in.
            if signing_in {
                let _ = std::fs::remove_file(marker());
            }
            report(Status::Off, Some(unreachable().into()));
        }
        if quit {
            // Give the service a moment to take the tunnel down.
            if let Some(s) = link.as_mut() {
                let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
                let mut sink = [0u8; 512];
                while std::io::Read::read(s, &mut sink).is_ok_and(|n| n > 0) {}
            }
            return;
        }
    }
}
