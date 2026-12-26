//! The app's own tray icon, plus recolouring for a logo the user picks.
use std::sync::atomic::{AtomicU8, Ordering};

/// The look of her, the window, the tray and the bubbles.
pub const NORD: u8 = 0;
pub const VINYL: u8 = 1;
pub const GRUVBOX: u8 = 2;
static STYLE: AtomicU8 = AtomicU8::new(NORD);

pub fn style() -> u8 {
    STYLE.load(Ordering::Relaxed)
}

pub fn set_style(style: u8) {
    STYLE.store(style, Ordering::Relaxed);
}

/// Connected, grey and off again, in Vinyl's warmer tones.
const AMBER: [u8; 3] = [0xd9, 0x9b, 0x52];
const ASH: [u8; 3] = [0x9a, 0x94, 0x8a];
const RUST: [u8; 3] = [0xcf, 0x5a, 0x4c];

// And in Gruvbox's.
const GB_GREEN: [u8; 3] = [0xb8, 0xbb, 0x26];
const GB_GREY: [u8; 3] = [0x92, 0x83, 0x74];
const GB_RED: [u8; 3] = [0xfb, 0x49, 0x34];

pub const BLUE: [u8; 3] = [0x46, 0x87, 0xff];
pub const GREY: [u8; 3] = [0x8b, 0x91, 0x9d];
pub const RED: [u8; 3] = [0xff, 0x4e, 0x60];

/// How protected we are, which drives the tray icon and the speech bubble.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    /// Not connected.
    Off,
    /// The connection failed or dropped and is being retried.
    Retry,
    /// Connecting: nothing to say yet.
    Busy,
    /// Connected, internet not confirmed yet.
    Checking,
    /// Connected, but nothing gets through.
    NoNet,
    Secured,
}

impl Mood {
    pub fn colour(self) -> [u8; 3] {
        let [off, grey, on] = match style() {
            VINYL => [RUST, ASH, AMBER],
            GRUVBOX => [GB_RED, GB_GREY, GB_GREEN],
            _ => [RED, GREY, BLUE],
        };
        match self {
            Mood::Off | Mood::Retry | Mood::Busy => off,
            Mood::NoNet | Mood::Checking => grey,
            Mood::Secured => on,
        }
    }
}

/// The mascot, 16x16. Her blue turns grey when disconnected.
const SPRITE: [&[u8; 16]; 16] = [
    b".oo..........oo.",
    b"onpo........opno",
    b"onppooooooooppno",
    b"onnpnnnnnnnnpnno",
    b"onnnnBnnnnBnnnno",
    b"onnBBnBBnBBnBnno",
    b"onBnnnnnnnnnnBno",
    b"onnnsnnsnnssnnno",
    b"onnsssssseessnno",
    b"onnseessseissnno",
    b"onnbbssmmssbbnno",
    b"onnsssmppmsssnno",
    b"onnnossssssonnno",
    b"onnowonnnnowonno",
    b"ono.wwonnoww.ono",
    b".o..wwwnnwww..o.",
];

fn colour(c: u8, mood: Mood) -> Option<[u8; 3]> {
    if b"oBi".contains(&c) {
        return Some(mood.colour());
    }
    if style() == GRUVBOX {
        // Black hair, cream skin.
        match c {
            b'n' => return Some([40, 40, 40]),
            b's' => return Some([235, 219, 178]),
            b'e' => return Some([29, 32, 33]),
            _ => {}
        }
    }
    if style() == VINYL {
        // Dark brown hair, tan skin, autumn eyes.
        match c {
            b'n' => return Some([58, 34, 22]),
            b's' => return Some([213, 156, 108]),
            b'e' => return Some([74, 34, 10]),
            _ => {}
        }
    }
    Some(match c {
        b'n' => [30, 42, 74],
        b's' => [235, 242, 254],
        b'p' => [247, 184, 190],
        b'e' => [14, 24, 56],
        b'b' => [255, 170, 180],
        b'm' => [194, 94, 110],
        b'w' => [255, 255, 255],
        _ => return None,
    })
}

/// Straight-alpha RGBA, nearest-pixel scaled so the art stays crisp.
pub fn rgba(size: u32, mood: Mood) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let cell = SPRITE[(y * 16 / size) as usize][(x * 16 / size) as usize];
            match colour(cell, mood) {
                Some([r, g, b]) => out.extend_from_slice(&[r, g, b, 255]),
                None => out.extend_from_slice(&[0; 4]),
            }
        }
    }
    out
}

/// A logo the user picked: its shape (alpha) in the mood's colour, scaled to `size`.
pub fn from_png(data: &[u8], size: u32, mood: Mood) -> Option<Vec<u8>> {
    let mut d = png::Decoder::new(data);
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = d.read_info().ok()?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let ch = info.color_type.samples();
    let color = mood.colour();
    let side = w.max(h) as u64;
    let n = size as u64;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            // Area average over the source square, keeping the aspect ratio.
            let span = |i: u64, len: u32| {
                let pad = (side - len as u64) / 2;
                let a = i * side / n;
                let b = ((i + 1) * side / n).max(a + 1);
                (a.saturating_sub(pad).min(len as u64), b.saturating_sub(pad).min(len as u64), b - a)
            };
            let (x0, x1, sw) = span(x, w);
            let (y0, y1, sh) = span(y, h);
            let mut sum = 0u64;
            for py in y0..y1 {
                for px in x0..x1 {
                    sum += buf[(py * w as u64 + px) as usize * ch + ch - 1] as u64;
                }
            }
            out.extend_from_slice(&[color[0], color[1], color[2], (sum / (sw * sh)) as u8]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn tints_and_scales_a_custom_logo() {
        let mut file = Vec::new();
        let mut e = png::Encoder::new(&mut file, 4, 2);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&[255; 32]).unwrap();
        let out = super::from_png(&file, 4, super::Mood::Secured).unwrap();
        assert_eq!(&out[0..4], &[0x46, 0x87, 0xff, 0]); // padded row
        assert_eq!(&out[16..20], &[0x46, 0x87, 0xff, 255]);
    }
}
