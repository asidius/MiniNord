//! Kill switch and leak protection with the Windows Filtering Platform.
//!
//! Two sublayers: BASE (kill switch, IPv6) and DNS. A block in either wins.
//! The split-tunnel driver adds its own higher-weighted permits to both, which
//! is how excluded apps get past these blocks.
use super::{check, wide};
use std::{net::Ipv4Addr, ptr::null_mut};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::*;

pub const BASE: GUID = GUID::from_u128(0x6d1c2a40_8f0b_4c53_9d51_3b6a7e2f0001);
pub const DNS: GUID = GUID::from_u128(0x6d1c2a40_8f0b_4c53_9d51_3b6a7e2f0002);
const FILTER_KEY: u128 = 0x6d1c2a40_8f0b_4c53_9d51_3b6a7e2f1000;
const MAX_FILTERS: u128 = 160;
const LAN4: [(Ipv4Addr, u8); 6] = [
    (Ipv4Addr::new(10, 0, 0, 0), 8),
    (Ipv4Addr::new(172, 16, 0, 0), 12),
    (Ipv4Addr::new(192, 168, 0, 0), 16),
    (Ipv4Addr::new(169, 254, 0, 0), 16),
    (Ipv4Addr::new(224, 0, 0, 0), 4),
    (Ipv4Addr::new(255, 255, 255, 255), 32),
];

/// What the current filter set should allow.
#[derive(Clone, Copy)]
pub struct Rules {
    pub kill_switch: bool,
    pub leak_protection: bool,
    pub allow_lan: bool,
    /// The block survives a restart, until a connection or `unblock` replaces it.
    pub boot: bool,
    pub tunnel_luid: Option<u64>,
    pub endpoint: Option<Ipv4Addr>,
    /// The only resolvers leak protection lets through.
    pub dns: [Ipv4Addr; 2],
}

enum Cond {
    Loopback,
    Interface(u64),
    Remote4(Ipv4Addr, u8),
    /// Where a forwarded packet is going, and through which adapter.
    Dest4(Ipv4Addr, u8),
    /// Where a forwarded packet came from.
    Source4(Ipv4Addr, u8),
    Via(u64),
    Remote6([u8; 16], u8),
    RemotePort(u16),
    LocalPort(u16),
    Protocol(u8),
}

#[derive(Clone, Copy)]
struct Layer {
    key: GUID,
    v6: bool,
}
const OUT4: Layer = Layer { key: FWPM_LAYER_ALE_AUTH_CONNECT_V4, v6: false };
const IN4: Layer = Layer { key: FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4, v6: false };
const OUT6: Layer = Layer { key: FWPM_LAYER_ALE_AUTH_CONNECT_V6, v6: true };
const IN6: Layer = Layer { key: FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6, v6: true };
const ALL: [Layer; 4] = [OUT4, IN4, OUT6, IN6];
/// Traffic routed for virtual machines and containers.
const FWD4: Layer = Layer { key: FWPM_LAYER_IPFORWARD_V4, v6: false };
const FWD6: Layer = Layer { key: FWPM_LAYER_IPFORWARD_V6, v6: true };

struct Spec {
    layer: Layer,
    sublayer: GUID,
    weight: u8,
    permit: bool,
    conds: Vec<Cond>,
    flags: u32,
}

