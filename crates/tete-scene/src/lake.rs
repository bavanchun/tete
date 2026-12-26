//! The lake. Its level is the memory in use.

use tete_ui::Rgb;

use crate::layout::{Layout, round};
use crate::noise::{noise, pick};
use crate::palette::{BOTTOM, DEEP, LAMP, MIDDLE, MOON, RIPPLE, SHALLOW, WATERLINE};
use crate::shore;
use crate::stage::Stage;

/// Text stands on the lowest rows at both sides, so the water is flat there.
const CAPTION_ROWS: i32 = 4;
const CAPTION_LEFT: i32 = 128;
const CAPTION_RIGHT: i32 = 66;

/// `water` is the first row of the lake, `beat` counts the steps of the waves.
pub fn draw(stage: &mut Stage, layout: &Layout, water: i32, beat: i32) {
    stage.dash(0, water, layout.width, WATERLINE);
    for y in water + 1..layout.height - 1 {
        draw_row(stage, layout, y, y - water, beat);
    }
    if water < layout.height - 1 {
        stage.dash(0, layout.height - 1, layout.width, BOTTOM);
    }
}

fn draw_row(stage: &mut Stage, layout: &Layout, y: i32, deep: i32, beat: i32) {
    let body = match deep {
        ..4 => SHALLOW,
        4..8 => MIDDLE,
        _ => DEEP,
    };
    let caption = y >= layout.height - CAPTION_ROWS;
    let waves = Waves::new(y, deep, beat);
    stage.dots(0, y, layout.width, 1, |x, _| {
        // Small waves right under the surface run towards the left.
        if deep == 1 && (x + beat) % 9 < 5 {
            return Some(RIPPLE);
        }
        if caption && (x < CAPTION_LEFT || x > layout.width - CAPTION_RIGHT) {
            return Some(DEEP);
        }
        Some(if waves.at(x) { waves.color } else { body })
    });
}

/// Dashes on every second row, drifting to the right.
struct Waves {
    shown: bool,
    gap: i32,
    length: i32,
    shift: i32,
    color: Rgb,
}

impl Waves {
    fn new(y: i32, deep: i32, beat: i32) -> Self {
        const KIND: i32 = 51;
        /// Moves each row against the one above, so that dashes never pile up.
        const STAGGER: i32 = 7;
        Self {
            shown: y % 2 == 0,
            gap: 17 + pick(y, KIND, 13),
            length: 3 + pick(y, KIND, 4),
            shift: y * STAGGER + pick(y, KIND, 60) - (beat >> 1),
            color: if deep < 6 { RIPPLE } else { SHALLOW },
        }
    }

    const fn at(&self, x: i32) -> bool {
        self.shown && (x + self.shift).rem_euclid(self.gap) < self.length
    }
}

/// The moon broken into bars, and the light of the windows between them.
pub fn draw_lights(stage: &mut Stage, layout: &Layout, water: i32, beat: i32, moonlit: bool) {
    let shimmer = beat >> 1;
    for y in water + 1..layout.height - 1 {
        let far = f64::from(y - water) / f64::from(layout.height - water);
        if (y - water) % 2 == 1 {
            if moonlit {
                draw_moon_bar(stage, layout, y, far, shimmer);
            }
        } else if layout.roomy() && far < 0.8 {
            let (width, color) = if far < 0.4 { (3, LAMP[1]) } else { (2, LAMP[2]) };
            for x in shore::lamplight(layout, y) {
                stage.dash(x, y, width, color);
            }
        }
    }
}

fn draw_moon_bar(stage: &mut Stage, layout: &Layout, y: i32, far: f64, shimmer: i32) {
    let radius = f64::from(layout.moon_radius);
    let half = round(radius * (1.02 - 0.55 * far) * (0.45 + 0.55 * noise(y * 7 + shimmer, 71)));
    let sway = round((noise(y * 5 + shimmer, 72) - 0.5) * 4.0);
    let inner = if far < 0.45 { MOON[1] } else { MOON[2] };
    stage.dots(layout.moon_x - half + sway, y, 2 * half, 1, |i, _| {
        let from_end = i.min(2 * half - 1 - i);
        let gap = i % 7 == y * 3 % 7 && f64::from(from_end) < f64::from(half) * 0.7;
        (!gap).then_some(if from_end < 2 { MOON[4] } else { inner })
    });
}
