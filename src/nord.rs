//! NordVPN web API. Unofficial use of the endpoints Nord's own apps call.
use std::net::Ipv4Addr;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::{sync::{Arc, OnceLock}, time::Duration};

const BASE: &str = "https://api.nordvpn.com/v1";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct City {
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Country {
    pub id: u32,
    pub name: String,
    pub code: String,
    #[serde(default, rename = "serverCount")]
    pub server_count: u32,
    #[serde(default)]
    pub cities: Vec<City>,
}

/// A WireGuard (NordLynx) server, flattened from the API's nested shape.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Server {
    pub name: String,
    pub hostname: String,
    pub station: String,
    pub load: u32,
    pub city: String,
    pub country_id: u32,
    pub public_key: String,
    /// Milliseconds to reach it, when it was picked by measuring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ping: Option<u32>,
}

#[derive(Deserialize)]
struct RawServer {
    name: String,
    hostname: String,
    station: String,
    #[serde(default)]
    load: u32,
    #[serde(default)]
    locations: Vec<RawLocation>,
    #[serde(default)]
    technologies: Vec<RawTech>,
}
#[derive(Deserialize)]
struct RawLocation {
    country: RawCountry,
}
#[derive(Deserialize)]
struct RawCountry {
    #[serde(default)]
    id: u32,
    city: Option<City>,
}
#[derive(Deserialize)]
struct RawTech {
    #[serde(default)]
    metadata: Vec<RawMeta>,
}
#[derive(Deserialize)]
struct RawMeta {
    name: String,
    value: String,
}

const NORD_DNS: [Ipv4Addr; 2] = [Ipv4Addr::new(103, 86, 96, 100), Ipv4Addr::new(103, 86, 99, 100)];

/// One or two public resolvers as typed, such as "9.9.9.9, 149.112.112.112".
/// A private address can't be reached through the tunnel.
pub fn parse_dns(text: &str) -> Option<[Ipv4Addr; 2]> {
    let list: Vec<Ipv4Addr> = text.split([',', ';', ' ']).filter(|s| !s.is_empty()).map(|s| s.parse().ok()).collect::<Option<_>>()?;
    let public = |a: &Ipv4Addr| !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_multicast() || a.is_broadcast() || a.octets()[0] == 0);
    ((1..=2).contains(&list.len()) && list.iter().all(public)).then(|| [list[0], list[list.len() - 1]])
}

/// The resolvers to use inside the tunnel.
pub fn dns_for(custom_on: bool, custom: &str) -> [Ipv4Addr; 2] {
    custom_on.then(|| parse_dns(custom)).flatten().unwrap_or(NORD_DNS)
}

fn flatten(r: RawServer, country_id: u32) -> Option<Server> {
    let public_key = r.technologies.iter().flat_map(|t| &t.metadata).find(|m| m.name == "public_key")?.value.clone();
    let loc = r.locations.first();
    Some(Server {
        city: loc.and_then(|l| l.country.city.as_ref()).map(|c| c.name.clone()).unwrap_or_default(),
        country_id: loc.map(|l| l.country.id).filter(|&i| i != 0).unwrap_or(country_id),
        name: r.name,
        hostname: r.hostname,
        station: r.station,
        load: r.load,
        public_key,
        ping: None,
    })
}

pub fn parse_servers(json: &str, country_id: u32) -> Result<Vec<Server>, String> {
    let raw: Vec<RawServer> = serde_json::from_str(json).map_err(|e| format!("Unexpected server list: {e}"))?;
    Ok(raw.into_iter().filter_map(|r| flatten(r, country_id)).collect())
}

pub fn agent() -> Result<ureq::Agent, String> {
    // The TLS setup is reused. Connections aren't: one opened before the tunnel
    // changed is dead, and the internet check needs a fresh one.
    static TLS: OnceLock<Arc<native_tls::TlsConnector>> = OnceLock::new();
    let tls = match TLS.get() {
        Some(t) => t.clone(),
        None => {
            let made = Arc::new(native_tls::TlsConnector::new().map_err(|e| e.to_string())?);
            TLS.get_or_init(|| made).clone()
        }
    };
    Ok(ureq::AgentBuilder::new().tls_connector(tls).https_only(true).timeout(Duration::from_secs(20)).user_agent("MiniNord/0.1").build())
}

fn get(url: &str, auth: Option<&str>) -> Result<String, String> {
    let mut req = agent()?.get(url);
    if let Some(a) = auth {
        req = req.set("Authorization", a);
    }
    match req.call() {
        Ok(r) => {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut std::io::Read::take(r.into_reader(), 64 << 20), &mut s).map_err(|e| e.to_string())?;
            Ok(s)
        }
        Err(ureq::Error::Status(401, _)) => Err("Nord rejected the access token".into()),
        Err(ureq::Error::Status(c, _)) => Err(format!("Nord API error {c}")),
        Err(e) => Err(format!("Can't reach Nord: {e}")),
    }
}

