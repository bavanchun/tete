//! The pieces that all screens are built from.

pub mod bar;
pub mod button;
pub mod footer;
pub mod header;
pub mod panel;
pub mod row;
pub mod toast;

use tete_core::Lang;
use tete_ui::canvas::Pen;
use tete_ui::{Canvas, Motion, Rect, text};

use crate::acts::Spot;

/// Everything that drawing needs apart from the state.
pub struct Ui<'a> {
    pub canvas: &'a mut Canvas,
    pub motion: &'a mut Motion,
    pub lang: Lang,
    /// The cell under the mouse.
    pub hover: Option<(i32, i32)>,
    spots: &'a mut Vec<(Rect, Spot)>,
    /// What was written, so that tests can see whether it is still readable.
    #[cfg(test)]
    pub written: Vec<(i32, i32, String)>,
}

impl<'a> Ui<'a> {
    pub fn new(
        canvas: &'a mut Canvas,
        motion: &'a mut Motion,
        spots: &'a mut Vec<(Rect, Spot)>,
        lang: Lang,
        hover: Option<(i32, i32)>,
    ) -> Self {
        spots.clear();
        Self {
            canvas,
            motion,
            lang,
            hover,
            spots,
            #[cfg(test)]
            written: Vec::new(),
        }
    }

    /// Writes from `x` and returns the column after the text.
    pub fn put(&mut self, x: i32, y: i32, line: &str, pen: impl Into<Pen>) -> i32 {
        #[cfg(test)]
        self.written.push((x, y, line.to_owned()));
        self.canvas.put(x, y, line, pen)
    }

    /// Writes so that the text ends just before `x`.
    pub fn right(&mut self, x: i32, y: i32, line: &str, pen: impl Into<Pen>) {
        self.put(x - text::width(line), y, line, pen);
    }

    /// Writes wrapped lines and returns the row after the last one.
    pub fn paragraph(&mut self, x: i32, y: i32, line: &str, max: i32, pen: impl Into<Pen>) -> i32 {
        let pen = pen.into();
        let lines = text::wrap(line, max);
        for (line, y) in lines.iter().zip(y..) {
            self.put(x, y, line, pen);
        }
        y + lines.len() as i32
    }

    /// Paints over whatever was there, which also ends its life for the mouse.
    pub fn cover(&mut self) {
        self.spots.clear();
        self.canvas.remove_picture();
        #[cfg(test)]
        self.written.clear();
    }

    /// Makes a part of the screen clickable. Later ones lie on top.
    pub fn spot(&mut self, area: Rect, spot: Spot) {
        self.spots.push((area, spot));
    }

    pub fn hovers(&self, area: Rect) -> bool {
        self.hover.is_some_and(|(x, y)| area.contains(x, y))
    }
}

/// Shortens at the start, for text that grows at the end.
pub fn cut_start(line: &str, max: i32) -> String {
    let line = text::compose(line);
    if text::width(&line) <= max {
        return line.into_owned();
    }
    let mut start = line.len();
    let mut used = 1;
    for (at, c) in line.char_indices().rev() {
        used += text::cells(c);
        if used > max {
            break;
        }
        start = at;
    }
    format!("…{}", &line[start..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_of_a_search_stays_visible() {
        assert_eq!(cut_start("nhà 5 tầng", 20), "nhà 5 tầng");
        assert_eq!(cut_start("nhà 5 tầng", 5), "…tầng");
        assert!(text::width(&cut_start("日本語の名前", 6)) <= 6);
    }
}
