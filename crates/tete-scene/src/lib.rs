//! The moonlit lake: a picture of how the PC is doing.
//!
//! The moon is the health score, the near ridge is the CPU load of the last
//! minute, and the lake is the memory in use. When the moon is full, the
//! pangolin comes out to look at it.

mod ball;
mod clock;
mod digits;
mod forest;
mod lake;
mod layout;
mod moon;
mod mountains;
mod noise;
mod palette;
mod pangolin;
mod ridge;
mod scenery;
mod shore;
mod sky;
mod stage;

use tete_ui::{Canvas, Motion};

use clock::Clock;
use layout::Layout;
use moon::Phase;
use pangolin::Walk;
use scenery::{Moment, Scenery};
use stage::Stage;

/// What the scenery has to show in one frame.
#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    /// First row of cells and number of rows. The scene is as wide as the canvas.
    pub top: i32,
    pub rows: i32,
    /// `None` while the PC is still being checked.
    pub score: Option<u8>,
    /// How much of the check is done, 0 to 1. The moon rises with it.
    pub checked: f32,
    /// CPU load in percent, one value per half second, newest last.
    pub cpu: &'a [f32],
    /// Seconds since the newest value arrived.
    pub sample_age: f64,
    /// Memory in use, 0 to 1.
    pub memory: f32,
    /// Whether water, clouds and stars move.
    pub lively: bool,
    /// Whether the user can see the scene. The moon only changes then.
    pub visible: bool,
}

/// Remembers what is moving and where it is.
#[derive(Debug, Default)]
pub struct Scene {
    clock: Clock,
    phase: Phase,
    /// The pangolin, while the moon is full.
    walk: Option<Walk>,
    scenery: Option<Scenery>,
}

impl Scene {
    pub fn draw(&mut self, canvas: &mut Canvas, motion: &mut Motion, view: &View<'_>) {
        const RISE_MS: f32 = 320.0;
        const LAKE_MS: f32 = 600.0;
        let lively = view.lively && !motion.calm();
        self.clock.advance(motion.now(), lively);
        let score = self.phase.update(motion, view.score, view.visible);
        // More rows than the canvas has would never be seen.
        let layout = Layout::new(canvas.width(), view.rows.clamp(0, canvas.height()));
        self.follow_moon(&layout, lively);

        let checked = if view.score.is_some() { 1.0 } else { share(view.checked) };
        let moment = Moment {
            lit: moon::lit(score),
            risen: motion.tween("scene.moon", checked, RISE_MS),
            memory: motion.tween("scene.lake", share(view.memory), LAKE_MS),
            time: self.clock.stepped(),
            beat: self.clock.beat(),
            ridge_progress: if lively { ridge::progress(view.sample_age) } else { 0.0 },
            pangolin: self.walk.map(|walk| walk.pose(&layout, self.clock.passed())),
        };
        if lively {
            self.book_next(motion, &layout, view.sample_age);
        }

        if layout.width == 0 || layout.height == 0 {
            return;
        }
        if self.scenery.as_ref().is_none_or(|scenery| scenery.layout() != &layout) {
            self.scenery = None;
        }
        let scenery = self.scenery.get_or_insert_with(|| Scenery::new(layout));
        let mut stage = Stage::new(canvas, view.top, layout.rows());
        scenery.draw(&mut stage, view.cpu, &moment);
    }

    /// The pangolin comes when the moon is full and stays as long as it is.
    fn follow_moon(&mut self, layout: &Layout, lively: bool) {
        let now = self.clock.passed();
        if !self.phase.is_full() {
            self.walk = None;
        } else if self.walk.is_none() {
            self.walk = Some(if lively { Walk::start(now) } else { Walk::arrived(now, layout) });
        }
    }

    fn book_next(&self, motion: &Motion, layout: &Layout, sample_age: f64) {
        self.clock.book_next(motion);
        let step = self.walk.and_then(|walk| walk.next_step(layout, self.clock.passed()));
        for wait in [step, ridge::next_move(sample_age)].into_iter().flatten() {
            motion.wake_in(wait);
        }
    }

    /// The score as the moon shows it right now. It follows the real score
    /// once the moon has finished changing.
    pub fn shown_score(&self) -> Option<u8> {
        self.phase.shown()
    }
}

/// Something that is not a number would never arrive and book frames forever.
fn share(value: f32) -> f32 {
    if value.is_nan() { 0.0 } else { value.clamp(0.0, 1.0) }
}

/// Writes a number in large dotted digits. `x` and `row` are cells. Returns the
/// column after the last digit.
pub fn digits(canvas: &mut Canvas, x: i32, row: i32, number: &str) -> i32 {
    digits::draw(canvas, x, row, number)
}

/// The pangolin rolled into a ball, 20 dots wide. `x` is its centre and `y` its
/// top, both in dots. `turn` counts revolutions.
pub fn ball(canvas: &mut Canvas, x: f32, y: i32, turn: f32) {
    ball::draw(canvas, x, y, turn);
}
