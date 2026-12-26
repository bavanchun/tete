//! The pangolin. When the moon is full it comes out from behind the house, walks
//! along the lake, stops under the moon and looks up at it now and then.
//!
//! It faces right, 30 × 13 dots. Body, legs and paws are drawn apart and
//! stacked. `k` outline, `d` gaps between scales and shaded parts, `b` scales,
//! `l` upper scales and face, `c` moonlit edges and claws. `c` is one step
//! warmer than the moon, so that its back stands out against it.

use tete_ui::Rgb;

use crate::layout::Layout;
use crate::shore;
use crate::stage::Stage;

const OUTLINE: Rgb = Rgb::hex(0x1a0f0a);
const GAP: Rgb = Rgb::hex(0x6e3d1e);
const SCALE: Rgb = Rgb::hex(0xb06f38);
const LIGHT: Rgb = Rgb::hex(0xc9a67a);
const EDGE: Rgb = Rgb::hex(0xf6d9a0);

#[derive(Clone, Copy)]
enum Side {
    /// Towards the viewer.
    Near,
    /// The legs behind the body, in shade.
    Far,
}

const fn ink(c: u8, side: Side) -> Option<Rgb> {
    Some(match (c, side) {
        (b'k', _) => OUTLINE,
        (b'd', _) | (b'b' | b'l', Side::Far) => GAP,
        (b'b', Side::Near) | (b'c', Side::Far) => SCALE,
        (b'l', Side::Near) => LIGHT,
        (b'c', Side::Near) => EDGE,
        _ => return None,
    })
}

#[rustfmt::skip]
const WALKING: [&str; 10] = [
    ".............kkkkk............",
    "...........kkcclcckk..........",
    ".........kkcclldllcckk........",
    "........kccdllldllldcbkkk.....",
    ".......kcllldddldddlddblk.....",
    "....kkkcbdbbbdbbbdbbbdbllk....",
    ".kkkcccbbbdddbdddbdddbblklk...",
    "kccdbbbdbbbdbbbdbbbdbblllllkk.",
    ".kkkkbbbdddbdddbdddbkkkbbbbbbk",
    ".....kkkkkkkkkkkkkkk...kkkkkk.",
];

#[rustfmt::skip]
const RESTING: [&str; 11] = [
    ".............kkkkk............",
    "...........kkcclcckk...kk.....",
    ".........kkcclldllcckkkclk....",
    "........kccdllldllldcblllkk...",
    ".......kcllldddldddlddlklllkk.",
    "......kcbdbbbdbbbdbbbdllbbbbbk",
    ".....kcbbbdddbdddbdddkkkkkkkk.",
    "...kkccdbbbdbbbdbbbdbk........",
    ".kkccdbbdddbdddbdddbk.........",
    "kccdbbdbbkkkkkkkkkkk..........",
    ".kkkkkkkkk....................",
];

/// A stride of the hind leg. Column 5 is the hip, the first two rows are the
/// thigh, the last one touches the ground.
const HIND: [[&str; 6]; 8] = [
    ["....llll...", "...lbbbbk..", "...kbbbbk..", "....kbbbk..", "......kbbk.", ".......kbck"],
    ["....llll...", "...lbbbbk..", "...kbbbbk..", "....kbbbk..", ".....kbbk..", "......kbck."],
    ["....llll...", "...lbbbbk..", "...kbbbbk..", "....kbbk...", "....kbbk...", ".....kbck.."],
    ["....llll...", "...lbbbbk..", "...kbbbbk..", "....kbbk...", "....kbbk...", "....kbck..."],
    ["....llll...", "...lbbbbk..", "...kbbbbk..", "...kbbbk...", "...kbbk....", "...kbck...."],
    ["....llll...", "...lbbbbk..", "...kbbbbk..", "...kbbk....", "..kbbk.....", "...kck....."],
    ["....llll...", "...lbbbbk..", "...kbbbbk..", "...kbbbk...", "....kbck...", "..........."],
    ["....llll...", "...lbbbbk..", "...kbbbbk..", "....kbbbk..", "......kbck.", "..........."],
];

/// Held against the chest while walking.
#[rustfmt::skip]
const PAW: [&str; 3] = [
    "klllk..",
    ".klllk.",
    "..kckck",
];

/// Stands on it while resting.
#[rustfmt::skip]
const FORE: [&str; 6] = [
    ".lll..",
    "lbbbk.",
    "kbbbk.",
    ".kbbk.",
    ".kbbk.",
    ".kbbck",
];

const LENGTH: i32 = 30;
/// Dots per stride.
const STRIDE: i32 = HIND.len() as i32;
const SECONDS_PER_DOT: f64 = 0.081_25;
/// One round of small movements at rest.
const REST_SECONDS: f64 = 10.0;

/// One appearance. Times are seconds of lively time.
#[derive(Debug, Clone, Copy)]
pub struct Walk {
    started: f64,
}

impl Walk {
    pub const fn start(at: f64) -> Self {
        Self { started: at }
    }

    /// It is already there.
    pub fn arrived(at: f64, layout: &Layout) -> Self {
        Self { started: at - f64::from(way(layout)) * SECONDS_PER_DOT }
    }

    /// Dots walked so far.
    fn steps(&self, layout: &Layout, time: f64) -> i32 {
        /// A step that was booked may arrive a rounding error early.
        const TOLERANCE: f64 = 1e-6;
        let steps = (time - self.started) / SECONDS_PER_DOT + TOLERANCE;
        (steps.floor() as i32).clamp(0, way(layout))
    }

    /// Seconds until it walks one dot further.
    pub fn next_step(&self, layout: &Layout, time: f64) -> Option<f64> {
        let steps = self.steps(layout, time);
        let due = self.started + f64::from(steps + 1) * SECONDS_PER_DOT;
        (steps < way(layout)).then_some(due - time)
    }

