//! The grid that every screen draws on.
//!
//! A cell holds either a character or a tile of 2 × 4 square dots, each with a
//! colour of its own. Dots are what the scenery is made of. A terminal that can
//! show pictures gets them exactly; any other gets the nearest half blocks.

use std::sync::Arc;

use crate::color::{self, Rgb};
use crate::geometry::Rect;
use crate::raster::Raster;
use crate::text;

/// Dots per cell, across and down.
pub const DOTS_X: i32 = 2;
pub const DOTS_Y: i32 = 4;
pub type Tile = [Rgb; (DOTS_X * DOTS_Y) as usize];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Char(char),
    /// The right half of a wide character.
    Tail,
    /// Look the colours up with [`Canvas::tile`].
    Dots,
    /// Covered by a picture.
    Picture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub glyph: Glyph,
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
}

impl Cell {
    const fn blank(bg: Rgb) -> Self {
        Self { glyph: Glyph::Char(' '), fg: color::INK, bg, bold: false }
    }
}

/// How text is written. Without a background it keeps what is underneath.
#[derive(Debug, Clone, Copy)]
pub struct Pen {
    fg: Rgb,
    bg: Option<Rgb>,
    bold: bool,
}

impl Pen {
    pub const fn new(fg: Rgb) -> Self {
        Self { fg, bg: None, bold: false }
    }

    pub const fn on(self, bg: Rgb) -> Self {
        Self { bg: Some(bg), ..self }
    }

    pub const fn bold(self) -> Self {
        Self { bold: true, ..self }
    }

    pub const fn bold_if(self, bold: bool) -> Self {
        Self { bold, ..self }
    }
}

impl From<Rgb> for Pen {
    fn from(fg: Rgb) -> Self {
        Self::new(fg)
    }
}

/// A picture and the cells it covers.
#[derive(Debug, Clone)]
pub struct Placed {
    pub area: Rect,
    pub raster: Arc<Raster>,
    /// How many rows of cells are visible so far, from the top.
    pub rows: i32,
}

/// A copy of an area, to be put back later in the same frame.
pub struct Patch {
    area: Rect,
    cells: Vec<Cell>,
    tiles: Vec<Tile>,
}

#[derive(Debug, Clone)]
pub struct Canvas {
    width: i32,
    height: i32,
    cells: Vec<Cell>,
    tiles: Vec<Tile>,
    picture: Option<Placed>,
}

