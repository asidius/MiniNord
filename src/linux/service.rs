//! `mininord --daemon`: runs as root, started by systemd when the window connects.
use crate::{config, engine::{self, Command, Status}};
use std::{io::{BufRead, BufReader, Write}, os::{fd::FromRawFd, unix::net::{UnixListener, UnixStream}}, sync::{mpsc::channel, Arc, Mutex}};

type Line = (Status, Option<String>);

/// The connected server, readable by desktop widgets.
fn publish(status: &Status) {
    const FILE: &str = "/run/mininord.status";
    match status {
        Status::Connected(s) => {
            let _ = std::fs::write(FILE, format!("{}\n{}\n", s.hostname, s.name));
        }
        _ => {
            let _ = std::fs::remove_file(FILE);
        }
    }
}

pub fn daemon() -> Result<(), String> {
    // Keeps the key in /var/lib/MiniNord, readable by root only.
    std::env::set_var("APPDATA", "/var/lib");
    let listener = if std::env::var("LISTEN_FDS").as_deref() == Ok("1") {
        // SAFETY: systemd passes the listening socket as descriptor 3.
        unsafe { UnixListener::from_raw_fd(3) }
    } else {
        let path = std::env::var("MININORD_SOCKET").unwrap_or_else(|_| super::SOCKET.into());
        let _ = std::fs::remove_file(&path);
        UnixListener::bind(&path).map_err(|e| format!("Can't listen on {path}: {e}"))?
    };
    super::tunnel::remove_leftovers();

    let client: Arc<Mutex<Option<UnixStream>>> = Arc::default();
    let last: Arc<Mutex<Line>> = Arc::new(Mutex::new((Status::Off, None)));
    let send = |to: &Mutex<Option<UnixStream>>, line: &Line| {
        if let (Some(s), Ok(text)) = (to.lock().unwrap().as_mut(), serde_json::to_string(line)) {
            let _ = writeln!(s, "{text}");
        }
    };
    let (tx, rx) = channel();
    let worker = {
        let (client, last) = (client.clone(), last.clone());
        std::thread::spawn(move || {
            engine::run(rx, |status, warning| {
                publish(&status);
                let line = (status, warning);
                send(&client, &line);
                *last.lock().unwrap() = line;
            })
        })
    };

    // One window at a time.
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let Ok(reader) = stream.try_clone() else { continue };
        *client.lock().unwrap() = Some(stream);
        send(&client, &last.lock().unwrap().clone());
        for line in BufReader::new(reader).lines().map_while(Result::ok) {
            let Ok((command, key)) = serde_json::from_str::<(Command, Option<String>)>(&line) else { continue };
            if let Some(key) = key {
                if let Err(e) = config::save_key(&key) {
                    send(&client, &(Status::Off, Some(e)));
                }
            }
            if matches!(command, Command::Disconnect | Command::Quit) {
                config::forget_key();
            }
            let quit = matches!(command, Command::Quit);
            let _ = tx.send(command);
            if quit {
                let _ = worker.join();
                *client.lock().unwrap() = None;
                return Ok(());
            }
        }
    }
    Ok(())
}