fn specs(r: &Rules) -> Vec<Spec> {
    let mut v = Vec::new();
    let mut add = |layer: Layer, sublayer: GUID, weight: u8, permit: bool, conds: Vec<Cond>| v.push(Spec { layer, sublayer, weight, permit, conds, flags: 0 });
    let link_local: [u8; 16] = std::net::Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0).octets();
    let multicast6: [u8; 16] = std::net::Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0).octets();

    if r.kill_switch {
        for l in ALL {
            add(l, BASE, 0, false, vec![]);
        }
    } else if r.leak_protection {
        // Nord's tunnel is IPv4 only, so IPv6 would go around it.
        add(OUT6, BASE, 0, false, vec![]);
        add(IN6, BASE, 0, false, vec![]);
    }
    if r.kill_switch || r.leak_protection {
        for l in ALL {
            add(l, BASE, 12, true, vec![Cond::Loopback]);
            if let Some(luid) = r.tunnel_luid {
                if !l.v6 {
                    add(l, BASE, 11, true, vec![Cond::Interface(luid)]);
                }
            }
        }
        for l in [OUT6, IN6] {
            add(l, BASE, 10, true, vec![Cond::Remote6(link_local, 10)]);
            add(l, BASE, 10, true, vec![Cond::Remote6(multicast6, 8)]);
        }
    }
    if r.kill_switch {
        for l in [OUT4, IN4] {
            if let Some(ip) = r.endpoint {
                add(l, BASE, 10, true, vec![Cond::Remote4(ip, 32), Cond::Protocol(17), Cond::RemotePort(51820)]);
            }
            // DHCP, so the network itself keeps working.
            add(l, BASE, 10, true, vec![Cond::Protocol(17), Cond::LocalPort(68), Cond::RemotePort(67)]);
            if r.allow_lan {
                for (net, bits) in LAN4 {
                    add(l, BASE, 9, true, vec![Cond::Remote4(net, bits)]);
                }
            }
        }
    }
    if r.kill_switch {
        for l in [FWD4, FWD6] {
            add(l, BASE, 0, false, vec![]);
            if let Some(luid) = r.tunnel_luid {
                add(l, BASE, 11, true, vec![Cond::Via(luid)]);
            }
        }
        if !r.allow_lan {
            // Virtual machines and containers don't reach the local network
            // either. Conditions on one field are alternatives.
            let from = LAN4.iter().map(|&(n, b)| Cond::Source4(n, b));
            let to = LAN4.iter().map(|&(n, b)| Cond::Dest4(n, b));
            add(FWD4, BASE, 10, false, from.chain(to).collect());
        }
        // Replies on their way back to a virtual machine.
        for (net, bits) in LAN4 {
            add(FWD4, BASE, 9, true, vec![Cond::Dest4(net, bits)]);
        }
    }
    // Port 53 is judged by the DNS sublayer alone.
    if r.leak_protection {
        for l in [OUT4, OUT6] {
            add(l, BASE, 8, true, vec![Cond::RemotePort(53)]);
            add(l, DNS, 0, false, vec![Cond::RemotePort(53)]);
            add(l, DNS, 12, true, vec![Cond::Loopback]);
        }
        if let Some(luid) = r.tunnel_luid {
            for ip in r.dns {
                add(OUT4, DNS, 11, true, vec![Cond::Interface(luid), Cond::Remote4(ip, 32), Cond::RemotePort(53)]);
            }
        }
    }
    if r.boot {
        for s in &mut v {
            s.flags = FWPM_FILTER_FLAG_PERSISTENT;
        }
        // Covers the moments before the firewall service is up.
        for layer in ALL {
            let spec = |weight, permit, conds| Spec { layer, sublayer: GUID::from_u128(0), weight, permit, conds, flags: FWPM_FILTER_FLAG_BOOTTIME };
            v.push(spec(0, false, vec![]));
            v.push(spec(12, true, vec![Cond::Loopback]));
        }
    }
    v
}

pub struct Engine(HANDLE);
unsafe impl Send for Engine {}

impl Engine {
    /// A dynamic session's objects vanish if the app dies. A normal session's
    /// stay until removed or reboot, which is what the kill switch needs.
    pub fn open(dynamic: bool) -> Result<Engine, String> {
        let mut name = wide("MiniNord");
        let mut session: FWPM_SESSION0 = unsafe { std::mem::zeroed() };
        session.displayData.name = name.as_mut_ptr();
        session.txnWaitTimeoutInMSec = 5000;
        if dynamic {
            session.flags = FWPM_SESSION_FLAG_DYNAMIC;
        }
        let mut h: HANDLE = null_mut();
        check(unsafe { FwpmEngineOpen0(std::ptr::null(), 10 /* RPC_C_AUTHN_WINNT */, std::ptr::null(), &session, &mut h) }, "Opening the Windows firewall")?;
        Ok(Engine(h))
    }

    fn transaction(&self, f: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        check(unsafe { FwpmTransactionBegin0(self.0, 0) }, "Firewall transaction")?;
        match f() {
            Ok(()) => check(unsafe { FwpmTransactionCommit0(self.0) }, "Firewall commit"),
            Err(e) => {
                unsafe { FwpmTransactionAbort0(self.0) };
                Err(e)
            }
        }
    }

