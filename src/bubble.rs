//! The pop-up by the tray icon, in the app's own look, drawn into a plain RGBA buffer so it can be
//! checked anywhere. `win::bubble` and `linux::bubble` put it on screen.
use crate::icon::Mood;
use std::sync::OnceLock;

pub const W: usize = 280;
pub const H: usize = 110;
const BODY_W: i32 = 264;
const BODY_H: i32 = 82;
const POP_MS: u64 = 240;
const REGULAR: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf");
const SERIF: &[u8] = include_bytes!("../assets/fonts/PlayfairDisplay-Black.ttf");
const PANEL: [u8; 3] = [0x10, 0x10, 0x10];
const EDGE: [u8; 3] = [0x30, 0x30, 0x2e];
const DIM: [u8; 3] = [0x98, 0x95, 0x8e];
const INK: [u8; 3] = [0xe4, 0xe0, 0xd8];

/// What it says: one or two lines of up to 25 letters.
pub fn words(mood: Mood, news: bool) -> &'static [&'static str] {
    match mood {
        _ if news => &["A new version is ready.", "Click to update."],
        Mood::Off => &["Your IP is visible.", "Click to connect."],
        Mood::Retry => &["Connection dropped.", "Trying again..."],
        Mood::NoNet => &["Nothing gets through.", "Try another server."],
        Mood::Secured => &["Your traffic is private."],
        Mood::Busy | Mood::Checking => &[],
    }
}

/// A picture `k` times the bubble's logical size.
struct Canvas {
    px: Vec<u8>,
    k: usize,
}

impl Canvas {
    fn new(k: usize) -> Canvas {
        Canvas { px: vec![0; W * H * 4 * k * k], k }
    }

    /// Lays `c` over a screen pixel; `a` is how much of it.
    fn blend(&mut self, x: i32, y: i32, c: [u8; 3], a: u32) {
        let (w, h) = ((W * self.k) as i32, (H * self.k) as i32);
        if x < 0 || y < 0 || x >= w || y >= h || a == 0 {
            return;
        }
        let i = (y * w + x) as usize * 4;
        for n in 0..3 {
            self.px[i + n] = ((c[n] as u32 * a + self.px[i + n] as u32 * (255 - a)) / 255) as u8;
        }
        self.px[i + 3] = 255;
    }

    /// A rectangle in logical pixels.
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        let k = self.k as i32;
        for py in y * k..(y + h) * k {
            for px in x * k..(x + w) * k {
                self.blend(px, py, c, 255);
            }
        }
    }

    /// Printed grain over a rectangle: each logical pixel a shade lighter or not.
    fn grain(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let k = self.k as i32;
        for py in y * k..(y + h) * k {
            for px in x * k..(x + w) * k {
                let mut n = ((px / k - x) as u32).wrapping_mul(0x9e37_79b1) ^ ((py / k - y) as u32).wrapping_mul(0x85eb_ca77);
                n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
                self.blend(px, py, INK, (n >> 24) % 11);
            }
        }
    }

    /// The app's framed box: a hairline with a tick in two corners.
    fn frame(&mut self, x: i32, y: i32, w: i32, h: i32) {
        for (rx, ry, rw, rh) in [(x, y, w, 1), (x, y + h - 1, w, 1), (x, y, 1, h), (x + w - 1, y, 1, h)] {
            self.rect(rx, ry, rw, rh, EDGE);
        }
        for (rx, ry, rw, rh) in [(x, y, 7, 1), (x, y, 1, 7), (x + w - 7, y + h - 1, 7, 1), (x + w - 1, y + h - 7, 1, 7)] {
            self.rect(rx, ry, rw, rh, DIM);
        }
    }

    /// Writes `text` with its baseline at `y`.
    fn text(&mut self, font: &fontdue::Font, size: f32, x: i32, y: i32, text: &str, c: [u8; 3]) {
        let k = self.k as f32;
        let mut pen = x as f32 * k;
        for ch in text.chars() {
            let (m, cover) = font.rasterize(ch, size * k);
            let (left, top) = (pen.round() as i32 + m.xmin, y * self.k as i32 - m.height as i32 - m.ymin);
            for (i, a) in cover.iter().enumerate() {
                self.blend(left + (i % m.width.max(1)) as i32, top + (i / m.width.max(1)) as i32, c, *a as u32);
            }
            pen += m.advance_width;
        }
    }
}

fn font(data: &'static [u8], cell: &'static OnceLock<fontdue::Font>) -> &'static fontdue::Font {
    cell.get_or_init(|| fontdue::Font::from_bytes(data, Default::default()).expect("built-in font"))
}

