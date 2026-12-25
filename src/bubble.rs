//! The mascot's pixel speech bubble, drawn into a plain RGBA buffer so it can be
//! checked anywhere. `win::bubble` puts it on screen.
use crate::icon::Mood;

pub const W: usize = 356;
pub const H: usize = 132;
const BODY_W: i32 = 340;
const BODY_H: i32 = 104;
const POP_MS: u64 = 240;
const TYPE_MS: u64 = 28;
const HAPPY: &[u8] = include_bytes!("../assets/mascot.rgba");
// Rasterised from assets/faces/*.svg by tools/faces.py.
const WORRIED: &[u8] = include_bytes!("../assets/mascot_worried.rgba");
const SAD: &[u8] = include_bytes!("../assets/mascot_sad.rgba");
/// Tears stay blue even on the grey face.
const TEAR: [u8; 3] = [108, 190, 255];

const BG: [u8; 3] = [11, 15, 26];
const TEXT: [u8; 3] = [232, 238, 252];

/// What she says, one entry per line.
pub fn lines(mood: Mood) -> &'static [&'static str] {
    match mood {
        Mood::Off => &["PSST... I'M", "EXPOSED OUT HERE.", "CONNECT ME?"],
        Mood::Retry => &["CAN'T GET THROUGH.", "STILL TRYING..."],
        Mood::NoNet => &["I'M IN, BUT", "NOTHING'S GETTING", "THROUGH..."],
        Mood::Secured => &["ALL WRAPPED UP.", "NOBODY'S PEEKING!"],
        Mood::Busy | Mood::Checking => &[],
    }
}

/// 5x7 capitals, one row per byte, high bit of five on the left.
fn glyph(c: char) -> Option<[u8; 7]> {
    Some(match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 25, 21, 19, 19, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 12, 4, 8],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '\'' => [4, 4, 8, 0, 0, 0, 0],
        ' ' => [0; 7],
        _ => return None,
    })
}

struct Canvas(Vec<u8>);

