//! The moon: its surface, and the phase that follows the health score.

use tete_ui::motion::ease_in_out;
use tete_ui::{Motion, Rgb};

use crate::layout::Layout;
use crate::palette::{MOON, NIGHT};
use crate::sky;
use crate::stage::Stage;

/// How the moon gets from one score to the next.
#[derive(Debug, Default)]
pub struct Phase {
    from: f32,
    to: f32,
    started: f64,
    /// The score it is moving to, and the last one it reached.
    goal: Option<u8>,
    reached: Option<u8>,
}

impl Phase {
    /// Moves on and returns the score between two values. The goal only
    /// changes while the user is watching.
    pub fn update(&mut self, motion: &Motion, score: Option<u8>, watching: bool) -> f32 {
        /// Let the user look up before the moon changes.
        const PAUSE: f64 = 0.15;
        if watching && score != self.goal {
            self.from = self.value(motion);
            self.to = score.map_or(0.0, f32::from);
            self.started = motion.now() + if self.reached.is_some() { PAUSE } else { 0.0 };
            self.goal = score;
            if score.is_none() {
                self.reached = None;
            }
        }
        if self.progress(motion) >= 1.0 {
            self.reached = self.goal;
        }
        self.value(motion)
    }

    fn progress(&self, motion: &Motion) -> f32 {
        const MILLISECONDS: f32 = 900.0;
        if self.from == self.to { 1.0 } else { motion.since(self.started, MILLISECONDS) }
    }

    fn value(&self, motion: &Motion) -> f32 {
        self.from + (self.to - self.from) * ease_in_out(self.progress(motion))
    }

    /// The score to write next to the moon.
    pub fn shown(&self) -> Option<u8> {
        self.reached.or(self.goal)
    }

    pub const fn is_full(&self) -> bool {
        matches!(self.reached, Some(100))
    }
}

/// How much of the disc is lit. A poor score is already a new moon.
pub fn lit(score: f32) -> f32 {
    const NEW: f32 = 40.0;
    ((score - NEW) / (100.0 - NEW)).clamp(0.0, 1.0)
}

/// Centre and radius on a disc of radius 1.
const CRATERS: [(f64, f64, f64); 8] = [
    (-0.38, -0.3, 0.27),
    (0.24, -0.44, 0.17),
    (0.4, 0.12, 0.24),
    (-0.16, 0.3, 0.2),
    (-0.6, 0.16, 0.13),
    (0.1, 0.66, 0.15),
    (0.02, -0.08, 0.1),
    (0.62, -0.3, 0.1),
];

/// One dot of the surface, by day and by night.
#[derive(Debug, Clone, Copy)]
struct Face {
    day: Rgb,
    night: Rgb,
}

/// The surface of the full disc.
#[derive(Debug)]
pub struct Disc {
    radius: i32,
    faces: Vec<Option<Face>>,
}

impl Disc {
    pub fn new(radius: i32) -> Self {
        let r = f64::from(radius);
        let side = -radius..radius;
        let faces = side
            .clone()
            .flat_map(|y| side.clone().map(move |x| ((f64::from(x) + 0.5) / r, (f64::from(y) + 0.5) / r)))
            .map(|(u, v)| (u * u + v * v < 1.0).then(|| face(u, v, r)))
            .collect();
        Self { radius, faces }
    }

    /// `brightness` of the halo is 0 to 1.
    pub fn draw(&self, stage: &mut Stage, layout: &Layout, moon_y: i32, lit: f32, brightness: f32) {
        /// Width of the two rings of the halo.
        const INNER: f64 = 2.6;
        const OUTER: f64 = 6.6;
        let reach = self.radius + OUTER.ceil() as i32;
        let r = f64::from(self.radius);
        let ring = |on: bool, width: f64| if on { (r + width).powi(2) } else { 0.0 };
        let (inner, outer) = (ring(brightness > 0.2, INNER), ring(brightness > 0.05, OUTER));
        for y in -reach..reach {
            let row = moon_y + y;
            if row < 0 || row >= layout.shore {
                continue;
            }
            let down = f64::from(y) + 0.5;
            let glow = [2, 1].map(|bands| sky::band(layout, row, bands));
            // The sunlit side is on the right and grows to the left.
            let shadow = (r * r - down * down).max(0.0).sqrt() * (1.0 - 2.0 * f64::from(lit));
            stage.dots(layout.moon_x - reach, row, 2 * reach, 1, |i, _| {
                let x = i - reach;
                let across = f64::from(x) + 0.5;
                if let Some(face) = self.face(x, y) {
                    return Some(if across > shadow { face.day } else { face.night });
                }
                let away = across * across + down * down;
                if away < inner { Some(glow[0]) } else { (away < outer).then_some(glow[1]) }
            });
        }
    }

