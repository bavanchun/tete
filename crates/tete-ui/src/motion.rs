//! Movement as a function of time.
//!
//! A value never jumps: a new target starts from whatever is on screen now.
//! Whoever asks for an unfinished movement automatically books the next frame,
//! so the program sleeps as soon as everything has arrived.

use std::cell::Cell;
use std::collections::HashMap;

/// Seconds between frames while something moves.
const FRAME: f64 = 1.0 / 60.0;

pub type Ease = fn(f32) -> f32;

/// Fast start, soft landing.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// Soft at both ends, for things with weight.
pub fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 { 4.0 * t.powi(3) } else { 1.0 - (2.0 - 2.0 * t).powi(3) / 2.0 }
}

#[derive(Debug, Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    started: f64,
    ms: f32,
    ease: Ease,
}

#[derive(Debug, Clone)]
struct Focus {
    key: String,
    left: Option<String>,
    since: f64,
}

#[derive(Debug, Default)]
pub struct Motion {
    now: f64,
    calm: bool,
    tweens: HashMap<String, Tween>,
    focus: HashMap<&'static str, Focus>,
    wake: Cell<Option<f64>>,
}

impl Motion {
    pub fn new(calm: bool) -> Self {
        Self { calm, ..Self::default() }
    }

    /// Starts a frame at `now`, in seconds.
    pub fn begin(&mut self, now: f64) {
        self.now = now;
        self.wake.set(None);
    }

    pub const fn now(&self) -> f64 {
        self.now
    }

    /// Reduced motion: everything arrives at once.
    pub const fn calm(&self) -> bool {
        self.calm
    }

    pub fn set_calm(&mut self, calm: bool) {
        self.calm = calm;
    }

    /// When the next frame is due. `None` means that nothing moves.
    pub fn wake(&self) -> Option<f64> {
        self.wake.get()
    }

    /// Books a frame `seconds` from now, unless an earlier one is booked.
    pub fn wake_in(&self, seconds: f64) {
        let due = self.now + seconds.max(FRAME);
        if self.wake.get().is_none_or(|booked| due < booked) {
            self.wake.set(Some(due));
        }
    }

    /// Progress from 0 to 1 of something that started at `start`.
    pub fn since(&self, start: f64, ms: f32) -> f32 {
        if self.calm {
            return 1.0;
        }
        let t = ((self.now - start) * 1000.0) as f32 / ms;
        if t < 1.0 {
            self.wake_in(0.0);
        }
        t.clamp(0.0, 1.0)
    }

    /// Moves the named value towards `to` and returns where it is now. The
    /// first call places it there without moving.
    pub fn tween(&mut self, key: &str, to: f32, ms: f32) -> f32 {
        self.tween_with(key, to, ms, ease_out)
    }

    pub fn tween_with(&mut self, key: &str, to: f32, ms: f32, ease: Ease) -> f32 {
        let Some(tween) = self.tweens.get(key).copied() else {
            self.place(key, to);
            return to;
        };
        if tween.to != to {
            let from = self.value(&tween);
            let next = Tween { from, to, started: self.now, ms, ease };
            self.tweens.insert(key.to_owned(), next);
            return self.value(&next);
        }
        self.value(&tween)
    }

    /// Puts the named value somewhere at once.
    pub fn place(&mut self, key: &str, at: f32) {
        let still = Tween { from: at, to: at, started: self.now, ms: 0.0, ease: ease_out };
        self.tweens.insert(key.to_owned(), still);
    }

    fn value(&self, tween: &Tween) -> f32 {
        if tween.ms <= 0.0 || tween.from == tween.to {
            return tween.to;
        }
        let t = self.since(tween.started, tween.ms);
        tween.from + (tween.to - tween.from) * (tween.ease)(t)
    }

    /// Tells the list named `list` which row is current.
    pub fn follow(&mut self, list: &'static str, key: &str) {
        match self.focus.get_mut(list) {
            Some(focus) if focus.key == key => {}
            Some(focus) => {
                focus.left = Some(std::mem::replace(&mut focus.key, key.to_owned()));
                focus.since = self.now;
            }
            None => {
                let focus = Focus { key: key.to_owned(), left: None, since: self.now };
                self.focus.insert(list, focus);
            }
        }
    }

    /// How strongly a row is highlighted. The current row lights up at once;
    /// the one that was left fades.
    pub fn glow(&self, list: &'static str, key: &str) -> f32 {
        const FADE: f32 = 80.0;
        match self.focus.get(list) {
            Some(focus) if focus.key == key => 1.0,
            Some(focus) if focus.left.as_deref() == Some(key) => 1.0 - self.since(focus.since, FADE),
            _ => 0.0,
        }
    }

    pub fn is_current(&self, list: &'static str, key: &str) -> bool {
        self.focus.get(list).is_some_and(|focus| focus.key == key)
    }

    /// Forgets all movement, for example after the window changed its size.
    pub fn settle(&mut self) {
        self.tweens.clear();
        for focus in self.focus.values_mut() {
            focus.left = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_arrives_and_then_nothing_is_booked() {
        let mut m = Motion::new(false);
        m.begin(0.0);
        assert_eq!(m.tween("x", 10.0, 100.0), 10.0);
        assert_eq!(m.wake(), None);
        assert_eq!(m.tween("x", 20.0, 100.0), 10.0);
        assert!(m.wake().is_some());
        m.begin(0.05);
        let half = m.tween("x", 20.0, 100.0);
        assert!(half > 15.0 && half < 20.0);
        m.begin(0.2);
        assert_eq!(m.tween("x", 20.0, 100.0), 20.0);
        assert_eq!(m.wake(), None);
    }

    #[test]
    fn a_new_target_starts_from_the_visible_value() {
        let mut m = Motion::new(false);
        m.begin(0.0);
        m.tween("x", 0.0, 100.0);
        m.tween("x", 100.0, 100.0);
        m.begin(0.04);
        let seen = m.tween("x", 100.0, 100.0);
        assert_eq!(m.tween("x", 0.0, 100.0), seen);
    }

    #[test]
    fn calm_mode_never_moves() {
        let mut m = Motion::new(true);
        m.begin(0.0);
        m.tween("x", 0.0, 100.0);
        assert_eq!(m.tween("x", 5.0, 100.0), 5.0);
        assert_eq!(m.since(0.0, 500.0), 1.0);
        assert_eq!(m.wake(), None);
    }

    #[test]
    fn the_row_that_was_left_fades() {
        let mut m = Motion::new(false);
        m.begin(0.0);
        m.follow("list", "a");
        m.follow("list", "b");
        assert_eq!(m.glow("list", "b"), 1.0);
        assert_eq!(m.glow("list", "a"), 1.0);
        m.begin(0.1);
        assert_eq!(m.glow("list", "a"), 0.0);
        assert_eq!(m.glow("list", "c"), 0.0);
    }

    #[test]
    fn the_earliest_booking_wins() {
        let mut m = Motion::new(false);
        m.begin(1.0);
        m.wake_in(5.0);
        m.wake_in(0.5);
        m.wake_in(2.0);
        assert_eq!(m.wake(), Some(1.5));
    }
}