/// Exchange an access token for the account's WireGuard private key.
pub fn private_key(token: &str) -> Result<String, String> {
    let auth = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("token:{}", token.trim())));
    let body = get(&format!("{BASE}/users/services/credentials"), Some(&auth))?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    v["nordlynx_private_key"].as_str().map(str::to_string).ok_or_else(|| "No VPN key on this account. Is the subscription active?".into())
}

/// The address websites see.
pub fn public_ip() -> Option<String> {
    let body = get(&format!("{BASE}/helpers/ips/insights"), None).ok()?;
    let ip = serde_json::from_str::<serde_json::Value>(&body).ok()?.get("ip")?.as_str()?.to_string();
    ip.parse::<std::net::IpAddr>().ok().map(|_| ip)
}

pub fn countries() -> Result<Vec<Country>, String> {
    let body = get(&format!("{BASE}/servers/countries"), None)?;
    let mut list: Vec<Country> = serde_json::from_str(&body).map_err(|e| format!("Unexpected country list: {e}"))?;
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(list)
}

fn recommendations_url(country_id: Option<u32>, limit: u32) -> String {
    let mut u = format!("{BASE}/servers/recommendations?limit={limit}&filters%5Bservers_technologies%5D%5Bidentifier%5D=wireguard_udp");
    if let Some(id) = country_id {
        u += &format!("&filters%5Bcountry_id%5D={id}");
    }
    for f in ["name", "hostname", "station", "load", "technologies.metadata", "locations.country.id", "locations.country.city.name"] {
        u += &format!("&fields%5Bservers.{f}%5D");
    }
    u
}

/// Nord's recommended order (nearest and least loaded first).
pub fn servers(country_id: Option<u32>, limit: u32) -> Result<Vec<Server>, String> {
    parse_servers(&get(&recommendations_url(country_id, limit), None)?, country_id.unwrap_or(0))
}

/// Time to open a connection to the server, the best of two tries.
fn time_to(station: &str) -> Option<u32> {
    let addr = std::net::SocketAddr::new(station.parse().ok()?, 443);
    (0..2)
        .filter_map(|_| {
            let from = std::time::Instant::now();
            std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(900)).ok()?;
            Some(from.elapsed().as_millis() as u32)
        })
        .min()
}

/// Nearest first. Servers that don't answer keep Nord's order at the end.
/// Only meaningful with no VPN up: through a tunnel it would time the exit.
pub fn by_ping(list: Vec<Server>) -> Vec<Server> {
    let timing: Vec<_> = list.iter().map(|s| { let station = s.station.clone(); std::thread::spawn(move || time_to(&station)) }).collect();
    let pings = timing.into_iter().map(|t| t.join().unwrap_or(None));
    nearest(list.into_iter().zip(pings).map(|(s, ping)| Server { ping, ..s }).collect())
}

fn nearest(mut list: Vec<Server>) -> Vec<Server> {
    list.sort_by_key(|s| s.ping.unwrap_or(u32::MAX));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_first_and_silent_servers_last() {
        let server = |h: &str, ping| Server { name: h.into(), hostname: h.into(), station: String::new(), load: 0, city: String::new(), country_id: 1, public_key: String::new(), ping };
        let order: Vec<String> = nearest(vec![server("a", None), server("b", Some(40)), server("c", Some(8)), server("d", None)]).into_iter().map(|s| s.hostname).collect();
        assert_eq!(order, ["c", "b", "a", "d"]);
    }

    #[test]
    fn parses_nested_servers_and_skips_ones_without_a_key() {
        let json = r#"[
          {"name":"Netherlands #1","hostname":"nl1.nordvpn.com","station":"1.2.3.4","load":12,
           "locations":[{"country":{"id":153,"city":{"name":"Amsterdam"}}}],
           "technologies":[{"metadata":[]},{"metadata":[{"name":"public_key","value":"abc="}]}]},
          {"name":"x","hostname":"y","station":"1.1.1.1","technologies":[]}
        ]"#;
        let s = parse_servers(json, 0).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].city.as_str(), s[0].country_id, s[0].load), ("Amsterdam", 153, 12));
        let quad9 = std::net::Ipv4Addr::new(9, 9, 9, 9);
        assert_eq!(super::dns_for(true, " 9.9.9.9 "), [quad9; 2]);
        assert_eq!(super::dns_for(false, "9.9.9.9"), super::NORD_DNS);
        assert!(["", "dns.google", "192.168.1.1", "1.1.1.1 8.8.8.8 9.9.9.9"].iter().all(|t| super::parse_dns(t).is_none()));
    }
}