    fn face(&self, x: i32, y: i32) -> Option<Face> {
        let r = self.radius;
        let inside = (-r..r).contains(&x) && (-r..r).contains(&y);
        if inside { self.faces[((y + r) * 2 * r + x + r) as usize] } else { None }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Ground {
    Plain,
    CraterShadow,
    CraterFloor,
    CraterRim,
}

fn face(u: f64, v: f64, r: f64) -> Face {
    let ground = ground(u, v, r);
    let in_crater = matches!(ground, Ground::CraterShadow | Ground::CraterFloor);
    let on_rim = u * u + v * v > (1.0 - 1.1 / r).powi(2);
    let night = match (in_crater, on_rim) {
        (true, _) => NIGHT[1],
        (false, true) => NIGHT[2],
        (false, false) => NIGHT[0],
    };
    let day = match ground {
        Ground::CraterRim => MOON[0],
        Ground::CraterFloor => MOON[2],
        Ground::CraterShadow => MOON[3],
        // Round like a ball: bright at the top left, darker at the bottom right.
        Ground::Plain => match u * 0.45 + v * 0.8 {
            s if s > 0.68 => MOON[3],
            s if s > 0.42 => MOON[2],
            s if s < -0.46 => MOON[0],
            _ => MOON[1],
        },
    };
    Face { day, night }
}

/// Craters have their shadow at the top left and a bright rim at the bottom right.
fn ground(u: f64, v: f64, r: f64) -> Ground {
    for (x, y, size) in CRATERS {
        let (du, dv) = (u - x, v - y);
        let away = du.hypot(dv);
        if away < size {
            let floor = (du + size * 0.28).hypot(dv + size * 0.28) < size * 0.78;
            return if floor { Ground::CraterShadow } else { Ground::CraterFloor };
        }
        if away < size + 1.15 / r && du + dv > size * 1.05 {
            return Ground::CraterRim;
        }
    }
    Ground::Plain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(phase: &mut Phase, motion: &mut Motion, now: f64, score: Option<u8>, watching: bool) -> f32 {
        motion.begin(now);
        phase.update(motion, score, watching)
    }

    #[test]
    fn the_first_score_is_written_at_once_and_later_ones_when_the_moon_arrives() {
        let (mut phase, mut motion) = (Phase::default(), Motion::new(false));
        at(&mut phase, &mut motion, 0.0, None, true);
        assert_eq!((phase.shown(), motion.wake()), (None, None));
        assert_eq!(at(&mut phase, &mut motion, 1.0, Some(60), true), 0.0);
        assert_eq!(phase.shown(), Some(60));
        assert!(motion.wake().is_some());
        assert_eq!(at(&mut phase, &mut motion, 2.0, Some(60), true), 60.0);
        assert_eq!(motion.wake(), None);

        assert_eq!(at(&mut phase, &mut motion, 3.0, Some(80), true), 60.0);
        let half = at(&mut phase, &mut motion, 3.6, Some(80), true);
        assert!(half > 60.0 && half < 80.0);
        assert_eq!(phase.shown(), Some(60));
        assert_eq!(at(&mut phase, &mut motion, 4.2, Some(80), true), 80.0);
        assert_eq!((phase.shown(), motion.wake()), (Some(80), None));
    }

    #[test]
    fn it_waits_until_somebody_is_watching() {
        let (mut phase, mut motion) = (Phase::default(), Motion::new(false));
        at(&mut phase, &mut motion, 0.0, Some(60), true);
        at(&mut phase, &mut motion, 1.0, Some(60), true);
        assert_eq!(at(&mut phase, &mut motion, 9.0, Some(90), false), 60.0);
        assert_eq!((phase.shown(), motion.wake()), (Some(60), None));
        at(&mut phase, &mut motion, 10.0, Some(90), true);
        assert!(motion.wake().is_some());
    }

    #[test]
    fn a_change_of_mind_does_not_jump() {
        let (mut phase, mut motion) = (Phase::default(), Motion::new(false));
        at(&mut phase, &mut motion, 0.0, Some(100), true);
        let seen = at(&mut phase, &mut motion, 0.5, Some(100), true);
        assert_eq!(at(&mut phase, &mut motion, 0.5, Some(20), true), seen);
    }

    #[test]
    fn calm_mode_arrives_at_once() {
        let (mut phase, mut motion) = (Phase::default(), Motion::new(true));
        assert_eq!(at(&mut phase, &mut motion, 0.0, Some(100), true), 100.0);
        assert!(phase.is_full());
        assert_eq!(motion.wake(), None);
    }
}