impl Canvas {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for py in y.max(0)..(y + h).min(H as i32) {
            for px in x.max(0)..(x + w).min(W as i32) {
                let i = (py as usize * W + px as usize) * 4;
                self.0[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    }

    /// A box with stepped, pixel-rounded corners.
    fn rounded(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        self.rect(x + 8, y, w - 16, h, c);
        self.rect(x + 4, y + 4, w - 8, h - 8, c);
        self.rect(x, y + 8, w, h - 16, c);
    }
}

/// Straight-alpha RGBA, `W` x `H`. `tail_x` points at the tray icon; `below`
/// puts the bubble under it, for a taskbar at the top.
pub fn render(mood: Mood, t: u64, tail_x: i32, below: bool) -> Vec<u8> {
    let mut c = Canvas(vec![0; W * H * 4]);
    let accent = mood.colour();
    let (bx, by) = (8, if below { 20 } else { 8 });
    let tail_x = tail_x.clamp(bx + 24, bx + BODY_W - 24);

    c.rounded(bx, by, BODY_W, BODY_H, accent);
    c.rounded(bx + 4, by + 4, BODY_W - 8, BODY_H - 8, BG);
    for step in 0..3 {
        let half = 12 - step * 4;
        let y = if below { by - 4 - step * 4 } else { by + BODY_H + step * 4 };
        c.rect(tail_x - half - 4, y, half * 2 + 8, 4, accent);
        let inner = if below { y + 4 } else { y - 4 };
        c.rect(tail_x - half, inner, half * 2, 4, BG);
    }

    // Mascot: bobs gently, and shakes now and then when unprotected.
    let bob = [0, 0, 2, 2][(t / 260 % 4) as usize];
    let shake = if matches!(mood, Mood::Off | Mood::Retry) && t % 3000 > 2600 { [-2, 2][(t / 60 % 2) as usize] } else { 0 };
    let (mx, my) = (bx + 14 + shake, by + 11 + bob);
    let face = match mood {
        Mood::Off | Mood::Retry => WORRIED,
        Mood::NoNet => SAD,
        _ => HAPPY,
    };
    for (i, p) in face.chunks_exact(4).enumerate() {
        if p[3] > 127 {
            let mut rgb = [p[0], p[1], p[2]];
            if mood == Mood::NoNet && rgb != TEAR {
                rgb = [((p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10) as u8; 3];
            }
            c.rect(mx + (i % 80) as i32, my + (i / 80) as i32, 1, 1, rgb);
        }
    }

    // Words appear a letter at a time.
    let text = lines(mood);
    let mut left = (t.saturating_sub(POP_MS) / TYPE_MS) as usize;
    let top = by + (BODY_H - (text.len() as i32 * 22 - 8)) / 2;
    for (n, line) in text.iter().enumerate() {
        for (k, g) in line.chars().take(left).filter_map(glyph).enumerate() {
            for (row, bits) in g.iter().enumerate() {
                for col in 0..5 {
                    if bits & (16 >> col) != 0 {
                        c.rect(bx + 108 + k as i32 * 12 + col * 2, top + n as i32 * 22 + row as i32 * 2, 2, 2, TEXT);
                    }
                }
            }
        }
        left = left.saturating_sub(line.len());
    }

    let (right, low) = (bx + BODY_W - 26, by + BODY_H - 20);
    match mood {
        // Blinking "!".
        Mood::Off | Mood::Retry if t / 450 % 2 == 0 => {
            c.rect(right + 6, by + 12, 4, 12, accent);
            c.rect(right + 6, by + 28, 4, 4, accent);
        }
        // Waiting dots.
        Mood::NoNet => {
            for d in 0..3 {
                let lift = if t / 300 % 3 == d as u64 { 4 } else { 0 };
                c.rect(right - 18 + d * 10, low - lift, 6, 6, accent);
            }
        }
        // Twinkles.
        Mood::Secured => {
            for (n, (x, y)) in [(right + 4, by + 16), (right - 14, low), (mx + 76, by + 12)].into_iter().enumerate() {
                let r = [2, 4, 6, 4][((t / 200 + n as u64) % 4) as usize];
                c.rect(x - r, y, r * 2 + 2, 2, TEXT);
                c.rect(x, y - r, 2, r * 2 + 2, TEXT);
            }
        }
        _ => {}
    }

    // Pop out of the tail tip.
    if t >= POP_MS {
        return c.0;
    }
    let scale = [0.55, 0.85, 1.04, 1.02][(t * 4 / POP_MS) as usize];
    let (ax, ay) = (tail_x as f32, if below { (by - 12) as f32 } else { (by + BODY_H + 12) as f32 });
    let mut out = vec![0; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let (sx, sy) = ((ax + (x as f32 - ax) / scale).floor(), (ay + (y as f32 - ay) / scale).floor());
            if sx >= 0.0 && sy >= 0.0 && (sx as usize) < W && (sy as usize) < H {
                let (d, s) = ((y * W + x) * 4, (sy as usize * W + sx as usize) * 4);
                out[d..d + 4].copy_from_slice(&c.0[s..s + 4]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Mood; 4] = [Mood::Off, Mood::Retry, Mood::NoNet, Mood::Secured];

    #[test]
    fn every_saying_has_glyphs_and_fits() {
        for line in ALL.into_iter().flat_map(|m| lines(m)) {
            assert!(line.chars().all(|c| glyph(c).is_some()), "{line}");
            assert!(108 + line.len() as i32 * 12 <= BODY_W - 6, "{line}");
        }
    }

    /// `BUBBLE_OUT=dir cargo test` saves a picture of each bubble.
    #[test]
    fn renders() {
        for mood in ALL {
            let data = render(mood, 5000, 290, false);
            assert_eq!(data.len(), W * H * 4);
            if let Ok(dir) = std::env::var("BUBBLE_OUT") {
                let file = std::fs::File::create(format!("{dir}/{mood:?}.png")).unwrap();
                let mut e = png::Encoder::new(file, W as u32, H as u32);
                e.set_color(png::ColorType::Rgba);
                e.write_header().unwrap().write_image_data(&data).unwrap();
            }
        }
    }
}