/// Straight-alpha RGBA, `W` x `H` times `k`; alpha is only ever 0 or 255. `tail_x`
/// points at the tray icon; `below` puts the bubble under it, for a taskbar at the top.
pub fn render(mood: Mood, news: bool, t: u64, tail_x: i32, below: bool, k: usize) -> Vec<u8> {
    static FACE: OnceLock<fontdue::Font> = OnceLock::new();
    static HEAVY: OnceLock<fontdue::Font> = OnceLock::new();
    static TITLE: OnceLock<fontdue::Font> = OnceLock::new();
    let (plain, bold, serif) = (font(REGULAR, &FACE), font(BOLD, &HEAVY), font(SERIF, &TITLE));
    // The news is cheerful, however things are going.
    let mood = if news { Mood::Secured } else { mood };
    let mut c = Canvas::new(k.max(1));
    let accent = mood.colour();
    let bx = 8;
    // It slides the last few pixels into place.
    let slide = (POP_MS.saturating_sub(t) * 8 / POP_MS) as i32;
    let by = if below { 16 + slide } else { 12 - slide };
    let tail_x = tail_x.clamp(bx + 24, bx + BODY_W - 24);

    // A printed card, framed as the app's title plate is.
    c.rect(bx, by, BODY_W, BODY_H, PANEL);
    c.grain(bx, by, BODY_W, BODY_H);
    c.frame(bx, by, BODY_W, BODY_H);
    // Not connected is said in red, loudly enough to catch from across the room.
    let down = matches!(mood, Mood::Off | Mood::Retry);
    let edge = if down { accent } else { EDGE };
    if down {
        for (x, y, w, h) in [(bx, by, BODY_W, 2), (bx, by + BODY_H - 2, BODY_W, 2), (bx, by, 2, BODY_H), (bx + BODY_W - 2, by, 2, BODY_H)] {
            c.rect(x, y, w, h, accent);
        }
    }
    for step in 0..8 {
        let half = 8 - step;
        let y = if below { by - step } else { by + BODY_H - 1 + step };
        c.rect(tail_x - half, y, half * 2, 1, edge);
        c.rect(tail_x - half + 1, y, half * 2 - 2, 1, PANEL);
    }

    // "Mini //NORD_", the state as a square at the far end, a rule below.
    let left_edge = bx + 14;
    c.text(serif, 20.0, left_edge, by + 26, "Mini", INK);
    for (n, ch) in "//NORD_".chars().enumerate() {
        c.text(bold, 9.0, left_edge + 48 + n as i32 * 8, by + 25, ch.encode_utf8(&mut [0; 4]), DIM);
    }
    if down {
        c.rect(bx + BODY_W - 110, by + 11, 96, 17, accent);
        c.text(bold, 10.0, bx + BODY_W - 101, by + 23, "NOT CONNECTED", [255, 255, 255]);
    } else {
        c.rect(bx + BODY_W - 21, by + 15, 7, 7, accent);
    }
    c.rect(left_edge, by + 34, BODY_W - 28, if down { 2 } else { 1 }, edge);
    for (n, w) in [2, 1, 3, 1, 1, 2, 1, 3, 2, 1].iter().enumerate() {
        c.rect(bx + BODY_W - 52 + n as i32 * 4, by + BODY_H - 18, *w, 8, EDGE);
    }

    for (n, line) in words(mood, news).iter().enumerate() {
        c.text(plain, 13.0, left_edge, by + 53 + n as i32 * 15, line, INK);
    }

    // Waiting dots while nothing gets through.
    if mood == Mood::NoNet {
        for d in 0..3 {
            let lift = if t / 300 % 3 == d as u64 { 3 } else { 0 };
            c.rect(bx + BODY_W - 56 + d * 10, by + 17 - lift, 4, 4, accent);
        }
    }
    c.px
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Mood; 4] = [Mood::Off, Mood::Retry, Mood::NoNet, Mood::Secured];

    #[test]
    fn the_words_fit() {
        for (mood, news) in ALL.map(|m| (m, false)).into_iter().chain([(Mood::Off, true)]) {
            let lines = words(mood, news);
            assert!((1..=2).contains(&lines.len()) && lines.iter().all(|l| l.len() <= 25), "{lines:?}");
        }
    }

    #[test]
    fn the_update_news_looks_the_same_in_any_state() {
        assert_eq!(render(Mood::Off, true, 5000, 200, false, 1), render(Mood::Secured, true, 5000, 200, false, 1));
    }

    /// `BUBBLE_OUT=dir cargo test` saves a picture of each bubble.
    #[test]
    fn renders() {
        for mood in ALL {
            let data = render(mood, false, 5000, 200, false, 2);
            assert_eq!(data.len(), W * H * 16);
            if let Ok(dir) = std::env::var("BUBBLE_OUT") {
                let file = std::fs::File::create(format!("{dir}/{mood:?}.png")).unwrap();
                let mut e = png::Encoder::new(file, 2 * W as u32, 2 * H as u32);
                e.set_color(png::ColorType::Rgba);
                e.write_header().unwrap().write_image_data(&data).unwrap();
            }
        }
    }
}
