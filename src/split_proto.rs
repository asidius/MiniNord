//! Wire format of Mullvad's split-tunnel driver 1.3.0.0 (64-bit only).
//! Checked against fixtures generated from the driver's C headers.

pub const INITIALIZE: u32 = 0x8000_0004;
pub const REGISTER_PROCESSES: u32 = 0x8000_000c;
pub const REGISTER_ADDRESSES: u32 = 0x8000_0010;
pub const SET_CONFIGURATION: u32 = 0x8000_0018;
pub const CLEAR_CONFIGURATION: u32 = 0x8000_0023;
pub const GET_STATE: u32 = 0x8000_0024;
pub const RESET: u32 = 0x8000_002f;

pub const STATE_STARTED: u64 = 1;

pub struct Process {
    pub pid: u32,
    pub parent: u32,
    /// NT device path, empty if it couldn't be read.
    pub path: String,
}

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn put64(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

/// Header (count, total length), fixed-size entries, then the strings.
fn table(names: &[Vec<u8>], entry: usize, fill: impl Fn(usize, &mut [u8], u64, u16)) -> Vec<u8> {
    let start = 16 + names.len() * entry;
    let mut total = start + names.iter().map(Vec::len).sum::<usize>();
    // The driver insists the string area isn't empty.
    if total == start {
        total += 2;
    }
    let mut b = vec![0u8; total];
    put64(&mut b, 0, names.len() as u64);
    put64(&mut b, 8, total as u64);
    let mut cursor = start;
    for (i, n) in names.iter().enumerate() {
        let at = 16 + i * entry;
        fill(i, &mut b[at..at + entry], (cursor - start) as u64, n.len() as u16);
        b[cursor..cursor + n.len()].copy_from_slice(n);
        cursor += n.len();
    }
    b
}

pub fn configuration(paths: &[String]) -> Vec<u8> {
    let names: Vec<_> = paths.iter().map(|p| wide(p)).collect();
    table(&names, 16, |_, e, off, len| {
        put64(e, 0, off);
        e[8..10].copy_from_slice(&len.to_le_bytes());
    })
}

pub fn processes(list: &[Process]) -> Vec<u8> {
    let names: Vec<_> = list.iter().map(|p| wide(&p.path)).collect();
    table(&names, 32, |i, e, off, len| {
        put64(e, 0, list[i].pid as u64);
        put64(e, 8, list[i].parent as u64);
        put64(e, 16, off);
        e[24..26].copy_from_slice(&len.to_le_bytes());
    })
}

/// Zero means "not available" for any of the four.
pub fn addresses(tunnel4: [u8; 4], internet4: [u8; 4], tunnel6: [u8; 16], internet6: [u8; 16]) -> Vec<u8> {
    let mut b = Vec::with_capacity(40);
    b.extend_from_slice(&tunnel4);
    b.extend_from_slice(&internet4);
    b.extend_from_slice(&tunnel6);
    b.extend_from_slice(&internet6);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn matches_the_drivers_c_layout() {
        let paths = vec!["\\Device\\X\\app.exe".to_string(), "\\Device\\X\\β🦋.exe".to_string()];
        assert_eq!(hex(&configuration(&paths)), "0200000000000000740000000000000000000000000000002200000000000000220000000000000022000000000000005c004400650076006900630065005c0058005c006100700070002e006500780065005c004400650076006900630065005c0058005c00b2033ed88bdd2e00650078006500");
        let p = [Process { pid: 42, parent: 7, path: paths[0].clone() }];
        assert_eq!(hex(&processes(&p)), "010000000000000052000000000000002a000000000000000700000000000000000000000000000022000000000000005c004400650076006900630065005c0058005c006100700070002e00650078006500");
        let a = addresses([10, 9, 0, 2], [192, 0, 2, 11], "fd00::2".parse::<std::net::Ipv6Addr>().unwrap().octets(), "2001:db8::3".parse::<std::net::Ipv6Addr>().unwrap().octets());
        assert_eq!(hex(&a), "0a090002c000020bfd00000000000000000000000000000220010db8000000000000000000000003");
    }
}
