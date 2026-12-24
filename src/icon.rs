//! The app's own tray icon, plus recolouring for a logo the user picks.
pub const BLUE: [u8; 3] = [0x46, 0x87, 0xff];
pub const GREY: [u8; 3] = [0x8b, 0x91, 0x9d];

/// The mascot, 16x16. Her hair and eyes turn grey when disconnected.
const SPRITE: [&[u8; 16]; 16] = [
    b".o............o.",
    b"oho..........oho",
    b"ohho........ohho",
    b"ohbhooooooooHbho",
    b"ohhhHHhhhhhhhhho",
    b"ohHHhhhhhhhhhhho",
    b"ohhhhhhshhhshhho",
    b"ohhshsssshssshho",
    b"ohhsssssssssshho",
    b"ohhssessssesshho",
    b"ohhsesesseseshho",
    b"ohhbbssmmssbbhho",
    b"ohhosssmmsssohho",
    b"ohho.osssso.ohho",
    b"ohho.okiiko.ohho",
    b".oo..okkkko..oo.",
];

fn colour(c: u8, connected: bool) -> Option<[u8; 3]> {
    let rgb: [u8; 3] = match c {
        b'o' => [12, 18, 38],
        b'h' => [70, 135, 255],
        b'H' => [150, 190, 255],
        b's' => [255, 226, 206],
        b'b' => [255, 143, 163],
        b'e' => [22, 40, 92],
        b'i' => [70, 135, 255],
        b'm' => [196, 82, 102],
        b'k' => [30, 44, 82],
        _ => return None,
    };
    if !connected && b"hHdie".contains(&c) {
        let l = ((rgb[0] as u32 * 30 + rgb[1] as u32 * 59 + rgb[2] as u32 * 11) / 100) as u8;
        return Some([l, l, l.saturating_add(6)]);
    }
    Some(rgb)
}

/// Straight-alpha RGBA, nearest-pixel scaled so the art stays crisp.
pub fn rgba(size: u32, connected: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let cell = SPRITE[(y * 16 / size) as usize][(x * 16 / size) as usize];
            match colour(cell, connected) {
                Some([r, g, b]) => out.extend_from_slice(&[r, g, b, 255]),
                None => out.extend_from_slice(&[0; 4]),
            }
        }
    }
    out
}

/// A logo the user picked: its shape (alpha) in blue or grey, scaled to `size`.
pub fn from_png(data: &[u8], size: u32, connected: bool) -> Option<Vec<u8>> {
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
    let color = if connected { BLUE } else { GREY };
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
        let out = super::from_png(&file, 4, true).unwrap();
        assert_eq!(&out[0..4], &[0x46, 0x87, 0xff, 0]); // padded row
        assert_eq!(&out[16..20], &[0x46, 0x87, 0xff, 255]);
    }
}
