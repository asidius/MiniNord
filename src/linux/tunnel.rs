//! WireGuard, routing, nftables kill switch and cgroup split tunnelling.
use crate::{config::Settings, nord::{self, Server}};
use base64::Engine as _;
use std::{io::Write, net::Ipv4Addr, process::{Command, Stdio}, sync::{Mutex, Once}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

const DEV: &str = "mininord";
/// Also the routing table number. Not 51820: wg-quick uses that by default.
const MARK: &str = "51871";
const TUNNEL_IP: &str = "10.5.0.2";
const CGROUP: &str = "/sys/fs/cgroup/mininord-split";
const LAN: &str = "10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 169.254.0.0/16, 224.0.0.0/4, 255.255.255.255";

/// Virtual networks made by Docker, Podman, libvirt and LXC.
const BRIDGES: [&str; 5] = ["docker*", "br-*", "podman*", "virbr*", "lxcbr*"];

fn run_with(cmd: &str, args: &[&str], input: &str) -> Result<String, String> {
    let mut child = Command::new(cmd).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Can't run {cmd}: {e}"))?;
    child.stdin.take().unwrap().write_all(input.as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("{cmd}: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}
fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    run_with(cmd, args, "")
}
fn ip(args: &str) -> Result<String, String> {
    run("ip", &args.split_whitespace().collect::<Vec<_>>())
}

#[derive(Clone, Copy)]
struct Rules {
    kill_switch: bool,
    leak_protection: bool,
    allow_lan: bool,
    split: bool,
    dns: [Ipv4Addr; 2],
}

/// The whole table is replaced in one transaction, so there is never a gap.
/// Packets carrying MARK (WireGuard's own, and excluded apps) pass.
fn ruleset(r: Rules) -> String {
    let mut out = format!("oifname \"lo\" accept\nmeta mark {MARK} accept\n");
    let mut forward = String::new();
    if r.leak_protection {
        // Nord's tunnel is IPv4 only, and DNS belongs inside it.
        out += "ip6 daddr != { ::1, fe80::/10, ff00::/8 } drop\n";
        out += &format!("meta l4proto {{ tcp, udp }} th dport 53 oifname != \"{DEV}\" drop\n");
    }
    if r.kill_switch {
        out += &format!("oifname \"{DEV}\" accept\nudp sport 68 udp dport 67 accept\nudp sport 546 udp dport 547 accept\nicmpv6 type {{ nd-neighbor-solicit, nd-neighbor-advert, nd-router-solicit }} accept\n");
        if r.allow_lan {
            out += &format!("ip daddr {{ {LAN} }} accept\nip6 daddr {{ fe80::/10, ff00::/8 }} accept\n");
        }
        out += "drop\n";
        // Containers and VMs must not slip past either.
        // Out through the tunnel, and the replies coming back from it.
        forward = format!("oifname \"{DEV}\" accept\niifname \"{DEV}\" accept\n");
        // Containers talking to each other never leave this computer.
        for a in BRIDGES {
            for b in BRIDGES {
                forward += &format!("iifname \"{a}\" oifname \"{b}\" accept\n");
            }
        }
        if r.allow_lan {
            forward += &format!("ip daddr {{ {LAN} }} accept\n");
        }
        forward += "drop\n";
    }
    // Excluded apps: mark their sockets, and remember it for the replies.
    let mark = if r.split { format!("socket cgroupv2 level 1 \"mininord-split\" meta mark set {MARK} ct mark set {MARK}\n") } else { String::new() };
    let dns = if r.leak_protection { format!("meta mark != {MARK} ip daddr != 127.0.0.0/8 meta l4proto {{ tcp, udp }} th dport 53 dnat ip to {}\n", r.dns[0]) } else { String::new() };
    format!(
        "table inet mininord\ndelete table inet mininord\ntable inet mininord {{
chain split {{ type route hook output priority mangle; policy accept;\n{mark}}}
chain restore {{ type filter hook prerouting priority mangle; policy accept;\nct mark {MARK} meta mark set {MARK}\n}}
chain dns {{ type nat hook output priority -100; policy accept;\n{dns}}}
chain nat {{ type nat hook postrouting priority srcnat; policy accept;
oifname \"{DEV}\" masquerade
oifname != \"lo\" ip saddr {TUNNEL_IP} masquerade\n}}
chain out {{ type filter hook output priority filter; policy accept;\n{out}}}
chain forward {{ type filter hook forward priority filter; policy accept;\n{forward}}}
}}\n"
    )
}

fn apply(r: Rules) -> Result<(), String> {
    if r.split {
        std::fs::create_dir_all(CGROUP).map_err(|e| format!("Split tunnel needs cgroup v2: {e}"))?;
    }
    run_with("nft", &["-f", "-"], &ruleset(r)).map(drop)
}

pub fn routes_down() {
    let _ = ip(&format!("-4 rule del not fwmark {MARK} table {MARK}"));
    let _ = ip("-4 rule del table main suppress_prefixlength 0");
    let _ = ip(&format!("link del {DEV}"));
}

pub fn unblock() {
    let _ = run("nft", &["delete", "table", "inet", "mininord"]);
}

pub fn is_blocking() -> bool {
    run("nft", &["list", "table", "inet", "mininord"]).is_ok_and(|t| t.contains("drop"))
}

/// The rules to load at start-up, before there is a tunnel.
pub fn boot_rules(allow_lan: bool) -> String {
    ruleset(Rules { kill_switch: true, leak_protection: true, allow_lan, split: false, dns: nord::dns_for(false, "") })
}

pub fn remove_leftovers() {
    routes_down();
    unblock();
}

/// What identifies a process as an app. Electron apps share one binary, so
/// those go by their .asar file.
pub fn app_of(pid: u32) -> Option<String> {
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?.to_string_lossy().trim_end_matches(" (deleted)").to_string();
    if exe.rsplit('/').next().is_some_and(|n| n.starts_with("electron")) {
        let cmd = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        if let Some(a) = cmd.split(|&b| b == 0).find(|a| a.ends_with(b".asar")) {
            return Some(String::from_utf8_lossy(a).into_owned());
        }
    }
    Some(exe)
}

/// Electron apps such as Discord update into a new `app-1.2.3` folder; it is
/// still the same app.
fn unversioned(path: &str) -> String {
    let version = |part: &str| part.strip_prefix("app-").is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_digit() || c == '.'));
    path.split('/').map(|part| if version(part) { "app-*" } else { part }).collect::<Vec<_>>().join("/")
}

fn exclude(pid: u32, apps: &[String]) {
    if app_of(pid).is_some_and(|a| apps.contains(&unversioned(&a))) {
        let _ = std::fs::write(format!("{CGROUP}/cgroup.procs"), pid.to_string());
    }
}

fn normalised(apps: &[String]) -> Vec<String> {
    apps.iter().map(|a| unversioned(a)).collect()
}

/// The excluded apps, shared with the thread that watches for new processes.
static EXCLUDED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn set_excluded(apps: &[String]) {
    *EXCLUDED.lock().unwrap() = normalised(apps);
    static WATCH: Once = Once::new();
    if !apps.is_empty() {
        WATCH.call_once(|| {
            std::thread::spawn(|| watch(|pid| {
                let apps = EXCLUDED.lock().unwrap();
                if !apps.is_empty() {
                    exclude(pid, &apps);
                }
            }));
        });
    }
}

/// Calls `started` as each program starts, from the kernel's process events.
/// Sweeping alone is too slow: an app connects within moments of starting and
/// then keeps using that connection, through the VPN.
fn watch(started: impl Fn(u32)) {
    // SAFETY: plain socket calls with a correctly sized address and buffers.
    unsafe {
        let fd = libc::socket(libc::PF_NETLINK, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, libc::NETLINK_CONNECTOR);
        if fd < 0 {
            return;
        }
        let mut addr: libc::sockaddr_nl = std::mem::zeroed();
        addr.nl_family = libc::AF_NETLINK as u16;
        addr.nl_groups = 1; // CN_IDX_PROC
        // Netlink header, connector header, then PROC_CN_MCAST_LISTEN.
        let mut ask = Vec::new();
        for word in [40u32, 3, 0, 0, 1, 1, 0, 0] {
            ask.extend(word.to_ne_bytes()); // len, DONE, seq, pid, idx, val, seq, ack
        }
        ask.extend(4u16.to_ne_bytes());
        ask.extend(0u16.to_ne_bytes());
        ask.extend(1u32.to_ne_bytes());
        if libc::bind(fd, (&addr as *const libc::sockaddr_nl).cast(), std::mem::size_of::<libc::sockaddr_nl>() as u32) != 0 || libc::send(fd, ask.as_ptr().cast(), ask.len(), 0) < 0 {
            libc::close(fd);
            return;
        }
        let mut buf = [0u8; 4096];
        loop {
            let n = libc::recv(fd, buf.as_mut_ptr().cast(), buf.len(), 0);
            if n < 0 {
                // A burst can overflow the queue; the sweep picks up any missed.
                match std::io::Error::last_os_error().raw_os_error() {
                    Some(libc::ENOBUFS) | Some(libc::EINTR) => continue,
                    _ => break,
                }
            }
            let word = |at: usize| u32::from_ne_bytes(buf[at..at + 4].try_into().unwrap());
            // PROC_EVENT_EXEC, with the process id after the event's header.
            if n >= 60 && word(36) == 2 {
                started(word(56));
            }
        }
        libc::close(fd);
    }
}

/// Move matching processes into the excluded group; their children follow.
/// Connections opened before the move stay in the VPN until reopened.
fn sweep(apps: &[String]) {
    if apps.is_empty() {
        return;
    }
    let apps = &normalised(apps);
    let inside = std::fs::read_to_string(format!("{CGROUP}/cgroup.procs")).unwrap_or_default();
    let inside: std::collections::HashSet<&str> = inside.lines().collect();
    let Ok(dir) = std::fs::read_dir("/proc") else { return };
    for entry in dir.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        if !inside.contains(name.to_str().unwrap_or("")) {
            exclude(pid, apps);
        }
    }
}

