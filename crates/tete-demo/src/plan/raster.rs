//! Anti-aliased strokes on a sheet that is measured in units of its own.

use std::ops::Range;

use tete_core::Sketch;

/// Larger than any preview a terminal can show.
const MAX_SIDE: u32 = 4096;
/// The length of the straight pieces a curve is made of, in pixels.
const CHORD: f32 = 2.5;

pub type Point = (f32, f32);
/// Left, top, right, bottom.
pub type Rect = [f32; 4];

#[derive(Debug, Clone, Copy)]
pub enum Paint {
    /// Ink of this strength, from 0 to 1. The strongest stroke wins.
    Ink(f32),
    /// Rubs out what was there.
    Paper,
}

pub struct Raster {
    width: usize,
    height: usize,
    ink: Vec<f32>,
    /// Pixels per unit.
    scale: f32,
    margin: Point,
}

impl Raster {
    /// The sheet is shown as large as it fits into the picture, in the middle.
    pub fn new(width: u32, height: u32, sheet: Point) -> Self {
        let (width, height) = (width.min(MAX_SIDE) as usize, height.min(MAX_SIDE) as usize);
        let scale = (width as f32 / sheet.0).min(height as f32 / sheet.1);
        let margin = ((width as f32 - sheet.0 * scale) / 2.0, (height as f32 - sheet.1 * scale) / 2.0);
        Self { width, height, ink: vec![0.0; width * height], scale, margin }
    }

    /// A stroke width in whole pixels, never less than one.
    pub fn weight(&self, units: f32) -> f32 {
        (units * self.scale).round().max(1.0)
    }

    /// A straight stroke `weight` pixels wide whose ends reach `reach` pixels past
    /// the points. Level and upright strokes are moved onto whole pixels, which
    /// keeps them sharp.
    pub fn line(&mut self, from: Point, to: Point, weight: f32, reach: f32, paint: Paint) {
        let (mut start, mut end) = (self.place(from), self.place(to));
        if from.0 == to.0 || from.1 == to.1 {
            let snap = |v: f32| (v - weight / 2.0).round() + weight / 2.0;
            start = (snap(start.0), snap(start.1));
            end = (snap(end.0), snap(end.1));
        }
        self.segment(start, end, weight, reach, paint);
    }

    /// A piece of an ellipse. Angles are in radians, clockwise from the right.
    pub fn arc(&mut self, centre: Point, radii: Point, start: f32, sweep: f32, weight: f32, paint: Paint) {
        let length = radii.0.max(radii.1) * self.scale * sweep.abs();
        let pieces = (length / CHORD).ceil().max(4.0) as u32;
        let at = |piece: u32| {
            let angle = start + sweep * piece as f32 / pieces as f32;
            self.place((centre.0 + radii.0 * angle.cos(), centre.1 + radii.1 * angle.sin()))
        };
        let points: Vec<Point> = (0..=pieces).map(at).collect();
        for pair in points.windows(2) {
            self.segment(pair[0], pair[1], weight, 0.5, paint);
        }
    }

    /// A solid rectangle on whole pixels, at least one of them.
    pub fn fill(&mut self, [left, top, right, bottom]: Rect, paint: Paint) {
        let (x0, y0) = self.place((left, top));
        let (x1, y1) = self.place((right, bottom));
        let (x0, y0) = (x0.round(), y0.round());
        let far = (x1.round().max(x0 + 1.0), y1.round().max(y0 + 1.0));
        self.cover((x0, y0), far, paint, |_, _| 1.0);
    }

    pub fn into_sketch(self) -> Sketch {
        Sketch {
            width: self.width as u32,
            height: self.height as u32,
            ink: self.ink.iter().map(|&ink| (ink * 255.0).round() as u8).collect(),
        }
    }

    fn place(&self, (x, y): Point) -> Point {
        (self.margin.0 + x * self.scale, self.margin.1 + y * self.scale)
    }

