//! The app's own tray icon: a shield, Nord blue when connected, grey when not.
pub const BLUE: [u8; 3] = [0x46, 0x87, 0xff];
pub const GREY: [u8; 3] = [0x8b, 0x91, 0x9d];

fn inside(x: f32, y: f32) -> bool {
    // Unit square: flat-topped shield that narrows to a point.
    if !(0.08..=0.96).contains(&y) {
        return false;
    }
    let half = if y < 0.5 { 0.40 } else { 0.40 * (1.0 - ((y - 0.5) / 0.46).powi(2)).max(0.0).sqrt() };
    (x - 0.5).abs() <= half
}

fn tick(x: f32, y: f32) -> bool {
    let seg = |ax: f32, ay: f32, bx: f32, by: f32| {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (x - ax - t * dx).hypot(y - ay - t * dy) < 0.065
    };
    seg(0.33, 0.47, 0.45, 0.59) || seg(0.45, 0.59, 0.68, 0.35)
}

/// Straight-alpha RGBA, 4x4 supersampled.
pub fn rgba(size: u32, connected: bool) -> Vec<u8> {
    let color = if connected { BLUE } else { GREY };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut a, mut w) = (0u32, 0u32);
            for i in 0..16 {
                let x = (px as f32 + (i % 4) as f32 / 4.0 + 0.125) / size as f32;
                let y = (py as f32 + (i / 4) as f32 / 4.0 + 0.125) / size as f32;
                if inside(x, y) {
                    a += 1;
                    w += tick(x, y) as u32;
                }
            }
            let mix = |c: u8| if a == 0 { c } else { ((c as u32 * (a - w) + 255 * w) / a) as u8 };
            out.extend_from_slice(&[mix(color[0]), mix(color[1]), mix(color[2]), (a * 255 / 16) as u8]);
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
