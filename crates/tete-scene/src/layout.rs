//! Where things stand. All positions count dots from the top left of the scene.

use tete_ui::canvas::{DOTS_X, DOTS_Y};

/// Below this height there is no room for the house and the boat.
const ROOMY: i32 = 44;
/// Narrower scenes push the moon to the right, away from the large digits.
const NARROW: i32 = 200;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    pub moon_x: i32,
    pub moon_radius: i32,
    /// First row of the bank, where the ridge ends.
    pub shore: i32,
    /// Foot of the near ridge when the CPU is idle.
    pub ridge_foot: i32,
    /// How far the ridge rises above its foot at full load.
    pub ridge_rise: f64,
}

impl Layout {
    pub fn new(columns: i32, rows: i32) -> Self {
        let (width, height) = (columns * DOTS_X, rows * DOTS_Y);
        let part = |of: i32, share: f64| round(f64::from(of) * share);
        let shore = part(height, 0.63);
        Self {
            width,
            height,
            moon_x: part(width, if width < NARROW { 0.67 } else { 0.6 }),
            moon_radius: part(height, 0.265).min(13),
            shore,
            ridge_foot: shore - part(height, 0.1),
            ridge_rise: f64::from(height) * 0.32,
        }
    }

    pub const fn rows(&self) -> i32 {
        self.height / DOTS_Y
    }

    /// The centre of the moon. It climbs from behind the mountains.
    pub fn moon_y(&self, risen: f32) -> i32 {
        self.moon_radius + 2 + round(f64::from(1.0 - risen) * f64::from(self.height) * 0.66)
    }

    /// First row of the water, for a share of memory from 0 to 1.
    pub fn water(&self, memory: f32) -> i32 {
        /// The share of the bank that an empty lake leaves dry.
        const DRY: f64 = 0.62;
        let room = (self.height - self.shore - 5).max(0);
        let dry = f64::from(room) * DRY * (1.0 - f64::from(memory));
        (self.shore + 2 + round(dry)).min(self.height)
    }

    pub const fn roomy(&self) -> bool {
        self.height >= ROOMY
    }

    pub fn house_x(&self) -> i32 {
        round(f64::from(self.width) * 0.23)
    }

    pub fn boat_x(&self) -> i32 {
        round(f64::from(self.width) * 0.36)
    }
}

/// Halves go up, also below zero, so that shapes keep their form when they move.
pub fn round(value: f64) -> i32 {
    (value + 0.5).floor() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lake_rises_with_memory_and_stays_below_the_shore() {
        for rows in 1..40 {
            let layout = Layout::new(120, rows);
            let levels: Vec<_> = (0..=20).map(|i| layout.water(i as f32 / 20.0)).collect();
            assert!(levels.windows(2).all(|pair| pair[1] <= pair[0]), "{rows} rows: {levels:?}");
            assert!(
                levels.iter().all(|&y| y > layout.shore && y <= layout.height),
                "{rows} rows: {levels:?}"
            );
        }
        let layout = Layout::new(120, 16);
        assert!(layout.water(0.9) < layout.water(0.3));
    }

    #[test]
    fn the_moon_climbs() {
        let layout = Layout::new(120, 16);
        assert!(layout.moon_y(0.0) > layout.shore);
        assert_eq!(layout.moon_y(1.0), layout.moon_radius + 2);
    }
}