    fn segment(&mut self, start: Point, end: Point, weight: f32, reach: f32, paint: Paint) {
        let (dx, dy) = (end.0 - start.0, end.1 - start.1);
        let length = dx.hypot(dy);
        if length <= 0.0 {
            return;
        }
        let (ux, uy) = (dx / length, dy / length);
        let half = weight / 2.0;
        let pad = half + reach + 1.0;
        let low = (start.0.min(end.0) - pad, start.1.min(end.1) - pad);
        let high = (start.0.max(end.0) + pad, start.1.max(end.1) + pad);
        self.cover(low, high, paint, |x, y| {
            let (px, py) = (x - start.0, y - start.1);
            let along = px * ux + py * uy;
            let across = (py * ux - px * uy).abs();
            let side = (half + 0.5 - across).clamp(0.0, 1.0);
            let ends = ((along + reach).min(length + reach - along) + 0.5).clamp(0.0, 1.0);
            side * ends
        });
    }

    /// Paints the pixels between two corners, each as much as `covered` says
    /// for its centre.
    fn cover(&mut self, low: Point, high: Point, paint: Paint, covered: impl Fn(f32, f32) -> f32) {
        let span = |from: f32, to: f32, limit: usize| -> Range<usize> {
            from.floor().max(0.0) as usize..(to.ceil().max(0.0) as usize).min(limit)
        };
        for y in span(low.1, high.1, self.height) {
            for x in span(low.0, high.0, self.width) {
                let share = covered(x as f32 + 0.5, y as f32 + 0.5);
                let ink = &mut self.ink[y * self.width + x];
                *ink = match paint {
                    Paint::Ink(strength) => ink.max(strength * share),
                    Paint::Paper => *ink * (1.0 - share),
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: Paint = Paint::Ink(1.0);

    fn rows(sketch: &Sketch) -> Vec<&[u8]> {
        sketch.ink.chunks(sketch.width as usize).collect()
    }

    #[test]
    fn a_level_line_is_sharp_and_stays_in_its_row() {
        let mut pen = Raster::new(8, 5, (8.0, 5.0));
        pen.line((1.0, 2.3), (6.0, 2.3), 1.0, 0.5, BLACK);
        let sketch = pen.into_sketch();
        assert_eq!(rows(&sketch)[2], [0, 255, 255, 255, 255, 255, 255, 0]);
        assert_eq!(sketch.ink.iter().filter(|&&ink| ink > 0).count(), 6);
    }

    #[test]
    fn a_slanted_line_is_softened() {
        let mut pen = Raster::new(9, 9, (9.0, 9.0));
        pen.line((0.0, 1.0), (9.0, 6.0), 1.0, 0.0, BLACK);
        assert!(pen.into_sketch().ink.iter().any(|&ink| ink > 0 && ink < 255));
    }

    #[test]
    fn paper_rubs_out_and_the_strongest_ink_wins() {
        let mut pen = Raster::new(4, 4, (4.0, 4.0));
        pen.fill([0.0, 0.0, 4.0, 4.0], Paint::Ink(0.5));
        pen.fill([0.0, 0.0, 4.0, 1.0], BLACK);
        pen.fill([0.0, 0.0, 4.0, 2.0], Paint::Ink(0.2));
        pen.fill([0.0, 3.0, 4.0, 4.0], Paint::Paper);
        let sketch = pen.into_sketch();
        assert_eq!(rows(&sketch).iter().map(|row| row[0]).collect::<Vec<_>>(), [255, 128, 128, 0]);
    }

    #[test]
    fn the_sheet_sits_in_the_middle_of_a_wider_picture() {
        let mut pen = Raster::new(12, 4, (4.0, 4.0));
        pen.fill([0.0, 0.0, 4.0, 4.0], BLACK);
        assert_eq!(rows(&pen.into_sketch())[0], [0, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0]);
    }
}
