//! The app's own tray icon, plus recolouring for a logo the user picks.
/// Paper: the colour of "all is well".
pub const TEAL: [u8; 3] = [0xe4, 0xe0, 0xd8];
pub const GREY: [u8; 3] = [0x96, 0x96, 0x96];
pub const RED: [u8; 3] = [0xd9, 0x45, 0x2f];
/// Her lines, on top of the state colour.
const INK: [u8; 3] = [0x18, 0x18, 0x18];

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
        match self {
            Mood::Off | Mood::Retry | Mood::Busy => RED,
            Mood::NoNet | Mood::Checking => GREY,
            Mood::Secured => TEAL,
        }
    }
}

/// The logo, 64 x 64, coverage only. Made by tools/mini_art.py.
const FACE: &[u8] = include_bytes!("../assets/tray.alpha");

/// Straight-alpha RGBA: the logo on a rounded tile in the state's colour.
pub fn rgba(size: u32, mood: Mood) -> Vec<u8> {
    let colour = mood.colour();
    let n = size as usize;
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            // Averaged over the source pixels this one covers, so no line is skipped.
            let (x0, y0) = (x * 64 / n, y * 64 / n);
            let (x1, y1) = (((x + 1) * 64 / n).clamp(x0 + 1, 64), ((y + 1) * 64 / n).clamp(y0 + 1, 64));
            let sum: usize = (y0..y1).flat_map(|v| (x0..x1).map(move |u| FACE[v * 64 + u] as usize)).sum();
            let ink = (sum / ((x1 - x0) * (y1 - y0))) as u32;
            let (dx, dy) = (x as f32 + 0.5 - n as f32 / 2.0, y as f32 + 0.5 - n as f32 / 2.0);
            // Distance past the straight sides, into a corner.
            let round = n as f32 * 0.18;
            let flat = n as f32 / 2.0 - round;
            let (cx, cy) = ((dx.abs() - flat).max(0.0), (dy.abs() - flat).max(0.0));
            let edge = (round - (cx * cx + cy * cy).sqrt() + 0.5).clamp(0.0, 1.0);
            let mix = |i: usize| ((colour[i] as u32 * (255 - ink) + INK[i] as u32 * ink) / 255) as u8;
            out.extend_from_slice(&[mix(0), mix(1), mix(2), (edge * 255.0) as u8]);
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
        assert_eq!(&out[0..4], &[0xe4, 0xe0, 0xd8, 0]); // padded row
        assert_eq!(&out[16..20], &[0xe4, 0xe0, 0xd8, 255]);
    }
}
