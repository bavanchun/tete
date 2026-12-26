//! The part of the canvas that belongs to the scene.

use tete_ui::canvas::DOTS_Y;
use tete_ui::{Canvas, Rgb};

/// Counts dots from the top left of the scene and never paints outside of it.
pub struct Stage<'a> {
    canvas: &'a mut Canvas,
    top: i32,
    height: i32,
}

impl<'a> Stage<'a> {
    pub fn new(canvas: &'a mut Canvas, top: i32, rows: i32) -> Self {
        Self { canvas, top: top * DOTS_Y, height: rows * DOTS_Y }
    }

    pub fn dots(&mut self, x: i32, y: i32, w: i32, h: i32, paint: impl Fn(i32, i32) -> Option<Rgb>) {
        let hidden = (-y).max(0);
        let h = h.min(self.height - y) - hidden;
        self.canvas.dots(x, self.top + y + hidden, w, h, |i, j, _| paint(i, j + hidden));
    }

    pub fn dash(&mut self, x: i32, y: i32, w: i32, color: Rgb) {
        self.dots(x, y, w, 1, |_, _| Some(color));
    }

    /// See [`Canvas::sprite`].
    pub fn sprite(&mut self, x: i32, y: i32, rows: &[&str], ink: impl Fn(u8) -> Option<Rgb>, flip: bool) {
        let w = rows.first().map_or(0, |row| row.len()) as i32;
        self.dots(x, y, w, rows.len() as i32, |i, j| {
            let i = if flip { w - 1 - i } else { i };
            ink(rows[j as usize].as_bytes()[i as usize])
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_leaves_the_scene() {
        const RED: Rgb = Rgb(255, 0, 0);
        let mut canvas = Canvas::new(4, 5);
        let blank = canvas.clone();
        Stage::new(&mut canvas, 1, 2).dots(-3, -9, 99, 99, |_, _| Some(RED));
        for x in 0..4 {
            for (y, inside) in [(0, false), (1, true), (2, true), (3, false), (4, false)] {
                assert_eq!(canvas.cell(x, y) != blank.cell(x, y), inside, "{x} {y}");
            }
        }
    }

    #[test]
    fn a_shape_that_starts_above_keeps_its_rows() {
        let mut canvas = Canvas::new(1, 1);
        let ink = |c: u8| (c != b'.').then_some(Rgb(c, 0, 0));
        Stage::new(&mut canvas, 0, 1).sprite(0, -1, &["ab", "cd", "ef"], ink, true);
        let tile = canvas.tile(0, 0).copied().unwrap();
        assert_eq!(tile[..4], b"dcfe".map(|c| Rgb(c, 0, 0)));
    }
}
