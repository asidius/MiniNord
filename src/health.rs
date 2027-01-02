//! Does traffic get through the connection, and if not, where does it stop.
use crate::{app::later, engine::spawn_bounded, log, nord};
use std::{sync::{atomic::{AtomicU64, AtomicUsize, Ordering}, mpsc::channel}, time::{Duration, Instant}};

/// Bumped to stop the internet check belonging to an old connection.
pub static CHECK: AtomicU64 = AtomicU64::new(0);

/// True if a secure page loads within `limit`. A real TLS exchange, so it also
/// catches connections that pass pings and lookups but stall on anything bigger.
/// Timed here because a stuck name lookup ignores the request's own timeout.
fn internet_works(limit: Duration) -> bool {
    let (tx, rx) = channel();
    static PROBES: AtomicUsize = AtomicUsize::new(0);
    for url in ["https://www.cloudflare.com/cdn-cgi/trace", "https://api.nordvpn.com/v1/helpers/ips/insights"] {
        let tx = tx.clone();
        spawn_bounded(&PROBES, 6, move || {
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
pub fn watch_internet(id: u64) {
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
