//! What Mini's face is doing right now. Timing only; the window draws it.
//! Positions are in pixels of the 420 px story art, times in milliseconds.
use crate::{icon::Mood, story};

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Eyes {
    #[default]
    Art,
    Open,
    Half,
    Closed,
    Happy,
    Squeeze,
    Teary,
    Wink,
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Mouth {
    #[default]
    Art,
    Small,
    Smile,
    Pout,
    Wavy,
}

#[derive(PartialEq, Default, Debug)]
pub struct Face {
    pub eyes: Eyes,
    pub mouth: Mouth,
    pub blush: bool,
    pub sweat: bool,
    pub sparkles: bool,
    pub asleep: bool,
    pub bob: bool,
    pub look: (i32, i32),
    pub line: String,
}

/// How she answers one kind of touch.
#[derive(PartialEq)]
pub struct Reply {
    eyes: Eyes,
    mouth: Mouth,
    blush: bool,
    sweat: bool,
    sparkles: bool,
    lines: &'static [&'static str],
}

macro_rules! replies {
    ($($name:ident = $eyes:ident $mouth:ident [$($extra:ident)*] $lines:ident;)*) => {$(
        static $name: Reply = Reply {
            eyes: Eyes::$eyes,
            mouth: Mouth::$mouth,
            lines: story::$lines,
            ..replies!(@extra $($extra)*)
        };
    )*};
    (@extra $($flag:ident)*) => {{
        #[allow(unused_mut)]
        let mut r = Reply { eyes: Eyes::Art, mouth: Mouth::Art, blush: false, sweat: false, sparkles: false, lines: &[] };
        $(r.$flag = true;)*
        r
    }};
}

replies! {
    PAT = Happy Smile [blush] PATTED;
    EAR_RUB = Closed Wavy [blush] EAR_RUBS;
    CHIN_RUB = Closed Smile [blush sparkles] CHIN_RUBS;
    CHEEK_RUB = Half Wavy [blush] CHEEK_RUBS;
    COMFORT = Teary Smile [blush] COMFORTED;
    STARTLE = Squeeze Small [sweat] STARTLED;
    TAP_CROWN = Half Pout [] CROWN;
    TAP_EAR = Squeeze Small [sweat] EARS;
    TAP_RIBBON = Wink Smile [sparkles] RIBBONS;
    TAP_HAIR = Half Pout [] HAIR;
    TAP_EYE = Squeeze Wavy [sweat] EYES;
    TAP_NOSE = Squeeze Pout [] NOSE;
    TAP_CHEEK = Wink Pout [blush] CHEEKS;
    TAP_MOUTH = Open Wavy [blush] MOUTH;
    TAP_PAW = Happy Smile [blush] PAWS;
    TAP_STAR = Happy Small [sparkles] STAR;
    TAP_CABLE = Teary Wavy [sweat] CABLE;
    TAP_BODY = Wink Small [] BODY;
    CROSS = Squeeze Pout [sweat] ANNOYED;
    WOKEN = Happy Art [sparkles] SILENT;
}

/// Parts of her you can touch.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Zone {
    Crown,
    Ear,
    Ribbon,
    Hair,
    Eye,
    Nose,
    Cheek,
    Mouth,
    Chin,
    Paw,
    Star,
    Cable,
    Body,
}

/// Where the parts are in each pose, as (part, left, top, right, bottom).
/// Earlier rows win. Only the left of a pair is listed: she's symmetrical.
type Layout = &'static [(Zone, u16, u16, u16, u16)];