fn key(s: &str) -> Result<&str, String> {
    match base64::engine::general_purpose::STANDARD.decode(s) {
        Ok(k) if k.len() == 32 => Ok(s),
        _ => Err("Bad WireGuard key".into()),
    }
}

/// Bytes received and sent through the tunnel since it came up.
pub fn traffic() -> Option<(u64, u64)> {
    let read = |n: &str| std::fs::read_to_string(format!("/sys/class/net/{DEV}/statistics/{n}_bytes")).ok()?.trim().parse().ok();
    Some((read("rx")?, read("tx")?))
}

/// Whether there's a route out to connect through.
pub fn network_up() -> bool {
    ip("-4 route show default").is_ok_and(|out| !out.trim().is_empty())
}

pub struct Session {
    rules: Rules,
    apps: Vec<String>,
    started: Instant,
    pub warning: Option<String>,
}

impl Session {
    pub fn connect(server: &Server, private_key: &str, s: &Settings, blocked: &mut bool) -> Result<Session, String> {
        let endpoint: Ipv4Addr = server.station.parse().map_err(|_| "Server has no IPv4 address")?;
        let split = s.split_enabled && !s.split_apps.is_empty();
        let rules = Rules { kill_switch: s.kill_switch, leak_protection: s.leak_protection, allow_lan: s.allow_lan, split, dns: nord::dns_for(s.custom_dns_on, &s.custom_dns) };
        // Block first, then bring the tunnel up.
        apply(rules)?;
        *blocked |= s.kill_switch;
        routes_down();
        if !network_up() {
            return Err(crate::engine::NO_NETWORK.into());
        }
        let mut session = Session { rules, apps: if split { s.split_apps.clone() } else { Vec::new() }, started: Instant::now(), warning: None };

        ip(&format!("link add {DEV} type wireguard")).map_err(|e| format!("Can't create the VPN interface: {e}"))?;
        let conf = format!("[Interface]\nPrivateKey = {}\nFwMark = {MARK}\n[Peer]\nPublicKey = {}\nEndpoint = {endpoint}:51820\nAllowedIPs = 0.0.0.0/0\nPersistentKeepalive = 25\n", key(private_key)?, key(&server.public_key)?);
        run_with("wg", &["setconf", DEV, "/dev/stdin"], &conf)?;
        ip(&format!("-4 address add {TUNNEL_IP}/32 dev {DEV}"))?;
        ip(&format!("link set {DEV} mtu 1420 up"))?;
        ip(&format!("-4 route add default dev {DEV} table {MARK}"))?;
        ip(&format!("-4 rule add not fwmark {MARK} table {MARK}"))?;
        ip("-4 rule add table main suppress_prefixlength 0")?;
        let _ = std::fs::write("/proc/sys/net/ipv4/conf/all/src_valid_mark", "1");
        // systemd-resolved pins queries to a link, so tell it to use this one.
        // Without resolved, the nftables redirect covers DNS.
        if s.leak_protection {
            let _ = run("resolvectl", &["dns", DEV, &rules.dns[0].to_string(), &rules.dns[1].to_string()]);
            let _ = run("resolvectl", &["domain", DEV, "~."]);
            let _ = run("resolvectl", &["default-route", DEV, "yes"]);
            let _ = run("resolvectl", &["flush-caches"]);
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while session.handshake_age().is_none() {
            if Instant::now() > deadline {
                return Err(format!("{} didn't answer", server.name));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        session.started = Instant::now();
        set_excluded(&session.apps);
        sweep(&session.apps);
        Ok(session)
    }

    pub fn set_split(&mut self, apps: &[String]) -> Result<(), String> {
        self.rules.split = !apps.is_empty();
        self.apps = apps.to_vec();
        if apps.is_empty() {
            // Return everything to the normal group.
            for pid in std::fs::read_to_string(format!("{CGROUP}/cgroup.procs")).unwrap_or_default().lines() {
                let _ = std::fs::write("/sys/fs/cgroup/cgroup.procs", pid);
            }
        }
        apply(self.rules)?;
        set_excluded(&self.apps);
        sweep(&self.apps);
        Ok(())
    }

    fn handshake_age(&self) -> Option<Duration> {
        let out = run("wg", &["show", DEV, "latest-handshakes"]).ok()?;
        let at: u64 = out.split_whitespace().nth(1)?.parse().ok()?;
        (at > 0).then(|| SystemTime::now().duration_since(UNIX_EPOCH + Duration::from_secs(at)).unwrap_or_default())
    }

    /// Also picks up newly started excluded apps.
    pub fn healthy(&mut self) -> bool {
        sweep(&self.apps);
        self.started.elapsed() < Duration::from_secs(30) || self.handshake_age().is_some_and(|a| a < Duration::from_secs(190))
    }
}

/// With the kill switch on, traffic stays blocked until `unblock` is called.
impl Drop for Session {
    fn drop(&mut self) {
        set_excluded(&[]);
        routes_down();
        if !self.rules.kill_switch {
            unblock();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_folder_is_the_same_app() {
        assert_eq!(unversioned("/home/a/.config/discord/app-1.0.177/Discord"), unversioned("/home/a/.config/discord/app-1.0.178/Discord"));
        assert_ne!(unversioned("/opt/app-store/x"), unversioned("/opt/app-shop/x"));
    }

    /// Needs root on the host's own process namespace.
    #[test]
    #[ignore]
    fn hears_programs_start() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || watch(move |pid| { let _ = tx.send(pid); }));
        std::thread::sleep(Duration::from_millis(200));
        let child = Command::new("/bin/true").spawn().unwrap().id();
        assert!(std::iter::from_fn(|| rx.recv_timeout(Duration::from_secs(2)).ok()).any(|pid| pid == child));
    }

    #[test]
    fn rules_block_only_when_asked() {
        let all = ruleset(Rules { kill_switch: true, leak_protection: true, allow_lan: true, split: true, dns: [Ipv4Addr::new(9, 9, 9, 9); 2] });
        let off = ruleset(Rules { kill_switch: false, leak_protection: false, allow_lan: false, split: false, dns: [Ipv4Addr::new(9, 9, 9, 9); 2] });
        assert!(all.contains("\ndrop\n") && all.contains("dnat ip to") && all.contains("cgroupv2"));
        assert!(!off.contains("drop\n") && !off.contains("dnat"));
        assert!(all.contains("iifname \"mininord\" accept"));
        let no_lan = ruleset(Rules { kill_switch: true, leak_protection: true, allow_lan: false, split: false, dns: [Ipv4Addr::new(9, 9, 9, 9); 2] });
        assert!(!no_lan.contains("ip daddr { 10.0.0.0/8"));
        if let Ok(dir) = std::env::var("MININORD_DUMP") {
            std::fs::write(format!("{dir}/all.nft"), all).unwrap();
            std::fs::write(format!("{dir}/off.nft"), off).unwrap();
        }
    }
}
