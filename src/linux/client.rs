//! Stands in for the engine in the window: forwards commands to the service.
use crate::engine::{Command, Status};
use std::{io::{BufRead, BufReader, Write}, os::unix::net::UnixStream, sync::{mpsc::Receiver, Arc}, time::Duration};

const NO_SERVICE: &str = "MiniNord service isn't running. Reinstall the package";

pub fn run_engine(rx: Receiver<Command>, report: impl Fn(Status, Option<String>) + Send + Sync + 'static) {
    let report = Arc::new(report);
    let connect = || -> Option<UnixStream> {
        let stream = UnixStream::connect(std::env::var("MININORD_SOCKET").unwrap_or_else(|_| super::SOCKET.into())).ok()?;
        let reader = BufReader::new(stream.try_clone().ok()?);
        let report = report.clone();
        std::thread::spawn(move || {
            for line in reader.lines().map_while(Result::ok) {
                if let Ok((status, warning)) = serde_json::from_str::<(Status, Option<String>)>(&line) {
                    report(status, warning);
                }
            }
            // Never leave the window saying "Connected" with nothing behind it.
            report(Status::Off, Some("The VPN service stopped. Press Connect to restart it".into()));
        });
        Some(stream)
    };
    // Connecting up front shows the state of a tunnel that is already up.
    let mut link = connect();
    for command in rx {
        let quit = matches!(command, Command::Quit);
        let key = matches!(command, Command::Connect(_)).then(crate::config::load_key).flatten();
        let Ok(line) = serde_json::to_string(&(&command, key)) else { continue };
        let send = |s: &mut UnixStream| writeln!(s, "{line}").is_ok();
        let mut sent = link.as_mut().is_some_and(send);
        if !sent {
            link = connect();
            sent = link.as_mut().is_some_and(send);
        }
        if !sent && !quit {
            report(Status::Off, Some(NO_SERVICE.into()));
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
