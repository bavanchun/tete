//! The near ridge: CPU load, newest on the right.

use tete_ui::Rgb;

use crate::layout::{Layout, round};
use crate::noise::pick;
use crate::palette::RIDGE;
use crate::stage::Stage;

/// Columns beyond each edge, so that slopes at the edge have a neighbour.
const MARGIN: i32 = 4;
/// Dots per value.
const STRIDE: f64 = 2.0;
/// Over so many of the oldest values the ridge rises out of the shore.
const RAMP: f64 = 5.0;
/// Seconds between two values.
const PERIOD: f64 = 0.5;

/// How far the ridge has moved on since the newest value, in values. It moves
/// one dot at a time.
pub fn progress(sample_age: f64) -> f64 {
    ((sample_age / PERIOD * STRIDE).floor() / STRIDE).clamp(0.0, 1.0)
}

/// Seconds until the ridge moves by itself. The next step after that comes
/// with the next value.
pub fn next_move(sample_age: f64) -> Option<f64> {
    let wait = PERIOD / STRIDE - sample_age;
    (wait > 0.0).then_some(wait)
}

/// The height of the ridge per column.
#[derive(Debug, Default)]
pub struct Ridge {
    crest: Vec<i32>,
}

impl Ridge {
    pub fn update(&mut self, layout: &Layout, cpu: &[f32], progress: f64) {
        self.crest.clear();
        let newest = cpu.len() as f64 - 2.0;
        self.crest.extend((-MARGIN..layout.width + MARGIN).map(|x| {
            let at = newest - f64::from(layout.width - 1 - x) / STRIDE;
            crest(layout, at, smooth(cpu, at + progress))
        }));
    }

    pub fn top(&self, x: i32) -> i32 {
        let last = self.crest.len() as i32 - 1;
        self.crest[(x + MARGIN).clamp(0, last) as usize]
    }

    pub fn draw(&self, stage: &mut Stage, layout: &Layout) {
        let highest = self.crest.iter().copied().min().unwrap_or(layout.shore);
        stage.dots(0, highest, layout.width, layout.shore - highest, |x, j| {
            let deep = highest + j - self.top(x);
            (deep >= 0).then(|| self.shade(layout, x, deep))
        });
    }

    /// `deep` counts dots below the crest.
    fn shade(&self, layout: &Layout, x: i32, deep: i32) -> Rgb {
        if deep == 0 {
            return RIDGE[0];
        }
        let to_moon = if x < layout.moon_x { 1 } else { -1 };
        // Light and folds run down the slope at an angle, away from the moon.
        let source = x - round(f64::from(deep) * 0.7) * to_moon;
        let slope = (self.top(source - 2) - self.top(source + 2)) * to_moon;
        if slope >= 0 && deep < if slope > 0 { 5 } else { 3 } {
            return RIDGE[1];
        }
        if slope > 1 {
            return RIDGE[2];
        }
        // The folds on both sides of the moon mirror each other.
        let across = (source - layout.moon_x) * to_moon * 2 + deep * 3 + (deep >> 2);
        RIDGE[if is_fold(across, deep) { 4 } else { 3 }]
    }
}

/// Folds are dark lines that end at different depths, so that a high slope
/// does not look like wallpaper.
fn is_fold(across: i32, deep: i32) -> bool {
    const SPACING: i32 = 13;
    const WIDTH: i32 = 3;
    const SHORTEST: i32 = 8;
    const LONGEST: i32 = 30;
    across.rem_euclid(SPACING) < WIDTH
        && (deep < SHORTEST || deep < SHORTEST + pick(across.div_euclid(SPACING), 81, LONGEST - SHORTEST))
}

/// Without a value there is no mountain yet.
fn crest(layout: &Layout, at: f64, load: f64) -> i32 {
    if at < 0.0 {
        return layout.shore;
    }
    let grown = ((at + 2.0) / RAMP).min(1.0);
    let rise = round(layout.ridge_rise * (load / 100.0).powf(0.85) * grown);
    let sunk = (1.0 - (at + 1.0) / RAMP).max(0.0) * f64::from(layout.shore - layout.ridge_foot);
    layout.ridge_foot - rise + round(sunk)
}

/// The load around a position between two values, in percent.
fn smooth(cpu: &[f32], at: f64) -> f64 {
    let value = |i: f64| {
        if i < 0.0 {
            return 0.0;
        }
        let value = cpu.get(i as usize).or(cpu.last()).copied().unwrap_or(0.0);
        f64::from(value).clamp(0.0, 100.0)
    };
    let between = |at: f64| {
        let i = at.floor();
        value(i) + (value(i + 1.0) - value(i)) * (at - i)
    };
    (between(at - 1.0) + 2.0 * between(at) + between(at + 1.0)) / 4.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ridge(layout: &Layout, cpu: &[f32], progress: f64) -> Ridge {
        let mut ridge = Ridge::default();
        ridge.update(layout, cpu, progress);
        ridge
    }

    #[test]
    fn it_never_leaves_its_band() {
        for rows in 1..30 {
            let layout = Layout::new(60, rows);
            let highest = layout.ridge_foot - round(layout.ridge_rise);
            for load in [-50.0, 0.0, 40.0, 100.0, 900.0, f32::NAN, f32::INFINITY] {
                for count in [0, 1, 2, 7, 200] {
                    let ridge = ridge(&layout, &vec![load; count], 0.5);
                    assert!(
                        ridge.crest.iter().all(|&y| y >= highest.max(0) && y <= layout.shore),
                        "{rows} rows, {count} values of {load}"
                    );
                }
            }
        }
    }

    #[test]
    fn more_load_is_a_higher_ridge() {
        let layout = Layout::new(60, 16);
        let top = |load| ridge(&layout, &[load; 100], 0.0).top(60);
        assert!(top(90.0) < top(30.0) && top(30.0) < top(2.0));
    }

    #[test]
    fn a_new_value_continues_the_movement() {
        let layout = Layout::new(60, 16);
        let mut cpu: Vec<f32> = (0..100).map(|i| (i * 37 % 100) as f32).collect();
        let before = ridge(&layout, &cpu, progress(PERIOD));
        cpu.push(55.0);
        let after = ridge(&layout, &cpu, progress(0.0));
        // Only the newest end may still change its height.
        assert!((0..layout.width - 4).all(|x| before.top(x) == after.top(x)));
    }

    #[test]
    fn it_moves_in_dots_and_stops_when_values_stop() {
        assert_eq!([0.0, 0.2, 0.25, 0.4, 0.5, 9.0].map(progress), [0.0, 0.0, 0.5, 0.5, 1.0, 1.0]);
        assert_eq!(next_move(0.0), Some(0.25));
        assert_eq!(next_move(0.25), None);
    }
}