fn layout(pose: i32) -> Layout {
    use Zone::*;
    match pose {
        // Worried: hands at her cheeks.
        1 => &[
            (Ear, 58, 60, 122, 112), (Eye, 128, 172, 185, 210), (Nose, 196, 208, 222, 226),
            (Mouth, 178, 230, 242, 262), (Cheek, 136, 210, 180, 234), (Chin, 170, 262, 250, 282),
            (Paw, 98, 232, 160, 325), (Ribbon, 52, 108, 98, 150), (Crown, 108, 28, 312, 160),
            (Hair, 15, 110, 135, 350), (Body, 105, 275, 315, 420),
        ],
        // Sad: hands on the unplugged cable.
        2 => &[
            (Cable, 66, 258, 120, 305), (Ear, 58, 80, 122, 125), (Eye, 138, 178, 188, 204),
            (Nose, 196, 207, 222, 225), (Mouth, 178, 234, 242, 262), (Cheek, 140, 206, 182, 236),
            (Chin, 170, 262, 250, 282), (Paw, 98, 305, 158, 375), (Ribbon, 52, 108, 98, 150),
            (Crown, 108, 28, 312, 162), (Hair, 15, 120, 135, 350), (Body, 105, 282, 315, 420),
        ],
        // Transforming: the star in her hands.
        3 => &[
            (Ear, 105, 15, 158, 100), (Eye, 148, 176, 193, 198), (Nose, 198, 200, 220, 217),
            (Mouth, 192, 218, 228, 238), (Cheek, 148, 196, 186, 220), (Chin, 170, 238, 250, 268),
            (Star, 170, 295, 250, 365), (Paw, 132, 290, 176, 375), (Ribbon, 75, 85, 122, 135),
            (Crown, 118, 45, 302, 165), (Hair, 40, 110, 150, 270), (Body, 100, 268, 320, 420),
        ],
        // Secured: the guardian outfit.
        _ => &[
            (Ear, 105, 12, 158, 100), (Ribbon, 80, 85, 122, 165), (Eye, 144, 160, 195, 198),
            (Nose, 198, 193, 221, 210), (Mouth, 188, 211, 232, 240), (Cheek, 147, 195, 190, 222),
            (Chin, 170, 240, 250, 266), (Star, 150, 298, 270, 390), (Crown, 118, 45, 302, 160),
            (Hair, 40, 110, 145, 290), (Body, 85, 268, 335, 420),
        ],
    }
}

fn zone(pose: i32, x: f32, y: f32) -> Option<Zone> {
    let mirrored = 420.0 - x;
    let inside = |v: f32, a: u16, b: u16| v >= a as f32 && v < b as f32;
    layout(pose)
        .iter()
        // The cable is only on one side.
        .find(|(z, l, t, r, b)| (inside(x, *l, *r) || (*z != Zone::Cable && inside(mirrored, *l, *r))) && inside(y, *t, *b))
        .map(|row| row.0)
}

fn exposed(mood: Option<Mood>) -> bool {
    matches!(mood, Some(Mood::Off | Mood::Retry | Mood::NoNet))
}

const DOZE: u64 = 90_000;
const PER_LETTER: u64 = 22;
/// Time to read a line after it's typed, before petting can bring another.
const READING: u64 = 1500;
/// The dialogue box holds this many letters across.
const COLUMNS: usize = 46;

#[derive(Default)]
pub struct Mini {
    mood: Option<Mood>,
    line: String,
    line_at: u64,
    reaction: Option<(&'static Reply, u64, String, u64)>, // until, line, started
    pointer: Option<(f32, f32)>,
    touched: u64,
    pokes: Vec<u64>,
    stroke_x: f32,
    stroke_right: bool,
    turns: Vec<u64>,
    rubbing: Option<Zone>,
    blink_at: u64,
    seed: usize,
    said: Option<usize>,
}

/// Break at spaces up front, so words don't jump lines while being typed.
fn wrap(text: &str) -> String {
    let (mut out, mut width) = (String::new(), 0);
    for word in text.split_whitespace() {
        let len = word.chars().count();
        if width > 0 && width + 1 + len > COLUMNS {
            out.push('\n');
            width = 0;
        } else if width > 0 {
            out.push(' ');
            width += 1;
        }
        out.push_str(word);
        width += len;
    }
    out
}

impl Mini {
    pub fn new(seed: usize) -> Self {
        Mini { seed, ..Default::default() }
    }

