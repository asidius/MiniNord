//! The mascot's speech bubble, in the app's own look, drawn into a plain RGBA buffer so it can be
//! checked anywhere. `win::bubble` and `linux::bubble` put it on screen.
use crate::icon::Mood;
use std::sync::OnceLock;

pub const W: usize = 356;
pub const H: usize = 132;
const BODY_W: i32 = 340;
const BODY_H: i32 = 104;
const POP_MS: u64 = 240;
const TYPE_MS: u64 = 28;
// Her three faces, as cut from the sheet.
const HAPPY: &[u8] = include_bytes!("../assets/art/smile-disc.png");
const WORRIED: &[u8] = include_bytes!("../assets/art/teary-disc.png");
const SAD: &[u8] = include_bytes!("../assets/art/tears-disc.png");
const REGULAR: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf");
const SERIF: &[u8] = include_bytes!("../assets/fonts/PlayfairDisplay-Black.ttf");
const PANEL: [u8; 3] = [0x10, 0x10, 0x10];
const EDGE: [u8; 3] = [0x30, 0x30, 0x2e];
const DIM: [u8; 3] = [0x98, 0x95, 0x8e];
const INK: [u8; 3] = [0xe4, 0xe0, 0xd8];

/// What she might say. Each saying is up to four lines of 18 letters.
pub fn sayings(mood: Mood) -> &'static [&'static [&'static str]] {
    match mood {
        Mood::Off => &[
            &["Psst... I'm", "exposed out here.", "Connect me?"],
            &["Hey! Your IP is", "showing. How", "embarrassing!"],
            &["I feel so", "unprotected...", "Click me!"],
            &["Um... Everyone", "can see us.", "Hide me, please?"],
            &["No VPN? Bold.", "Very bold.", "I'm sweating."],
            &["Your ISP is", "taking notes.", "Just saying..."],
            &["Don't leave me", "out in the cold!", "Connect?"],
            &["One little click", "and we vanish.", "Pretty please?"],
        ],
        Mood::Retry => &[
            &["Can't get through.", "Still trying..."],
            &["Knock knock...", "Server? Hello?"],
            &["The server is", "ignoring me.", "Rude!"],
            &["Hang on, I'm", "trying another", "door!"],
            &["Almost... Almost..", "Nope. Again!"],
            &["I will not", "give up! Probably."],
        ],
        Mood::NoNet => &[
            &["I'm in, but", "nothing's getting", "through..."],
            &["The tubes are", "clogged! Send", "help..."],
            &["Hello, internet?", "Where did you go?"],
            &["Connected to...", "Absolutely", "nothing. Waaah!"],
            &["I swear it was", "here a second", "ago!"],
            &["My packets went", "out and never", "came home..."],
            &["It's not me,", "it's the server.", "Sniff..."],
            &["Try another", "server? I'll stop", "crying. Maybe."],
        ],
        Mood::Secured => &[
            &["All wrapped up.", "Nobody's peeking!"],
            &["Ninja mode: on.", "You never saw me."],
            &["Safe and snug!", "Go do your thing."],
            &["Poof! We're", "invisible now."],
            &["Your secrets are", "safe with me."],
            &["Encrypted and", "adorable. You're", "welcome!"],
            &["I've got your", "back. Have fun!"],
            &["Tunnel sealed.", "Tee hee!"],
        ],
        Mood::Busy | Mood::Checking => &[],
    }
}

/// A saying picked by `seed`, never the same one as `last`.
pub fn pick(mood: Mood, last: Option<usize>, seed: usize) -> usize {
    let n = sayings(mood).len();
    match last {
        Some(l) if n > 1 => (l + 1 + seed % (n - 1)) % n,
        _ => seed % n.max(1),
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

    /// A PNG fitted into a `size` square, averaged down so no line of a face is skipped.
    fn picture(&mut self, data: &[u8], x: i32, y: i32, size: i32, tint: [u8; 3]) {
        let Ok(mut reader) = png::Decoder::new(data).read_info() else { return };
        let mut raw = vec![0; reader.output_buffer_size()];
        let Ok(info) = reader.next_frame(&mut raw) else { return };
        if info.color_type != png::ColorType::Rgba {
            return;
        }
        let (side, out) = (info.width as usize, size as usize * self.k);
        for row in 0..out {
            for col in 0..out {
                let (x0, y0) = (col * side / out, row * side / out);
                let (x1, y1) = (((col + 1) * side / out).max(x0 + 1), ((row + 1) * side / out).max(y0 + 1));
                let mut sum = [0u32; 4];
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        let p = &raw[(sy * side + sx) * 4..][..4];
                        for n in 0..3 {
                            sum[n] += p[n] as u32 * p[3] as u32;
                        }
                        sum[3] += p[3] as u32;
                    }
                }
                if sum[3] > 0 {
                    let a = sum[3] / ((x1 - x0) * (y1 - y0)) as u32;
                    self.blend(x * self.k as i32 + col as i32, y * self.k as i32 + row as i32, tint, a);
                }
            }
        }
    }
}

