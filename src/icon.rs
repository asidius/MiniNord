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
