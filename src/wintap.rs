//! Tells a lone tap of the Windows key from Win used with another key.

#[derive(Default)]
pub struct Tap {
    down: bool,
    alone: bool,
}

impl Tap {
    /// Feed every key event. `held` is whether Windows still thought the Win
    /// key was down before this one. True on the release that ends a lone tap.
    pub fn key(&mut self, is_win: bool, pressed: bool, held: bool) -> bool {
        match (is_win, pressed) {
            (true, true) => {
                // A release can go missing, as after Win+L.
                if !self.down || !held {
                    self.down = true;
                    self.alone = true;
                }
                false
            }
            (true, false) => {
                let tap = self.down && self.alone;
                *self = Tap::default();
                tap
            }
            _ => {
                self.alone = false;
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Tap;

    #[test]
    fn lone_tap_only() {
        let mut t = Tap::default();
        assert!(!t.key(true, true, false));
        assert!(!t.key(true, true, true)); // auto-repeat
        assert!(t.key(true, false, true));
        t.key(true, true, false);
        t.key(false, true, true);
        t.key(false, false, true);
        assert!(!t.key(true, false, true));
    }

    #[test]
    fn recovers_after_a_missed_release() {
        let mut t = Tap::default();
        t.key(true, true, false);
        t.key(false, true, true); // Win+L: the release never arrives
        t.key(true, true, false);
        assert!(t.key(true, false, true));
    }
}