fn font(data: &'static [u8], cell: &'static OnceLock<fontdue::Font>) -> &'static fontdue::Font {
    cell.get_or_init(|| fontdue::Font::from_bytes(data, Default::default()).expect("built-in font"))
}

/// What her bubble says when a newer build is out.
pub const UPDATE_WORDS: &[&str] = &["Ooh! New version!", "Click me and", "take a look?"];

/// Straight-alpha RGBA, `W` x `H` times `k`; alpha is only ever 0 or 255. `tail_x`
/// points at the tray icon; `below` puts the bubble under it, for a taskbar at the top.
pub fn render(mood: Mood, news: bool, saying: usize, t: u64, tail_x: i32, below: bool, k: usize) -> Vec<u8> {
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

    // Mascot: bobs gently, and shakes now and then when unprotected.
    let bob = [0, 0, 1, 1][(t / 260 % 4) as usize];
    let shake = if matches!(mood, Mood::Off | Mood::Retry) && t % 3000 > 2600 { [-2, 2][(t / 60 % 2) as usize] } else { 0 };
    let face = match mood {
        Mood::Off | Mood::Retry => WORRIED,
        Mood::NoNet => SAD,
        _ => HAPPY,
    };
    c.frame(bx + 10, by + 10, 84, 84);
    c.picture(face, bx + 12 + shake, by + 11 + bob, 80, DIM);

    // "Mini //NORD_", the state as a square at the far end, a rule below.
    let left_edge = bx + 108;
    c.text(serif, 20.0, left_edge, by + 26, "Mini", INK);
    for (n, ch) in "//NORD_".chars().enumerate() {
        c.text(bold, 9.0, left_edge + 48 + n as i32 * 8, by + 25, ch.encode_utf8(&mut [0; 4]), DIM);
    }
    if down {
        c.rect(bx + BODY_W - 108, by + 11, 96, 17, accent);
        c.text(bold, 10.0, bx + BODY_W - 99, by + 23, "NOT CONNECTED", [255, 255, 255]);
    } else {
        c.rect(bx + BODY_W - 20, by + 15, 7, 7, accent);
    }
    c.rect(left_edge, by + 34, BODY_W - 120, if down { 2 } else { 1 }, edge);
    for (n, w) in [2, 1, 3, 1, 1, 2, 1, 3, 2, 1].iter().enumerate() {
        c.rect(bx + BODY_W - 52 + n as i32 * 4, by + BODY_H - 18, *w, 8, EDGE);
    }

    // Words appear a letter at a time.
    let text = if news { UPDATE_WORDS } else { sayings(mood).get(saying).copied().unwrap_or_default() };
    let mut left = (t.saturating_sub(POP_MS) / TYPE_MS) as usize;
    for (n, line) in text.iter().enumerate() {
        let shown: String = line.chars().take(left).collect();
        c.text(plain, 13.0, left_edge, by + 51 + n as i32 * 15, &shown, INK);
        left = left.saturating_sub(line.len());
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
    fn every_saying_fits() {
        for saying in ALL.into_iter().flat_map(|m| sayings(m)) {
            assert!(saying.len() <= 4, "{saying:?}");
            for line in *saying {
                assert!(line.len() <= 18, "{line}");
            }
        }
    }

    #[test]
    fn never_says_the_same_thing_twice_running() {
        for mood in ALL {
            for seed in 0..50 {
                assert_ne!(pick(mood, Some(2), seed), 2);
                assert!(pick(mood, None, seed) < sayings(mood).len());
            }
        }
    }

    #[test]
    fn the_update_news_fits_and_looks_cheerful() {
        assert!(UPDATE_WORDS.len() <= 4 && UPDATE_WORDS.iter().all(|l| l.len() <= 18));
        assert_eq!(render(Mood::Off, true, 0, 5000, 290, false, 1), render(Mood::Secured, true, 0, 5000, 290, false, 1));
    }

    /// `BUBBLE_OUT=dir cargo test` saves a picture of each bubble.
    #[test]
    fn renders() {
        for mood in ALL {
            let data = render(mood, false, 0, 5000, 290, false, 2);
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