    fn delete_filters(&self) {
        for i in 0..MAX_FILTERS {
            let key = GUID::from_u128(FILTER_KEY + i);
            unsafe { FwpmFilterDeleteByKey0(self.0, &key) };
        }
    }

    /// Create our two sublayers. Must come from a non-dynamic session, because
    /// the split-tunnel driver refers to them from its own session.
    pub fn add_sublayers(&self) -> Result<(), String> {
        for (key, weight, label) in [(BASE, 0xfff0u16, "MiniNord"), (DNS, 0xffef, "MiniNord DNS")] {
            let mut name = wide(label);
            let mut s: FWPM_SUBLAYER0 = unsafe { std::mem::zeroed() };
            s.subLayerKey = key;
            // So that filters which survive a restart can live in it.
            s.flags = FWPM_SUBLAYER_FLAG_PERSISTENT;
            s.displayData.name = name.as_mut_ptr();
            s.weight = weight;
            let code = unsafe { FwpmSubLayerAdd0(self.0, &s, null_mut()) };
            if code != 0x8032_0009 {
                // FWP_E_ALREADY_EXISTS is fine.
                check(code, "Adding firewall sublayer")?;
            }
        }
        Ok(())
    }

    /// Swap the whole filter set in one step, so there is never a gap.
    pub fn apply(&self, rules: &Rules) -> Result<(), String> {
        let list = specs(rules);
        assert!((list.len() as u128) <= MAX_FILTERS);
        self.transaction(|| {
            self.delete_filters();
            list.iter().enumerate().try_for_each(|(i, s)| self.add(GUID::from_u128(FILTER_KEY + i as u128), s))
        })
    }

    pub fn clear(&self) {
        let _ = self.transaction(|| {
            self.delete_filters();
            Ok(())
        });
    }

    pub fn remove_sublayers(&self) {
        unsafe {
            FwpmSubLayerDeleteByKey0(self.0, &BASE);
            FwpmSubLayerDeleteByKey0(self.0, &DNS);
        }
    }

