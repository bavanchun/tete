//! Pictures in real pixels, for terminals that can show them.

use tete_core::Sketch;

use crate::color::{self, Rgb};

/// Terminals agree on this virtual size of a cell when they place pictures.
pub const CELL_W: u32 = 10;
pub const CELL_H: u32 = 20;

/// Steps between paper and the strongest line.
const SHADES: usize = 48;

/// A picture with a small palette, rows from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub palette: Vec<Rgb>,
    pub pixels: Vec<u8>,
}

impl Raster {
    /// A sheet of drawing paper with `sketch` centred on it at its own size.
    pub fn sheet(cols: i32, rows: i32, sketch: Option<&Sketch>) -> Self {
        let (width, height) = (cols.max(0) as u32 * CELL_W, rows.max(0) as u32 * CELL_H);
        let grid = color::PAPER.mix(color::TEAL, 0.26);
        let mut palette = vec![grid];
        palette.extend((0..SHADES).map(|i| ink(i as f32 / (SHADES - 1) as f32)));
        let mut sheet = Self { width, height, palette, pixels: Vec::new() };
        sheet.pixels = (0..width * height)
            .map(|i| {
                let (x, y) = (i % width, i / width);
                let on_grid = (x > 0 && x % CELL_H == 0) || (y > 0 && y % CELL_H == 0);
                u8::from(!on_grid)
            })
            .collect();
        if let Some(sketch) = sketch {
            sheet.draw(sketch);
        }
        sheet
    }

    fn draw(&mut self, sketch: &Sketch) {
        /// Below this the paper and its grid stay visible.
        const FAINT: u8 = 10;
        let (w, h) = (sketch.width.min(self.width), sketch.height.min(self.height));
        let (left, top) = ((self.width - w) / 2, (self.height - h) / 2);
        for y in 0..h {
            for x in 0..w {
                let ink = sketch.ink[(y * sketch.width + x) as usize];
                if ink >= FAINT {
                    let shade = usize::from(ink) * (SHADES - 1) / 255;
                    self.pixels[((top + y) * self.width + left + x) as usize] = 1 + shade as u8;
                }
            }
        }
    }

    pub fn color(&self, x: u32, y: u32) -> Rgb {
        self.palette[usize::from(self.pixels[(y * self.width + x) as usize])]
    }
}

/// From paper through the glow of the lake to moonlight.
fn ink(t: f32) -> Rgb {
    if t < 0.5 {
        color::PAPER.mix(color::GLOW, t * 1.8)
    } else {
        color::PAPER.mix(color::GLOW, 0.9).mix(color::MOON, (t - 0.5) * 1.8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sketch_sits_in_the_middle_of_the_sheet() {
        let sketch = Sketch { width: 2, height: 1, ink: vec![255, 0] };
        let sheet = Raster::sheet(3, 1, Some(&sketch));
        assert_eq!((sheet.width, sheet.height), (30, 20));
        assert_eq!(sheet.color(14, 9), ink(1.0));
        assert_eq!(sheet.color(15, 9), color::PAPER);
        assert_eq!(sheet.color(20, 9), sheet.palette[0]);
    }

    #[test]
    fn a_sketch_that_is_too_large_is_cropped() {
        let sketch = Sketch { width: 100, height: 100, ink: vec![255; 10_000] };
        let sheet = Raster::sheet(2, 2, Some(&sketch));
        assert_eq!(sheet.pixels.len(), 20 * 40);
    }

    #[test]
    fn an_empty_area_is_fine() {
        assert!(Raster::sheet(0, 5, None).pixels.is_empty());
    }
}