    pub fn say(&mut self, now: u64, mood: Mood, line: &str) {
        let line = wrap(line);
        if self.mood != Some(mood) {
            let was = self.mood.replace(mood);
            self.reaction = None;
            self.touched = now;
            if mood == Mood::Secured && was.is_some() {
                self.reaction = Some((&WOKEN, now + 2000, String::new(), now));
            }
        }
        if self.line != line {
            self.line = line;
            self.line_at = now;
        }
    }

    fn react(&mut self, now: u64, reply: &'static Reply) {
        // Keep rubbing and she stays pleased, without starting a new sentence.
        if let Some((current, until, ..)) = &mut self.reaction {
            if *current == reply && self.rubbing.is_some() && *until > now {
                *until = (*until).max(now + 2500);
                return;
            }
        }
        let next = story::other(reply.lines.len(), self.said, self.seed.wrapping_add(now as usize));
        self.said = Some(next);
        let line = wrap(reply.lines[next]);
        // A long line stays up until it has been typed and read.
        let last = if *reply == CROSS { 3500 } else { 2600 };
        let last = last.max(line.chars().count() as u64 * PER_LETTER + READING);
        self.reaction = Some((reply, now + last, line, now));
    }

    fn speaking(&self, now: u64) -> bool {
        matches!(&self.reaction, Some((_, _, line, at)) if !line.is_empty() && now < at + line.chars().count() as u64 * PER_LETTER + READING)
    }

    fn annoyed(&self, now: u64) -> bool {
        matches!(&self.reaction, Some((r, until, ..)) if **r == CROSS && *until > now)
    }

    /// Moving the mouse over her: rubbing back and forth is petting.
    pub fn hover(&mut self, now: u64, pose: i32, x: f32, y: f32) {
        let asleep = self.mood == Some(Mood::Secured) && now.saturating_sub(self.touched) > DOZE + 2500;
        self.pointer = Some((x, y));
        self.touched = now;
        if asleep {
            self.react(now, &STARTLE);
            return;
        }
        let at = zone(pose, x, y);
        let reply = match at {
            Some(Zone::Crown) => &PAT,
            Some(Zone::Ear) => &EAR_RUB,
            Some(Zone::Chin) => &CHIN_RUB,
            Some(Zone::Cheek) => &CHEEK_RUB,
            _ => {
                self.turns.clear();
                self.rubbing = None;
                return;
            }
        };
        if (x - self.stroke_x).abs() > 8.0 {
            let right = x > self.stroke_x;
            if right != self.stroke_right {
                self.turns.push(now);
                self.stroke_right = right;
            }
            self.stroke_x = x;
        }
        self.turns.retain(|t| now - t < 1200);
        if self.turns.len() >= 3 && !self.annoyed(now) {
            // Let her finish: petting never cuts a sentence off. A click does.
            if !self.speaking(now) {
                let reply = if exposed(self.mood) { &COMFORT } else { reply };
                self.react(now, reply);
            }
            self.rubbing = at;
        }
    }

    pub fn leave(&mut self) {
        self.pointer = None;
        self.turns.clear();
        self.rubbing = None;
    }

    /// Returns true for a click beside her, which asks for a new line.
    pub fn click(&mut self, now: u64, pose: i32, x: f32, y: f32) -> bool {
        self.touched = now;
        let Some(at) = zone(pose, x, y) else {
            self.reaction = None;
            return true;
        };
        if self.annoyed(now) {
            return false;
        }
        self.rubbing = None;
        self.pokes.push(now);
        self.pokes.retain(|t| now - t < 3000);
        if self.pokes.len() >= 4 {
            self.pokes.clear();
            self.react(now, &CROSS);
            return false;
        }
        let reply = match at {
            Zone::Crown => &TAP_CROWN,
            Zone::Ear => &TAP_EAR,
            Zone::Ribbon => &TAP_RIBBON,
            Zone::Hair => &TAP_HAIR,
            Zone::Eye => &TAP_EYE,
            Zone::Nose => &TAP_NOSE,
            Zone::Cheek => &TAP_CHEEK,
            Zone::Mouth => &TAP_MOUTH,
            Zone::Chin => &TAP_BODY,
            Zone::Paw => &TAP_PAW,
            Zone::Star => &TAP_STAR,
            Zone::Cable => &TAP_CABLE,
            Zone::Body => &TAP_BODY,
        };
        self.react(now, reply);
        false
    }

