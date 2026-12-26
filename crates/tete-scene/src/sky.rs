//! Night sky: bands of blue, twinkling stars and thin clouds.

use tete_ui::Rgb;
use tete_ui::canvas::DOTS_Y;

use crate::layout::{Layout, round};
use crate::noise::noise;
use crate::palette::{self as color, SKY};
use crate::stage::Stage;

/// The last band that plain sky reaches. Brighter ones belong to the halo.
const HORIZON: usize = 5;

/// The colour of the sky, `glow` bands brighter than without the moon.
pub fn band(layout: &Layout, y: i32, glow: usize) -> Rgb {
    let height = f64::from(layout.shore) / f64::from(DOTS_Y);
    let band = (f64::from(y / DOTS_Y) / height * 6.4).floor() as usize;
    SKY[(band.min(HORIZON) + glow).min(SKY.len() - 1)]
}

pub fn draw(stage: &mut Stage, layout: &Layout) {
    for y in 0..layout.shore {
        stage.dash(0, y, layout.width, band(layout, y, 0));
    }
}

const STARS: i32 = 64;
/// Free sky around the moon.
const MOON_GAP: i32 = 9;
/// A star goes out this far above a ridge.
const RIDGE_GAP: i32 = 2;

#[derive(Debug)]
struct Star {
    x: i32,
    y: i32,
    /// Changes of brightness per second, and where in the cycle it starts.
    pace: f64,
    phase: f64,
    color: Rgb,
    rays: bool,
}

#[derive(Debug)]
pub struct Stars(Vec<Star>);

impl Stars {
    pub fn new(layout: &Layout, far_top: &[i32]) -> Self {
        let star = |i| {
            let size = noise(i, 4);
            let x = (noise(i, 1) * f64::from(layout.width)).floor() as i32;
            let y = (noise(i, 2) * f64::from(layout.shore) * 0.62).floor() as i32;
            let rays = size > 0.92 && x > 1 && x < layout.width - 2;
            Star {
                x,
                y: if rays { y.max(1) } else { y },
                pace: 1.3 * (0.5 + noise(i, 3)),
                phase: size * 9.0,
                color: match size {
                    s if s > 0.8 => color::STAR_WARM,
                    s if s > 0.45 => color::STAR_BRIGHT,
                    _ => color::STAR_FAINT,
                },
                rays,
            }
        };
        let visible = |star: &Star| {
            !under_text(layout, star.x, star.y + i32::from(star.rays))
                && star.y < far_top[star.x as usize] - RIDGE_GAP
        };
        Self((0..STARS).map(star).filter(visible).collect())
    }

    /// `ridge` is the height of the near ridge per column.
    pub fn draw(
        &self,
        stage: &mut Stage,
        layout: &Layout,
        moon_y: i32,
        time: f64,
        ridge: impl Fn(i32) -> i32,
    ) {
        let near_moon = (layout.moon_radius + MOON_GAP).pow(2);
        for star in &self.0 {
            let from_moon = (star.x - layout.moon_x).pow(2) + (star.y - moon_y).pow(2);
            if from_moon < near_moon || star.y >= ridge(star.x) - RIDGE_GAP {
                continue;
            }
            star.draw(stage, time);
        }
    }
}

impl Star {
    fn draw(&self, stage: &mut Stage, time: f64) {
        /// One change in so many is a blink.
        const BLINK: i64 = 7;
        let blinks = (time * self.pace + self.phase).floor() as i64 % BLINK == 0;
        let steady = self.color == color::STAR_WARM;
        stage.dash(self.x, self.y, 1, if blinks && !steady { color::STAR_BLINK } else { self.color });
        if self.rays {
            let ray = if blinks { color::RAY_BLINK } else { color::RAY };
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                stage.dash(self.x + dx, self.y + dy, 1, ray);
            }
        }
    }
}

/// The large digits with their sentence, and the readings on the right.
fn under_text(layout: &Layout, x: i32, y: i32) -> bool {
    (x < 112 && y > 3 && y < 20) || (x > layout.width - 70 && y > 6 && y < 17)
}

struct Cloud {
    /// Where it starts and how high it floats, as a share of the scene.
    x: f64,
    y: f64,
    shape: &'static [&'static str],
}

#[rustfmt::skip]
const CLOUDS: [Cloud; 3] = [
    Cloud {
        x: 0.52,
        y: 0.4,
        shape: &[
            ".....ooooo........oo....",
            "..ooooooooooo..ooooooo..",
            "ooo....oooooooooo...oooo",
            "...ooooo......ooooo.....",
        ],
    },
    Cloud {
        x: 0.18,
        y: 0.35,
        shape: &[
            "....oooo......",
            ".ooooooooooo..",
            "oo...ooo..oooo",
        ],
    },
    Cloud {
        x: 0.8,
        y: 0.36,
        shape: &[
            "......ooooooo.......",
            "..ooooooooooooooo...",
            "ooooo....oooo...oooo",
        ],
    },
];

/// In front of the moon, behind the mountains.
pub fn draw_clouds(stage: &mut Stage, layout: &Layout, time: f64) {
    /// Dots per second.
    const WIND: f64 = 0.6;
    /// How long a cloud stays away, in dots, before it returns on the left.
    const PAUSE: i32 = 20;
    let drift = (time * WIND + 1e-6).floor() as i64;
    for cloud in &CLOUDS {
        let shape = cloud.shape;
        let length = shape[0].len() as i32;
        let lap = i64::from(layout.width + length + PAUSE);
        let start = (f64::from(layout.width) * cloud.x).floor() as i64;
        let x = ((start + drift) % lap) as i32 - length;
        let y = round(f64::from(layout.height) * cloud.y);
        stage.dots(x, y, length, shape.len() as i32, |i, j| {
            let (i, j) = (i as usize, j as usize);
            let puff = |row: usize| shape[row].as_bytes()[i] == b'o';
            let covered = j > 0 && puff(j - 1);
            puff(j).then_some(if covered { color::CLOUD_BASE } else { color::CLOUD_TOP })
        });
    }
}
