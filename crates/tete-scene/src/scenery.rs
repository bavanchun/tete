//! Puts the layers on top of each other, from the sky to the boat.

use crate::forest::Forest;
use crate::lake;
use crate::layout::Layout;
use crate::moon::Disc;
use crate::mountains::Mountains;
use crate::pangolin::Pose;
use crate::ridge::Ridge;
use crate::shore::{self, Bank};
use crate::sky::{self, Stars};
use crate::stage::Stage;

/// Everything that can differ between two frames of the same size.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    /// How much of the moon is lit, and how far it has climbed, 0 to 1.
    pub lit: f32,
    pub risen: f32,
    pub memory: f32,
    /// Lively time in seconds, and as steps of the waves.
    pub time: f64,
    pub beat: i32,
    /// How far the ridge has moved on since the newest value.
    pub ridge_progress: f64,
    /// The pangolin, while the moon is full.
    pub pangolin: Option<Pose>,
}

/// The parts that only depend on the size, worked out once.
#[derive(Debug)]
pub struct Scenery {
    layout: Layout,
    stars: Stars,
    disc: Disc,
    mountains: Mountains,
    ridge: Ridge,
    bank: Bank,
    forest: Forest,
}

impl Scenery {
    pub fn new(layout: Layout) -> Self {
        let mountains = Mountains::new(&layout);
        Self {
            layout,
            stars: Stars::new(&layout, &mountains.top),
            disc: Disc::new(layout.moon_radius),
            mountains,
            ridge: Ridge::default(),
            bank: Bank::new(&layout),
            forest: Forest::new(layout.width),
        }
    }

    pub const fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn draw(&mut self, stage: &mut Stage, cpu: &[f32], moment: &Moment) {
        /// Below this the moon is too dark to shine on the water.
        const FAINT: f32 = 0.05;
        self.ridge.update(&self.layout, cpu, moment.ridge_progress);
        let layout = &self.layout;
        let moon_y = layout.moon_y(moment.risen);
        let halo = moment.lit * moment.risen;
        let water = layout.water(moment.memory);

        sky::draw(stage, layout);
        self.stars.draw(stage, layout, moon_y, moment.time, |x| self.ridge.top(x));
        self.disc.draw(stage, layout, moon_y, moment.lit, halo);
        sky::draw_clouds(stage, layout, moment.time);
        self.mountains.draw(stage);
        self.ridge.draw(stage, layout);
        self.bank.draw(stage, layout, water);
        lake::draw(stage, layout, water, moment.beat);
        self.forest.draw(stage, layout);
        if let Some(pangolin) = moment.pangolin {
            pangolin.draw(stage, layout);
        }
        if layout.roomy() {
            shore::draw_house(stage, layout);
        }
        self.forest.draw_reflections(stage, layout, water);
        lake::draw_lights(stage, layout, water, moment.beat, halo > FAINT);
        if layout.roomy() {
            shore::draw_boat(stage, layout, water, moment.beat >> 2 & 1);
        }
    }
}