    /// The dialogue box was clicked: drop any reaction so the new line shows.
    pub fn next(&mut self, now: u64) {
        self.touched = now;
        self.reaction = None;
    }

    pub fn frame(&mut self, now: u64) -> Face {
        if self.reaction.as_ref().is_some_and(|r| r.1 <= now) {
            // Back to the mood's line, already typed out.
            if self.reaction.take().is_some_and(|r| !r.2.is_empty()) {
                self.line_at = 0;
            }
        }
        let mood = self.mood.unwrap_or(Mood::Off);
        let (line, since) = match &self.reaction {
            Some((_, _, line, at)) if !line.is_empty() => (line.as_str(), *at),
            _ => (self.line.as_str(), self.line_at),
        };
        let letters = (now.saturating_sub(since) / PER_LETTER) as usize;
        let talking = letters < line.chars().count();
        let mut face = Face { line: line.chars().take(letters).collect(), bob: (now / 1600) % 2 == 1, ..Default::default() };

        if now >= self.blink_at + 140 {
            self.blink_at = now + 2500 + (now.wrapping_mul(2654435761) ^ self.seed as u64) % 3500;
        }
        let blinking = now >= self.blink_at;
        let happy_mood = matches!(mood, Mood::Secured | Mood::Checking);

        match self.reaction.as_ref().map(|r| r.0) {
            Some(r) => {
                (face.eyes, face.mouth) = (r.eyes, r.mouth);
                (face.blush, face.sweat, face.sparkles) = (r.blush, r.sweat, r.sparkles);
            }
            None if mood == Mood::Secured && now.saturating_sub(self.touched) > DOZE => {
                let drowsy = now - self.touched < DOZE + 2500;
                face.eyes = if drowsy { Eyes::Half } else { Eyes::Closed };
                face.mouth = Mouth::Smile;
                face.asleep = !drowsy;
                face.bob = (now / 2600) % 2 == 1;
                return face;
            }
            None => match (mood, self.pointer) {
                (Mood::Busy, _) => {}
                (_, Some((x, y))) if happy_mood => {
                    face.eyes = if blinking { Eyes::Closed } else { Eyes::Open };
                    let step = |d: f32, max: i32| ((d / 40.0).round() as i32).clamp(-max, max);
                    face.look = (step(x - 209.0, 2), step(y - 180.0, 1));
                }
                _ if happy_mood => face.eyes = if blinking { Eyes::Closed } else { Eyes::Art },
                // Worried or sad: she looks up at you, and peeks now and then.
                (_, Some(_)) => face.eyes = Eyes::Teary,
                (Mood::Off | Mood::Retry, None) if now % 7000 > 6000 => face.eyes = Eyes::Teary,
                (Mood::NoNet, None) if blinking => face.eyes = Eyes::Closed,
                _ => {}
            },
        }
        if talking {
            match (now / 130) % 3 {
                1 => face.mouth = Mouth::Small,
                2 if happy_mood => face.mouth = Mouth::Smile,
                _ => {}
            }
        }
        face
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secured() -> Mini {
        let mut m = Mini::new(1);
        m.say(0, Mood::Secured, "All safe.");
        m
    }

    #[test]
    fn types_the_line_and_moves_her_mouth() {
        let mut m = secured();
        assert_eq!(m.frame(3 * PER_LETTER).line, "All");
        assert!((0..9).any(|i| m.frame(i * 20).mouth != Mouth::Art));
        let done = m.frame(5000);
        assert_eq!((done.line.as_str(), done.mouth), ("All safe.", Mouth::Art));
    }

    fn rub(m: &mut Mini, from: u64, y: f32) {
        for (i, x) in [185.0, 235.0, 185.0, 235.0, 185.0, 235.0].into_iter().enumerate() {
            m.hover(from + i as u64 * 100, 0, x, y);
        }
    }

    #[test]
    fn moving_over_her_head_pats_and_under_her_chin_purrs() {
        let mut m = secured();
        rub(&mut m, 5000, 80.0);
        let f = m.frame(5600);
        assert!(f.blush && f.eyes == Eyes::Happy);
        m.leave();
        rub(&mut m, 20000, 250.0);
        let f = m.frame(20600);
        assert!(f.sparkles && f.eyes == Eyes::Closed);
    }

    #[test]
    fn petting_lets_her_finish_talking() {
        let mut m = secured();
        rub(&mut m, 5000, 80.0);
        // Off her and back, then under the chin, while the pat line is typing.
        m.leave();
        rub(&mut m, 5600, 80.0);
        m.leave();
        rub(&mut m, 6200, 250.0);
        let f = m.frame(6800);
        assert!(f.eyes == Eyes::Happy && !f.sparkles, "still the pat");
        rub(&mut m, 20000, 250.0);
        assert!(m.frame(20600).sparkles);
    }

    #[test]
    fn passing_over_her_once_does_nothing() {
        let mut m = secured();
        for i in 0..10 {
            m.hover(5000 + i * 50, 0, 100.0 + i as f32 * 25.0, 80.0);
        }
        assert!(!m.frame(5600).blush);
    }

    #[test]
    fn each_part_answers_a_click_and_the_background_gives_a_new_line() {
        let mut m = secured();
        for (i, (x, y)) in [(130.0, 40.0), (100.0, 120.0), (209.0, 201.0), (209.0, 330.0)].into_iter().enumerate() {
            let at = 10000 * (i as u64 + 1);
            assert!(!m.click(at, 0, x, y));
            assert!(!m.frame(at + 3000).line.is_empty());
        }
        assert_eq!(zone(0, 130.0, 40.0), Some(Zone::Ear));
        assert_eq!(zone(0, 290.0, 40.0), Some(Zone::Ear));
        assert_eq!(zone(2, 90.0, 280.0), Some(Zone::Cable));
        assert!(m.click(90000, 0, 15.0, 20.0));
    }

    #[test]
    fn too_much_poking_annoys_her() {
        let mut m = secured();
        for i in 0..4 {
            m.click(5000 + i * 200, 0, 209.0, 201.0);
        }
        let f = m.frame(5700);
        assert!(f.sweat && f.eyes == Eyes::Squeeze);
        rub(&mut m, 5800, 80.0);
        assert!(!m.frame(6400).blush, "no pats while cross");
    }

    #[test]
    fn petting_comforts_her_while_exposed() {
        let mut m = Mini::new(1);
        m.say(0, Mood::Off, "x");
        rub(&mut m, 5000, 80.0);
        assert_eq!(m.frame(5600).eyes, Eyes::Teary);
    }

    #[test]
    fn dozes_when_left_alone_and_startles_when_touched() {
        let mut m = secured();
        assert!(!m.frame(DOZE).asleep);
        assert!(m.frame(DOZE + 3000).asleep);
        m.hover(DOZE + 4000, 0, 200.0, 300.0);
        let f = m.frame(DOZE + 4100);
        assert!(!f.asleep && f.sweat);
    }

    #[test]
    fn connecting_sparkles_and_eyes_follow() {
        let mut m = Mini::new(1);
        m.say(0, Mood::Off, "x");
        m.say(1000, Mood::Secured, "y");
        assert!(m.frame(1100).sparkles);
        m.hover(4000, 0, 400.0, 400.0);
        assert_eq!(m.frame(4001).look, (2, 1));
    }

    #[test]
    fn every_line_wraps_into_three_rows() {
        for l in story::all() {
            let w = wrap(l);
            assert!(w.lines().count() <= 3 && w.lines().all(|r| r.len() <= COLUMNS), "{l}");
        }
    }
}