    fn add(&self, key: GUID, spec: &Spec) -> Result<(), String> {
        // Boxed values the conditions point to; they must outlive FwpmFilterAdd0.
        let mut v4: Vec<Box<FWP_V4_ADDR_AND_MASK>> = Vec::new();
        let mut v6: Vec<Box<FWP_V6_ADDR_AND_MASK>> = Vec::new();
        let mut luids: Vec<Box<u64>> = Vec::new();
        let mut conds: Vec<FWPM_FILTER_CONDITION0> = Vec::new();
        for c in &spec.conds {
            let mut fc: FWPM_FILTER_CONDITION0 = unsafe { std::mem::zeroed() };
            fc.matchType = FWP_MATCH_EQUAL;
            let val = &mut fc.conditionValue;
            match c {
                Cond::Loopback => {
                    fc.fieldKey = FWPM_CONDITION_FLAGS;
                    fc.matchType = FWP_MATCH_FLAGS_ALL_SET;
                    val.r#type = FWP_UINT32;
                    val.Anonymous.uint32 = FWP_CONDITION_FLAG_IS_LOOPBACK;
                }
                Cond::Interface(l) | Cond::Via(l) => {
                    fc.fieldKey = if matches!(c, Cond::Via(_)) { FWPM_CONDITION_IP_FORWARD_INTERFACE } else { FWPM_CONDITION_IP_LOCAL_INTERFACE };
                    luids.push(Box::new(*l));
                    val.r#type = FWP_UINT64;
                    val.Anonymous.uint64 = &mut **luids.last_mut().unwrap();
                }
                Cond::Remote4(ip, bits) | Cond::Dest4(ip, bits) | Cond::Source4(ip, bits) => {
                    fc.fieldKey = match c {
                        Cond::Dest4(..) => FWPM_CONDITION_IP_DESTINATION_ADDRESS,
                        Cond::Source4(..) => FWPM_CONDITION_IP_SOURCE_ADDRESS,
                        _ => FWPM_CONDITION_IP_REMOTE_ADDRESS,
                    };
                    let mask = u32::MAX.checked_shl(32 - *bits as u32).unwrap_or(0);
                    v4.push(Box::new(FWP_V4_ADDR_AND_MASK { addr: u32::from(*ip), mask }));
                    val.r#type = FWP_V4_ADDR_MASK;
                    val.Anonymous.v4AddrMask = &mut **v4.last_mut().unwrap();
                }
                Cond::Remote6(addr, bits) => {
                    fc.fieldKey = FWPM_CONDITION_IP_REMOTE_ADDRESS;
                    v6.push(Box::new(FWP_V6_ADDR_AND_MASK { addr: *addr, prefixLength: *bits }));
                    val.r#type = FWP_V6_ADDR_MASK;
                    val.Anonymous.v6AddrMask = &mut **v6.last_mut().unwrap();
                }
                Cond::RemotePort(p) | Cond::LocalPort(p) => {
                    fc.fieldKey = if matches!(c, Cond::RemotePort(_)) { FWPM_CONDITION_IP_REMOTE_PORT } else { FWPM_CONDITION_IP_LOCAL_PORT };
                    val.r#type = FWP_UINT16;
                    val.Anonymous.uint16 = *p;
                }
                Cond::Protocol(p) => {
                    fc.fieldKey = FWPM_CONDITION_IP_PROTOCOL;
                    val.r#type = FWP_UINT8;
                    val.Anonymous.uint8 = *p;
                }
            }
            conds.push(fc);
        }
        debug_assert!(spec.layer.v6 || v6.is_empty());
        let mut name = wide("MiniNord");
        let mut f: FWPM_FILTER0 = unsafe { std::mem::zeroed() };
        f.filterKey = key;
        f.flags = spec.flags;
        f.displayData.name = name.as_mut_ptr();
        f.layerKey = spec.layer.key;
        f.subLayerKey = spec.sublayer;
        f.weight.r#type = FWP_UINT8;
        f.weight.Anonymous.uint8 = spec.weight;
        f.numFilterConditions = conds.len() as u32;
        f.filterCondition = if conds.is_empty() { null_mut() } else { conds.as_mut_ptr() };
        f.action.r#type = if spec.permit { FWP_ACTION_PERMIT } else { FWP_ACTION_BLOCK };
        check(unsafe { FwpmFilterAdd0(self.0, &f, null_mut(), null_mut()) }, "Adding firewall rule")
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { FwpmEngineClose0(self.0) };
    }
}

/// Changes the machine's firewall, so only CI's throwaway Windows runs it.
#[cfg(test)]
mod live {
    use super::*;
    use std::{net::TcpStream, time::Duration};

    fn online() -> bool {
        (0..3).any(|_| TcpStream::connect_timeout(&([1, 1, 1, 1], 443).into(), Duration::from_secs(3)).is_ok())
    }

    #[test]
    #[ignore]
    fn kill_switch_blocks_and_releases() {
        assert!(online(), "no network to start with");
        for boot in [false, true] {
            let engine = Engine::open(false).unwrap();
            engine.add_sublayers().unwrap();
            let rules = Rules { kill_switch: true, leak_protection: true, allow_lan: false, boot, tunnel_luid: Some(1), endpoint: Some(Ipv4Addr::new(192, 0, 2, 1)), dns: [Ipv4Addr::new(9, 9, 9, 9); 2] };
            let applied = engine.apply(&rules);
            let blocked = !online();
            // Closing the session must not lift it.
            drop(engine);
            let still = !online();
            crate::win::unblock();
            assert_eq!(applied, Ok(()), "boot = {boot}");
            assert!(blocked && still, "traffic got through, boot = {boot}");
            assert!(online(), "still blocked after unblock, boot = {boot}");
        }
    }

    #[test]
    #[ignore]
    fn key_folder_is_admin_only() {
        crate::config::save_key("test-key").unwrap();
        assert_eq!(crate::config::load_key().as_deref(), Some("test-key"));
        let dir = crate::win::install_dir().join("private");
        let out = std::process::Command::new(crate::win::system32().join("icacls.exe")).arg(dir.join("key.bin")).output().unwrap();
        let acl = String::from_utf8_lossy(&out.stdout).to_string();
        crate::config::forget_key();
        assert!(acl.contains("Administrators") && !acl.contains("Users:"), "{acl}");
    }
}