impl Canvas {
    pub fn new(width: i32, height: i32) -> Self {
        let (width, height) = (width.max(0), height.max(0));
        let count = (width * height) as usize;
        Self {
            width,
            height,
            cells: vec![Cell::blank(color::BG); count],
            tiles: vec![[color::BG; 8]; count],
            picture: None,
        }
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub const fn height(&self) -> i32 {
        self.height
    }

    pub const fn area(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    pub fn cell(&self, x: i32, y: i32) -> Option<&Cell> {
        self.index(x, y).map(|i| &self.cells[i])
    }

    /// The colours of a [`Glyph::Dots`] cell, row by row.
    pub fn tile(&self, x: i32, y: i32) -> Option<&Tile> {
        self.index(x, y).map(|i| &self.tiles[i])
    }

    pub const fn picture(&self) -> Option<&Placed> {
        self.picture.as_ref()
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height).then(|| (y * self.width + x) as usize)
    }

    fn each(&mut self, area: Rect, mut change: impl FnMut(&mut Cell, &mut Tile)) {
        let area = area.clip(self.width, self.height);
        for y in area.y..area.bottom() {
            let start = (y * self.width + area.x) as usize;
            let range = start..start + area.w as usize;
            for (cell, tile) in self.cells[range.clone()].iter_mut().zip(&mut self.tiles[range]) {
                change(cell, tile);
            }
        }
    }

    /// Starts a new frame.
    pub fn clear(&mut self, bg: Rgb) {
        self.cells.fill(Cell::blank(bg));
        self.picture = None;
    }

    pub fn fill(&mut self, area: Rect, bg: Rgb) {
        self.each(area, |cell, _| *cell = Cell::blank(bg));
    }

    /// Writes from `x` and returns the column after the last character.
    pub fn put(&mut self, x: i32, y: i32, line: &str, pen: impl Into<Pen>) -> i32 {
        let pen = pen.into();
        let mut x = x;
        for c in text::compose(line).chars() {
            // A file name can contain anything, including terminal commands.
            let c = if c.is_control() { '\u{fffd}' } else { c };
            let w = text::cells(c);
            if w > 0 {
                self.set(x, y, c, w, pen);
            }
            x += w;
        }
        x
    }

    fn set(&mut self, x: i32, y: i32, c: char, w: i32, pen: Pen) {
        let Some(i) = self.index(x, y) else { return };
        let bg = pen.bg.unwrap_or_else(|| self.behind(i));
        // Half of a wide character would push the rest of the row aside.
        let fits = w == 1 || x + 1 < self.width;
        let glyph = Glyph::Char(if fits { c } else { ' ' });
        self.cells[i] = Cell { glyph, fg: pen.fg, bg, bold: pen.bold };
        if w == 2 && fits {
            self.cells[i + 1] = Cell { glyph: Glyph::Tail, fg: pen.fg, bg, bold: pen.bold };
        }
    }

    /// Writes so that the text ends just before `x`.
    pub fn put_right(&mut self, x: i32, y: i32, line: &str, pen: impl Into<Pen>) -> i32 {
        self.put(x - text::width(line), y, line, pen)
    }

    /// Writes wrapped lines and returns the row after the last one.
    pub fn paragraph(&mut self, x: i32, y: i32, line: &str, max: i32, pen: impl Into<Pen>) -> i32 {
        let pen = pen.into();
        let mut y = y;
        for part in text::wrap(line, max) {
            self.put(x, y, &part, pen);
            y += 1;
        }
        y
    }

    /// The colour that text on this cell should stand on.
    fn behind(&self, i: usize) -> Rgb {
        let cell = &self.cells[i];
        match cell.glyph {
            Glyph::Dots => dominant(&self.tiles[i]),
            Glyph::Char('▀') => cell.fg.mix(cell.bg, 0.5),
            _ => cell.bg,
        }
    }

    /// Blends everything in the area towards one colour, text included.
    pub fn tint(&mut self, area: Rect, to: Rgb, t: f32) {
        self.each(area, |cell, tile| {
            cell.fg = cell.fg.mix(to, t);
            cell.bg = cell.bg.mix(to, t);
            if cell.glyph == Glyph::Dots {
                for dot in tile {
                    *dot = dot.mix(to, t);
                }
            }
        });
    }

    /// Blends only the background, for highlighting a row.
    pub fn tint_behind(&mut self, area: Rect, to: Rgb, t: f32) {
        if t > 0.0 {
            self.each(area, |cell, _| cell.bg = cell.bg.mix(to, t));
        }
    }

    /// Paints dots. Coordinates count dots, not cells. `paint` receives the
    /// position inside the area and the colour that is there now; `None`
    /// leaves the dot as it is.
    pub fn dots(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        mut paint: impl FnMut(i32, i32, Rgb) -> Option<Rgb>,
    ) {
        let area = Rect::new(x, y, w, h).clip(self.width * DOTS_X, self.height * DOTS_Y);
        for dy in area.y..area.bottom() {
            for dx in area.x..area.right() {
                let i = (dy / DOTS_Y * self.width + dx / DOTS_X) as usize;
                let dot = (dy % DOTS_Y * DOTS_X + dx % DOTS_X) as usize;
                let tiled = self.cells[i].glyph == Glyph::Dots;
                let under = if tiled { self.tiles[i][dot] } else { self.cells[i].bg };
                let Some(painted) = paint(dx - x, dy - y, under) else { continue };
                if !tiled {
                    let bg = self.cells[i].bg;
                    self.tiles[i] = [bg; 8];
                    self.cells[i] = Cell { glyph: Glyph::Dots, ..Cell::blank(bg) };
                }
                self.tiles[i][dot] = painted;
            }
        }
    }

    /// Paints a drawing made of characters, one per dot. `ink` gives each
    /// character its colour; unknown ones stay transparent.
    pub fn sprite(&mut self, x: i32, y: i32, rows: &[&str], ink: impl Fn(u8) -> Option<Rgb>, flip: bool) {
        let w = rows.first().map_or(0, |row| row.len()) as i32;
        self.dots(x, y, w, rows.len() as i32, |i, j, _| {
            let i = if flip { w - 1 - i } else { i };
            rows[j as usize].as_bytes().get(i as usize).and_then(|&c| ink(c))
        });
    }

    /// Shows a picture. Only one can be visible at a time.
    pub fn place(&mut self, area: Rect, raster: Arc<Raster>, rows: i32) {
        let shown = Rect { h: rows.clamp(0, area.h), ..area };
        self.each(shown, |cell, _| cell.glyph = Glyph::Picture);
        self.picture = Some(Placed { area, raster, rows: shown.h });
    }

    /// Takes the picture away again, for example under a dialog.
    pub fn remove_picture(&mut self) {
        let Some(placed) = self.picture.take() else { return };
        self.each(placed.area, |cell, _| {
            if cell.glyph == Glyph::Picture {
                cell.glyph = Glyph::Char(' ');
            }
        });
    }

    pub fn copy(&self, area: Rect) -> Patch {
        let area = area.clip(self.width, self.height);
        let count = (area.w * area.h) as usize;
        let (mut cells, mut tiles) = (Vec::with_capacity(count), Vec::with_capacity(count));
        for y in area.y..area.bottom() {
            let start = (y * self.width + area.x) as usize;
            let range = start..start + area.w as usize;
            cells.extend_from_slice(&self.cells[range.clone()]);
            tiles.extend_from_slice(&self.tiles[range]);
        }
        Patch { area, cells, tiles }
    }

    pub fn paste(&mut self, patch: &Patch) {
        let mut saved = patch.cells.iter().zip(&patch.tiles);
        self.each(patch.area, |cell, tile| {
            if let Some((c, t)) = saved.next() {
                (*cell, *tile) = (*c, *t);
            }
        });
    }

    /// The characters of one row, for tests and for screen readers.
    pub fn line(&self, y: i32) -> String {
        let row: String = (0..self.width)
            .filter_map(|x| match self.cell(x, y)?.glyph {
                Glyph::Char(c) => Some(c),
                Glyph::Tail => None,
                Glyph::Dots | Glyph::Picture => Some(' '),
            })
            .collect();
        row.trim_end().to_owned()
    }
}

/// The most frequent colour of a tile.
fn dominant(tile: &Tile) -> Rgb {
    let count = |color: Rgb| tile.iter().filter(|&&dot| dot == color).count();
    let mut best = (tile[0], 0);
    for &dot in tile {
        let n = count(dot);
        if n > best.1 {
            best = (dot, n);
        }
    }
    best.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = Rgb(255, 0, 0);
    const BLUE: Rgb = Rgb(0, 0, 255);

    #[test]
    fn text_is_clipped_and_reports_its_end() {
        let mut c = Canvas::new(6, 1);
        assert_eq!(c.put(-1, 0, "Tê Tê", RED), 4);
        assert_eq!(c.line(0), "ê Tê");
        assert_eq!(c.put(4, 0, "abc", RED), 7);
        assert_eq!(c.line(0), "ê Têab");
        c.put(0, 5, "outside", RED);
    }

    #[test]
    fn a_wide_character_takes_two_cells_and_never_half() {
        let mut c = Canvas::new(3, 1);
        c.put(0, 0, "日本", RED);
        assert_eq!(c.cell(1, 0).map(|c| c.glyph), Some(Glyph::Tail));
        assert_eq!(c.cell(2, 0).map(|c| c.glyph), Some(Glyph::Char(' ')));
    }

    #[test]
    fn control_characters_never_reach_the_terminal() {
        let mut c = Canvas::new(8, 1);
        c.put(0, 0, "a\x1b[2Jb", RED);
        assert!(!c.line(0).contains('\x1b'));
    }

    #[test]
    fn text_over_dots_stands_on_the_main_colour() {
        let mut c = Canvas::new(1, 1);
        c.dots(0, 0, 2, 4, |_, j, _| Some(if j < 3 { RED } else { BLUE }));
        c.put(0, 0, "x", BLUE);
        assert_eq!(c.cell(0, 0).map(|c| c.bg), Some(RED));
    }

    #[test]
    fn dots_see_what_is_under_them() {
        let mut c = Canvas::new(2, 1);
        c.fill(c.area(), BLUE);
        c.dots(1, 1, 1, 1, |_, _, under| (under == BLUE).then_some(RED));
        assert_eq!(c.tile(0, 0).map(|t| t[3]), Some(RED));
        assert_eq!(c.tile(0, 0).map(|t| t[0]), Some(BLUE));
        assert_eq!(c.cell(1, 0).map(|c| c.glyph), Some(Glyph::Char(' ')));
    }

    #[test]
    fn a_patch_restores_the_area() {
        let mut c = Canvas::new(4, 2);
        c.put(0, 0, "abcd", RED);
        c.dots(0, 4, 8, 4, |_, _, _| Some(BLUE));
        let before = c.clone();
        let patch = c.copy(Rect::new(1, 0, 9, 9));
        c.fill(c.area(), RED);
        c.paste(&patch);
        for y in 0..2 {
            for x in 1..4 {
                assert_eq!(c.cell(x, y), before.cell(x, y));
                assert_eq!(c.tile(x, y), before.tile(x, y));
            }
        }
    }
}
