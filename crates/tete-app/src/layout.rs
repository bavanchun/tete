//! Where things go, as a function of the window size alone.
//!
//! The state needs the same numbers as the drawing code, to keep the cursor in
//! view, so both ask here.

use tete_ui::Rect;
use tete_ui::raster::{CELL_H, CELL_W};

pub const MIN_WIDTH: i32 = 80;
pub const MIN_HEIGHT: i32 = 24;

/// On very wide windows the text keeps this width and sits in the middle.
const MAX_WIDTH: i32 = 176;
/// Narrower than this, a list and its details do not fit side by side.
const SIDE_BY_SIDE: i32 = 100;
/// A paragraph wider than this is tiring to read.
const MAX_SIDE: i32 = 68;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// The column that holds all text, from the first row to the last.
    pub frame: Rect,
    /// First row below the tabs.
    pub top: i32,
    /// First row that belongs to the messages and the key hints.
    pub bottom: i32,
}

/// A list screen: the rows on the left, the details on the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    pub list: Rect,
    /// Where the scroll bar goes.
    pub bar: i32,
    pub side: Option<Rect>,
}

/// The rows of the Health screen and its columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthParts {
    pub scene: Rect,
    pub issues: Rect,
    pub facts: Rect,
    /// Rows from a heading to its list. Low windows have none to spare.
    pub lead: i32,
}

impl Layout {
    pub fn new((width, height): (i32, i32)) -> Self {
        let w = width.min(MAX_WIDTH);
        Self { frame: Rect::new((width - w) / 2, 0, w, height), top: 2, bottom: height - 2 }
    }

    pub const fn fits((width, height): (i32, i32)) -> bool {
        width >= MIN_WIDTH && height >= MIN_HEIGHT
    }

    pub const fn wide(&self) -> bool {
        self.frame.w >= SIDE_BY_SIDE
    }

    /// Is there enough height for the roomy form of dialogs?
    pub const fn tall(&self) -> bool {
        self.frame.h >= 28
    }

    /// Cleanup and Startup.
    pub fn split(&self) -> Split {
        let side = match self.frame.w {
            w if w < SIDE_BY_SIDE => 0,
            w if w < 112 => 38,
            w => (w * 38 / 100).min(MAX_SIDE),
        };
        self.divide(side)
    }

    /// Drawings, where the details hold a picture and need more room.
    pub fn drawings(&self) -> Split {
        let side = if self.wide() { (self.frame.w * 2 / 5).clamp(42, MAX_SIDE + 4) } else { 0 };
        self.divide(side)
    }

    fn divide(&self, side: i32) -> Split {
        let frame = self.frame;
        let (y, h) = (self.top + 1, self.bottom - self.top - 1);
        let taken = if side > 0 { side + 7 } else { 6 };
        Split {
            list: Rect::new(frame.x + 3, y, frame.w - taken, h),
            bar: frame.right() - 1 - if side > 0 { side + 3 } else { 0 },
            side: (side > 0).then(|| Rect::new(frame.right() - side - 2, y, side, h - 1)),
        }
    }

    /// The details when they take the place of the list.
    pub fn sheet(&self) -> Rect {
        let y = self.top + 1;
        Rect::new(self.frame.x + 2, y, self.frame.w - 4, self.bottom - 1 - y)
    }

    /// The part of the details that shows a drawing.
    pub fn paper(&self, details: Rect) -> Rect {
        /// Rows below the paper for the name and the facts.
        const FACTS: i32 = 11;
        let w = details.w - 6;
        // A cell is twice as high as it is wide, so this is a square at most.
        let h = (w / 2).min(details.h - FACTS).max(6);
        Rect::new(details.x + 3, details.y + 1, w, h)
    }

    pub fn health(&self) -> HealthParts {
        /// Rows below the scene that the lists need.
        const LISTS: i32 = 14;
        let frame = self.frame;
        let rows = self.bottom - self.top;
        let scene = if self.tall() { (rows - LISTS).clamp(12, 18.max(rows * 2 / 5)) } else { 10 };
        let y = self.top + scene + 1;
        let middle = frame.w * 55 / 100;
        let right = middle + 4;
        HealthParts {
            scene: Rect::new(0, self.top, frame.w + 2 * frame.x, scene),
            issues: Rect::new(frame.x + 3, y, middle - 4, self.bottom - y),
            facts: Rect::new(frame.x + right, y, frame.w - right - 3, self.bottom - y),
            lead: if self.tall() { 2 } else { 1 },
        }
    }
}

/// The largest preview that a sheet of paper can use, in pixels.
pub fn preview_pixels(paper: Rect) -> (u32, u32) {
    let (w, h) = (paper.w.max(0) as u32 * CELL_W, paper.h.max(0) as u32 * CELL_H);
    // A margin all around, as on a real sheet.
    (w * 92 / 100, h * 90 / 100)
}

/// Moves a window of `rows` lines as little as possible so that it shows the
/// lines from `first` to `last`.
pub fn keep_visible(top: usize, first: usize, last: usize, rows: usize, count: usize) -> usize {
    let top = top.min(first);
    let top = if last >= top + rows { last + 1 - rows.max(1) } else { top };
    top.min(count.saturating_sub(rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_stays_inside_the_window_at_every_size() {
        for w in MIN_WIDTH..=240 {
            for h in MIN_HEIGHT..=60 {
                let layout = Layout::new((w, h));
                for split in [layout.split(), layout.drawings()] {
                    assert!(split.list.x >= 0 && split.list.w > 40, "{w}x{h}");
                    let side = split.side.unwrap_or(layout.sheet());
                    assert!(side.right() <= w && side.bottom() < h, "{w}x{h}");
                    let paper = layout.paper(side);
                    assert!(paper.bottom() < side.bottom(), "{w}x{h}");
                }
                let health = layout.health();
                assert!(health.facts.right() < w && health.issues.h >= 9, "{w}x{h}");
            }
        }
    }

    #[test]
    fn scrolling_moves_as_little_as_possible() {
        assert_eq!(keep_visible(0, 3, 3, 5, 20), 0);
        assert_eq!(keep_visible(0, 5, 5, 5, 20), 1);
        assert_eq!(keep_visible(9, 4, 4, 5, 20), 4);
        assert_eq!(keep_visible(9, 9, 9, 5, 10), 5);
        assert_eq!(keep_visible(3, 0, 0, 5, 0), 0);
    }
}
