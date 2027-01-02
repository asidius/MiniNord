//! One VPN session: WireGuardNT adapter, addresses, routes, firewall, split.
use super::{check, extract, firewall, system::flush_dns, last_error, split::Split, wide};
use crate::{config::Settings, nord::{self, Server}};
use base64::Engine as _;
use std::{net::Ipv4Addr, ptr::null_mut, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows_sys::core::GUID;
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::NetworkManagement::Ndis::{MediaConnectStateConnected, NET_LUID_LH};
use windows_sys::Win32::Networking::WinSock::*;
use windows_sys::Win32::System::LibraryLoader::*;

const DLL: &[u8] = include_bytes!("../../vendor/wireguard.dll");
const TUNNEL_IP: Ipv4Addr = Ipv4Addr::new(10, 5, 0, 2);
const ADAPTER_GUID: GUID = GUID::from_u128(0x6d1c2a40_8f0b_4c53_9d51_3b6a7e2f2000);
const ALREADY_EXISTS: u32 = 5010;

// Layout from wireguard.h (all structs are 8-byte aligned).
#[repr(C, align(8))]
struct WgInterface {
    flags: u32,
    listen_port: u16,
    private_key: [u8; 32],
    public_key: [u8; 32],
    peers_count: u32,
}
#[repr(C, align(8))]
struct WgPeer {
    flags: u32,
    reserved: u32,
    public_key: [u8; 32],
    preshared_key: [u8; 32],
    keepalive: u16,
    endpoint: SOCKADDR_INET,
    tx: u64,
    rx: u64,
    last_handshake: u64,
    allowed_count: u32,
}
#[repr(C, align(8))]
struct WgAllowedIp {
    address: [u8; 16],
    family: u16,
    cidr: u8,
    flags: u32,
}
#[repr(C)]
struct Config {
    interface: WgInterface,
    peer: WgPeer,
    allowed: WgAllowedIp,
}

type Handle = *mut core::ffi::c_void;
struct Api {
    create: unsafe extern "system" fn(*const u16, *const u16, *const GUID) -> Handle,
    close: unsafe extern "system" fn(Handle),
    luid: unsafe extern "system" fn(Handle, *mut NET_LUID_LH),
    set_state: unsafe extern "system" fn(Handle, i32) -> i32,
    set_config: unsafe extern "system" fn(Handle, *const u8, u32) -> i32,
    get_config: unsafe extern "system" fn(Handle, *mut u8, *mut u32) -> i32,
}

fn api() -> Result<Api, String> {
    let path = wide(&extract("wireguard.dll", DLL)?.to_string_lossy());
    unsafe {
        let lib = LoadLibraryExW(path.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
        if lib.is_null() {
            return Err(last_error("Loading WireGuard"));
        }
        macro_rules! f {
            ($n:literal) => {
                std::mem::transmute(GetProcAddress(lib, concat!($n, "\0").as_ptr()).ok_or(concat!("wireguard.dll lacks ", $n))?)
            };
        }
        Ok(Api {
            create: f!("WireGuardCreateAdapter"),
            close: f!("WireGuardCloseAdapter"),
            luid: f!("WireGuardGetAdapterLUID"),
            set_state: f!("WireGuardSetAdapterState"),
            set_config: f!("WireGuardSetConfiguration"),
            get_config: f!("WireGuardGetConfiguration"),
        })
    }
}

fn key(s: &str) -> Result<[u8; 32], String> {
    base64::engine::general_purpose::STANDARD.decode(s).ok().and_then(|v| v.try_into().ok()).ok_or_else(|| "Bad WireGuard key".into())
}

fn sockaddr(ip: Ipv4Addr, port: u16) -> SOCKADDR_INET {
    let mut a: SOCKADDR_INET = unsafe { std::mem::zeroed() };
    a.Ipv4.sin_family = AF_INET;
    a.Ipv4.sin_port = port.to_be();
    a.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
    a
}

/// The physical route used to reach the VPN server.
#[derive(Clone, Copy, PartialEq)]
struct Underlay {
    index: u32,
    gateway: [u8; 4],
    local: Ipv4Addr,
    local6: [u8; 16],
}

/// Best route to `dest` on any interface other than the tunnel. Looks at the
/// default routes, so it keeps working while our /1 routes are installed.
fn underlay(tunnel: u64) -> Option<Underlay> {
    unsafe {
        let mut table: *mut MIB_IPFORWARD_TABLE2 = null_mut();
        if GetIpForwardTable2(AF_INET, &mut table) != 0 || table.is_null() {
            return None;
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let mut best: Option<(u32, u32, [u8; 4])> = None;
        for r in rows.iter().filter(|r| r.DestinationPrefix.PrefixLength == 0 && r.InterfaceLuid.Value != tunnel) {
            let mut iface: MIB_IPINTERFACE_ROW = std::mem::zeroed();
            iface.Family = AF_INET;
            iface.InterfaceIndex = r.InterfaceIndex;
            if GetIpInterfaceEntry(&mut iface) != 0 || iface.Connected == 0 {
                continue;
            }
            let metric = r.Metric + iface.Metric;
            if best.map_or(true, |b| metric < b.0) {
                best = Some((metric, r.InterfaceIndex, r.NextHop.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes()));
            }
        }
        FreeMibTable(table.cast());
        let (_, index, gateway) = best?;

        let mut local = None;
        let mut local6 = [0u8; 16];
        let mut addrs: *mut MIB_UNICASTIPADDRESS_TABLE = null_mut();
        if GetUnicastIpAddressTable(AF_UNSPEC, &mut addrs) == 0 && !addrs.is_null() {
            let rows = std::slice::from_raw_parts((*addrs).Table.as_ptr(), (*addrs).NumEntries as usize);
            for r in rows.iter().filter(|r| r.InterfaceIndex == index) {
                if r.Address.si_family == AF_INET {
                    local = Some(Ipv4Addr::from(r.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes()));
                } else {
                    let a = r.Address.Ipv6.sin6_addr.u.Byte;
                    if a[0] & 0xe0 == 0x20 {
                        local6 = a; // global unicast
                    }
                }
            }
            FreeMibTable(addrs.cast());
        }
        Some(Underlay { index, gateway, local: local?, local6 })
    }
}

fn route(luid: u64, index: u32, dest: Ipv4Addr, bits: u8, gateway: [u8; 4]) -> MIB_IPFORWARD_ROW2 {
    let mut r: MIB_IPFORWARD_ROW2 = unsafe { std::mem::zeroed() };
    unsafe { InitializeIpForwardEntry(&mut r) };
    r.InterfaceLuid.Value = luid;
    r.InterfaceIndex = index;
    r.DestinationPrefix.Prefix = sockaddr(dest, 0);
    r.DestinationPrefix.PrefixLength = bits;
    r.NextHop = sockaddr(Ipv4Addr::from(gateway), 0);
    r.Metric = 0;
    r
}

/// Every NordLynx tunnel uses the same address, and Nord's own app leaves it on
/// its adapter. Ours then can't have it: handshakes work, traffic doesn't.
fn free_tunnel_ip(own: u64) -> Result<(), String> {
    unsafe {
        let mut table: *mut MIB_UNICASTIPADDRESS_TABLE = null_mut();
        check(GetUnicastIpAddressTable(AF_INET, &mut table), "Listing addresses")?;
        if table.is_null() {
            return Err("Listing addresses: Windows returned no table".into());
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let mut result = Ok(());
        for r in rows.iter().filter(|r| r.InterfaceLuid.Value != own && r.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes() == TUNNEL_IP.octets()) {
            let mut iface: MIB_IF_ROW2 = std::mem::zeroed();
            iface.InterfaceLuid = r.InterfaceLuid;
            // Never pull it from under a live connection.
            if GetIfEntry2(&mut iface) == 0 && iface.MediaConnectState == MediaConnectStateConnected {
                result = Err("Disconnect the NordVPN app first: it's using the VPN address".into());
            } else {
                crate::log::add("took the VPN address back from a disconnected adapter");
                result = result.and(check(DeleteUnicastIpAddressEntry(r), "Freeing the VPN address"));
            }
        }
        FreeMibTable(table.cast());
        result
    }
}

fn configure_interface(luid: NET_LUID_LH, resolvers: [Ipv4Addr; 2]) -> Result<(), String> {
    free_tunnel_ip(unsafe { luid.Value })?;
    unsafe {
        let mut a: MIB_UNICASTIPADDRESS_ROW = std::mem::zeroed();
        InitializeUnicastIpAddressEntry(&mut a);
        a.InterfaceLuid = luid;
        a.Address = sockaddr(TUNNEL_IP, 0);
        a.OnLinkPrefixLength = 32;
        a.DadState = 4; // IpDadStatePreferred
        let code = CreateUnicastIpAddressEntry(&a);
        if code != ALREADY_EXISTS {
            check(code, "Setting the tunnel address")?;
        }
        check(GetUnicastIpAddressEntry(&mut a), "The VPN adapter didn't get its address")?;

        let mut i: MIB_IPINTERFACE_ROW = std::mem::zeroed();
        InitializeIpInterfaceEntry(&mut i);
        i.Family = AF_INET;
        i.InterfaceLuid = luid;
        check(GetIpInterfaceEntry(&mut i), "Reading the tunnel interface")?;
        i.NlMtu = 1420;
        i.UseAutomaticMetric = 0;
        i.Metric = 0;
        i.SitePrefixLength = 0;
        check(SetIpInterfaceEntry(&mut i), "Configuring the tunnel interface")?;

        let mut guid: GUID = std::mem::zeroed();
        check(ConvertInterfaceLuidToGuid(&luid, &mut guid), "Finding the tunnel interface")?;
        let mut servers = wide(&format!("{},{}", resolvers[0], resolvers[1]));
        let mut dns: DNS_INTERFACE_SETTINGS = std::mem::zeroed();
        dns.Version = DNS_INTERFACE_SETTINGS_VERSION1;
        dns.Flags = DNS_SETTING_NAMESERVER as u64;
        dns.NameServer = servers.as_mut_ptr();
        check(SetInterfaceDnsSettings(guid, &dns), "Setting DNS")?;
    }
    Ok(())
}

/// Firewall state that outlives a single session (reconnects keep it).
pub struct Guard {
    base: firewall::Engine,
    filters: Option<firewall::Engine>,
}

impl Guard {
    fn new(s: &Settings) -> Result<Guard, String> {
        let base = firewall::Engine::open(false)?;
        base.add_sublayers()?;
        // Without a kill switch, filters must disappear if the app dies.
        let filters = if s.kill_switch { None } else { Some(firewall::Engine::open(true)?) };
        Ok(Guard { base, filters })
    }
    fn engine(&self) -> &firewall::Engine {
        self.filters.as_ref().unwrap_or(&self.base)
    }
}

/// Remove every filter: used on disconnect and quit.
pub fn unblock() {
    if let Ok(e) = firewall::Engine::open(false) {
        e.clear();
        e.remove_sublayers();
    }
}

/// Clear anything a crash or forced shutdown left behind. `hold` keeps the
/// block, for a start that is about to connect.
/// Bytes received and sent through the tunnel since it came up.
pub fn traffic() -> Option<(u64, u64)> {
    let name = wide("MiniNord");
    unsafe {
        let mut row: MIB_IF_ROW2 = std::mem::zeroed();
        if ConvertInterfaceAliasToLuid(name.as_ptr(), &mut row.InterfaceLuid) != 0 || GetIfEntry2(&mut row) != 0 {
            return None;
        }
        Some((row.InOctets, row.OutOctets))
    }
}

/// Whether there's a route out to connect through.
pub fn network_up() -> bool {
    underlay(0).is_some()
}

pub fn cleanup_leftovers(hold: bool) {
    Split::remove_leftover();
    if !hold {
        unblock();
    }
}

pub struct Session {
    api: Api,
    adapter: Handle,
    luid: u64,
    endpoint: Ipv4Addr,
    underlay: Underlay,
    guard: Guard,
    split: Option<Split>,
    host_route: Option<MIB_IPFORWARD_ROW2>,
    rules: firewall::Rules,
    started: Instant,
    /// Non-fatal problem to show the user.
    pub warning: Option<String>,
}
unsafe impl Send for Session {}

impl Session {
    pub fn connect(server: &Server, private_key: &str, s: &Settings, blocked: &mut bool) -> Result<Session, String> {
        let endpoint: Ipv4Addr = server.station.parse().map_err(|_| "Server has no IPv4 address")?;
        let guard = Guard::new(s)?;
        let mut rules = firewall::Rules { kill_switch: s.kill_switch, leak_protection: s.leak_protection, allow_lan: s.allow_lan, boot: s.kill_switch && s.boot_block, tunnel_luid: None, endpoint: Some(endpoint), dns: nord::dns_for(s.custom_dns_on, &s.custom_dns) };
        // Block first, even with no network yet, then bring the tunnel up.
        guard.engine().apply(&rules)?;
        *blocked |= s.kill_switch;
        let under = underlay(0).ok_or(crate::engine::NO_NETWORK)?;
        let api = api()?;

        let (name, kind) = (wide("MiniNord"), wide("MiniNord"));
        let adapter = unsafe { (api.create)(name.as_ptr(), kind.as_ptr(), &ADAPTER_GUID) };
        if adapter.is_null() {
            return Err(last_error("Creating the VPN adapter"));
        }
        let mut luid: NET_LUID_LH = unsafe { std::mem::zeroed() };
        unsafe { (api.luid)(adapter, &mut luid) };
        let luid_value = unsafe { luid.Value };
        let mut session = Session { api, adapter, luid: luid_value, endpoint, underlay: under, guard, split: None, host_route: None, rules, started: Instant::now(), warning: None };

        let mut cfg: Config = unsafe { std::mem::zeroed() };
        cfg.interface.flags = 1 << 1 | 1 << 3; // private key, replace peers
        cfg.interface.private_key = key(private_key)?;
        cfg.interface.peers_count = 1;
        cfg.peer.flags = 1 | 1 << 2 | 1 << 3 | 1 << 5; // public key, keepalive, endpoint, replace ips
        cfg.peer.public_key = key(&server.public_key)?;
        cfg.peer.keepalive = 25;
        cfg.peer.endpoint = sockaddr(endpoint, 51820);
        cfg.peer.allowed_count = 1;
        cfg.allowed.family = AF_INET; // 0.0.0.0/0
        session.add_host_route()?;
        if unsafe { (session.api.set_config)(adapter, (&cfg as *const Config).cast(), std::mem::size_of::<Config>() as u32) } == 0 {
            return Err(last_error("Configuring WireGuard"));
        }
        if unsafe { (session.api.set_state)(adapter, 1) } == 0 {
            return Err(last_error("Starting WireGuard"));
        }
        configure_interface(luid, rules.dns)?;
        // Two halves of the internet beat the default route without replacing it.
        for dest in [Ipv4Addr::new(0, 0, 0, 0), Ipv4Addr::new(128, 0, 0, 0)] {
            let r = route(luid_value, 0, dest, 1, [0; 4]);
            let code = unsafe { CreateIpForwardEntry2(&r) };
            if code != ALREADY_EXISTS {
                check(code, "Adding VPN route")?;
            }
        }
        rules.tunnel_luid = Some(luid_value);
        session.rules = rules;
        session.guard.engine().apply(&rules)?;
        // Answers from the old resolver must not outlive it.
        flush_dns();

        let deadline = Instant::now() + Duration::from_secs(10);
        while session.handshake_age().is_none() {
            if Instant::now() > deadline {
                return Err(format!("{} didn't answer", server.name));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        if s.split_enabled && !s.split_apps.is_empty() {
            // Without it those apps just use the VPN, so stay connected.
            session.warning = session.set_split(&s.split_apps).err();
        }
        Ok(session)
    }

    fn add_host_route(&mut self) -> Result<(), String> {
        self.remove_host_route();
        let r = route(0, self.underlay.index, self.endpoint, 32, self.underlay.gateway);
        let code = unsafe { CreateIpForwardEntry2(&r) };
        if code != ALREADY_EXISTS {
            check(code, "Adding server route")?;
            self.host_route = Some(r);
        }
        Ok(())
    }

    fn remove_host_route(&mut self) {
        if let Some(r) = self.host_route.take() {
            unsafe { DeleteIpForwardEntry2(&r) };
        }
    }

    pub fn set_split(&mut self, apps: &[String]) -> Result<(), String> {
        if apps.is_empty() {
            self.split = None;
            return Ok(());
        }
        if self.split.is_none() {
            let s = Split::start()?;
            s.set_addresses(TUNNEL_IP, self.underlay.local, [0; 16], self.underlay.local6)?;
            self.split = Some(s);
        }
        self.split.as_ref().unwrap().set_apps(apps)
    }

    /// Time since the last WireGuard handshake; None before the first one.
    fn handshake_age(&self) -> Option<Duration> {
        let mut buf = [0u64; 64];
        let mut len = std::mem::size_of_val(&buf) as u32;
        if unsafe { (self.api.get_config)(self.adapter, buf.as_mut_ptr().cast(), &mut len) } == 0 {
            return None;
        }
        // SAFETY: the buffer starts with the interface and is 8-byte aligned.
        let peers = unsafe { (*buf.as_ptr().cast::<WgInterface>()).peers_count };
        if peers == 0 || (len as usize) < std::mem::size_of::<WgInterface>() + std::mem::size_of::<WgPeer>() {
            return None;
        }
        let peer = unsafe { &*(buf.as_ptr().cast::<u8>().add(std::mem::size_of::<WgInterface>()).cast::<WgPeer>()) };
        let at = peer.last_handshake.checked_sub(116_444_736_000_000_000)?;
        SystemTime::now().duration_since(UNIX_EPOCH).ok()?.checked_sub(Duration::from_nanos(at * 100)).or(Some(Duration::ZERO))
    }

    /// Follow network changes and report whether the tunnel is still alive.
    pub fn healthy(&mut self) -> bool {
        match underlay(self.luid) {
            None => return false,
            Some(u) if u != self.underlay => {
                self.underlay = u;
                if self.add_host_route().is_err() {
                    return false;
                }
                if let Some(s) = &self.split {
                    let _ = s.set_addresses(TUNNEL_IP, u.local, [0; 16], u.local6);
                }
            }
            _ => {}
        }
        // WireGuard re-handshakes every two minutes while traffic flows.
        self.started.elapsed() < Duration::from_secs(30) || self.handshake_age().is_some_and(|a| a < Duration::from_secs(190))
    }
}

/// Tears the tunnel down. With the kill switch on, traffic stays blocked until
/// `unblock` is called.
impl Drop for Session {
    fn drop(&mut self) {
        self.split = None;
        if self.rules.kill_switch {
            self.rules.tunnel_luid = None;
            let _ = self.guard.engine().apply(&self.rules);
        }
        self.remove_host_route();
        unsafe { (self.api.close)(self.adapter) };
    }
}
