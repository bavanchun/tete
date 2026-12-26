//! The time of the scenery. It only passes while the scenery is lively, so that
//! everything continues where it stopped.

use tete_ui::Motion;

/// Steps per second. Water, clouds and stars only change on a step, which keeps
/// the number of frames and of changed cells low.
const RATE: f64 = 6.0;
/// The water moves on every second step.
const STEPS_PER_BEAT: i64 = 2;
/// A step that was booked may arrive a rounding error early.
const TOLERANCE: f64 = 1e-6;

#[derive(Debug, Default)]
pub struct Clock {
    passed: f64,
    /// The last frame, if the scenery was lively then.
    last: Option<f64>,
}

impl Clock {
    pub fn advance(&mut self, now: f64, lively: bool) {
        if let Some(last) = self.last.filter(|_| lively) {
            self.passed += (now - last).max(0.0);
        }
        self.last = lively.then_some(now);
    }

    /// Seconds of lively time.
    pub const fn passed(&self) -> f64 {
        self.passed
    }

    fn step(&self) -> i64 {
        (self.passed * RATE + TOLERANCE).floor() as i64
    }

    /// Lively time in whole steps, in seconds.
    pub fn stepped(&self) -> f64 {
        self.step() as f64 / RATE
    }

    pub fn beat(&self) -> i32 {
        (self.step() / STEPS_PER_BEAT) as i32
    }

    pub fn book_next(&self, motion: &Motion) {
        motion.wake_in((self.step() + 1) as f64 / RATE - self.passed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stops_and_continues_where_it_was() {
        let mut clock = Clock::default();
        for (now, lively) in
            [(5.0, true), (6.0, true), (6.5, false), (99.0, false), (100.0, true), (101.0, true)]
        {
            clock.advance(now, lively);
        }
        assert_eq!(clock.passed(), 2.0);
    }

    #[test]
    fn every_booked_frame_is_a_new_step() {
        let (mut clock, mut motion, mut now) = (Clock::default(), Motion::new(false), 1.0);
        for expected in 0..100 {
            motion.begin(now);
            clock.advance(now, true);
            assert_eq!(clock.step(), expected);
            clock.book_next(&motion);
            now = motion.wake().unwrap();
        }
    }
}
