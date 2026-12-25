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
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Mouth {
    #[default]
    Art,
    Small,
    Smile,
    Pout,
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

#[derive(Clone, Copy, PartialEq)]
enum Reaction {
    Pat,
    Annoyed,
    Woken,
}

const DOZE: u64 = 90_000;
const PER_LETTER: u64 = 22;
/// The dialogue box holds this many letters across.
const COLUMNS: usize = 46;

#[derive(Default)]
pub struct Mini {
    mood: Option<Mood>,
    line: String,
    line_at: u64,
    reaction: Option<(Reaction, u64, String, u64)>, // until, line, started
    pointer: Option<(f32, f32)>,
    touched: u64,
    pokes: Vec<u64>,
    stroke_x: f32,
    stroke_right: bool,
    turns: Vec<u64>,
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

/// The top of the head, ears included.
fn on_head(x: f32, y: f32) -> bool {
    (80.0..340.0).contains(&x) && (0.0..160.0).contains(&y)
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
                self.reaction = Some((Reaction::Woken, now + 2000, String::new(), now));
            }
        }
        if self.line != line {
            self.line = line;
            self.line_at = now;
        }
    }

    fn react(&mut self, now: u64, kind: Reaction) {
        let lines = if kind == Reaction::Pat { story::PATTED } else { story::ANNOYED };
        let next = story::other(lines.len(), self.said, self.seed.wrapping_add(now as usize));
        self.said = Some(next);
        let last = if kind == Reaction::Pat { 2500 } else { 3500 };
        self.reaction = Some((kind, now + last, wrap(lines[next]), now));
    }

    fn annoyed(&self, now: u64) -> bool {
        matches!(self.reaction, Some((Reaction::Annoyed, until, ..)) if until > now)
    }

    pub fn hover(&mut self, now: u64, x: f32, y: f32) {
        self.pointer = Some((x, y));
        self.touched = now;
        // Rubbing back and forth over her head counts as a pat.
        if !on_head(x, y) {
            self.turns.clear();
            return;
        }
        if (x - self.stroke_x).abs() > 8.0 {
            let right = x > self.stroke_x;
            if right != self.stroke_right {
                self.turns.push(now);
                self.stroke_right = right;
            }
            self.stroke_x = x;
        }
        self.turns.retain(|t| now - t < 1200);
        if self.turns.len() >= 4 && !self.annoyed(now) {
            self.turns.clear();
            self.react(now, Reaction::Pat);
        }
    }

    pub fn leave(&mut self) {
        self.pointer = None;
        self.turns.clear();
    }

    /// Returns true if this was an ordinary click, which asks for a new line.
    pub fn click(&mut self, now: u64, x: f32, y: f32) -> bool {
        self.touched = now;
        if self.annoyed(now) {
            return false;
        }
        if on_head(x, y) {
            self.react(now, Reaction::Pat);
            return false;
        }
        self.pokes.push(now);
        self.pokes.retain(|t| now - t < 3000);
        if self.pokes.len() >= 4 {
            self.pokes.clear();
            self.react(now, Reaction::Annoyed);
            return false;
        }
        self.reaction = None;
        true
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
            Some(Reaction::Pat) => (face.eyes, face.mouth, face.blush) = (Eyes::Happy, Mouth::Smile, true),
            Some(Reaction::Annoyed) => (face.eyes, face.mouth, face.sweat) = (Eyes::Squeeze, Mouth::Pout, true),
            Some(Reaction::Woken) => (face.eyes, face.sparkles) = (Eyes::Happy, true),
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

    #[test]
    fn a_click_on_the_head_is_a_pat() {
        let mut m = secured();
        assert!(!m.click(5000, 200.0, 60.0));
        let f = m.frame(5100);
        assert!(f.blush && f.eyes == Eyes::Happy);
        assert!(!m.frame(9000).blush);
    }

    #[test]
    fn stroking_the_head_is_a_pat_too() {
        let mut m = secured();
        for (i, x) in [150.0, 250.0, 150.0, 250.0, 150.0, 250.0].into_iter().enumerate() {
            m.hover(5000 + i as u64 * 100, x, 60.0);
        }
        assert!(m.frame(5600).blush);
    }

    #[test]
    fn too_much_poking_annoys_her() {
        let mut m = secured();
        assert!((0..3).all(|i| m.click(5000 + i * 200, 200.0, 300.0)));
        assert!(!m.click(5600, 200.0, 300.0));
        let f = m.frame(5700);
        assert!(f.sweat && f.mouth != Mouth::Art && f.eyes == Eyes::Squeeze);
        assert!(!m.click(5800, 200.0, 60.0), "no pats while cross");
    }

    #[test]
    fn dozes_when_left_alone_and_wakes_when_touched() {
        let mut m = secured();
        assert!(!m.frame(DOZE).asleep);
        assert!(m.frame(DOZE + 3000).asleep);
        m.hover(DOZE + 4000, 200.0, 300.0);
        let f = m.frame(DOZE + 4100);
        assert!(!f.asleep && matches!(f.eyes, Eyes::Open | Eyes::Closed));
    }

    #[test]
    fn connecting_sparkles_and_eyes_follow() {
        let mut m = Mini::new(1);
        m.say(0, Mood::Off, "x");
        m.say(1000, Mood::Secured, "y");
        assert!(m.frame(1100).sparkles);
        m.hover(4000, 400.0, 400.0);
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