    pub fn pose(&self, layout: &Layout, time: f64) -> Pose {
        let steps = self.steps(layout, time);
        let left = way(layout) - steps;
        if left > 0 {
            return Pose::Walking { left, frame: steps % STRIDE };
        }
        let rested = time - self.started - f64::from(steps) * SECONDS_PER_DOT;
        Pose::Resting((rested / REST_SECONDS).rem_euclid(1.0))
    }
}

/// Dots from where it comes out to its place under the moon, in whole strides.
/// It comes from behind the house, or from outside if there is none.
fn way(layout: &Layout) -> i32 {
    let hidden = if layout.roomy() { layout.house_x() + 2 } else { -LENGTH / 2 };
    (layout.moon_x - hidden).max(0).div_euclid(STRIDE) * STRIDE + STRIDE
}

#[derive(Debug, Clone, Copy)]
pub enum Pose {
    /// `left` counts the dots to go, `frame` the dots within one stride.
    Walking { left: i32, frame: i32 },
    /// Runs from 0 to 1 again and again.
    Resting(f64),
}

impl Pose {
    pub fn draw(&self, stage: &mut Stage, layout: &Layout) {
        let left = if let Self::Walking { left, .. } = self { *left } else { 0 };
        let mut figure = Figure {
            x: layout.moon_x - left - LENGTH / 2,
            ground: layout.shore + 1,
            first: if layout.roomy() { layout.house_x() + shore::LADDER } else { 0 },
            stage,
        };
        match *self {
            Self::Walking { frame, .. } => figure.walk(frame),
            Self::Resting(time) => figure.rest(time),
        }
    }
}

struct Figure<'a, 'c> {
    x: i32,
    /// The row that the feet touch.
    ground: i32,
    /// The first column where it can be seen. Before that, the house hides it.
    first: i32,
    stage: &'a mut Stage<'c>,
}

impl Figure<'_, '_> {
    /// `lift` moves a column of the shape up by a negative number of dots.
    fn part(&mut self, x: i32, up: i32, rows: &[&str], side: Side, lift: impl Fn(i32) -> i32) {
        /// Room above the shape for columns that are lifted.
        const HEADROOM: i32 = 2;
        let (w, h) = (rows[0].len() as i32, rows.len() as i32 + HEADROOM);
        let hidden = self.first - self.x - x;
        self.stage.dots(self.x + x, self.ground - up - HEADROOM, w, h, |i, j| {
            if i < hidden {
                return None;
            }
            let row = usize::try_from(j - HEADROOM - lift(i)).ok()?;
            ink(rows.get(row)?.as_bytes()[i as usize], side)
        });
    }

    /// `frame` counts the dots within one stride.
    fn walk(&mut self, frame: i32) {
        let f = frame as usize;
        let body = [0, 0, -1, -1][f % 4];
        // The tail swings gently. Neighbouring parts are at most a dot apart.
        let middle = body + [0, 0, -1, -1, -1, 0, 0, 0][f];
        let tip = middle + [0, -1, -1, 0, 0, 0, 0, 0][f];
        let still = |_| 0;
        self.part(7, 3, &HIND[(f + HIND.len() / 2) % HIND.len()][2..], Side::Far, still);
        self.part(0, 12, &WALKING, Side::Near, |column| match column {
            ..4 => tip,
            4..7 => middle,
            7..23 => body,
            _ => 0,
        });
        self.part(7, 5, &HIND[f], Side::Near, still);
        self.part(17 + i32::from(f > 3), 4 - body, &PAW, Side::Near, still);
    }

    /// `time` runs from 0 to 1: it looks up once and flicks its tail twice.
    fn rest(&mut self, time: f64) {
        let flick = (0.62..0.65).contains(&time) || (0.68..0.71).contains(&time);
        let tail = -i32::from(flick);
        let head = -i32::from((0.2..0.38).contains(&time));
        let still = |_| 0;
        self.part(19, 5, &FORE, Side::Far, still);
        self.part(7, 5, &HIND[2], Side::Far, still);
        self.part(0, 12, &RESTING, Side::Near, |column| match column {
            ..3 => tail,
            22.. => head,
            _ => 0,
        });
        self.part(7, 5, &HIND[4], Side::Near, still);
        self.part(16, 5, &FORE, Side::Near, still);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_rows_of_a_shape_are_equally_long() {
        let shapes = [&WALKING[..], &RESTING, &PAW, &FORE].into_iter().chain(HIND.iter().map(|leg| &leg[..]));
        for shape in shapes {
            assert!(shape.iter().all(|row| row.len() == shape[0].len()), "{shape:?}");
        }
    }

    #[test]
    fn it_walks_dot_by_dot_and_arrives() {
        for rows in [10, 16] {
            let layout = Layout::new(120, rows);
            let walk = Walk::start(3.0);
            let (mut time, mut steps) = (3.0, 0);
            while let Some(wait) = walk.next_step(&layout, time) {
                assert_eq!(walk.steps(&layout, time), steps);
                (time, steps) = (time + wait, steps + 1);
            }
            assert_eq!(steps, way(&layout));
            assert!(matches!(walk.pose(&layout, time), Pose::Resting(_)));
            assert_eq!(Walk::arrived(1.0, &layout).next_step(&layout, 1.0), None);
        }
    }

    #[test]
    fn it_starts_out_of_sight() {
        let nose = |layout: &Layout| layout.moon_x - way(layout) + LENGTH / 2;
        let low = Layout::new(80, 10);
        assert!(nose(&low) <= 0);
        let high = Layout::new(120, 16);
        assert!(nose(&high) <= high.house_x() + 17);
    }
}
