//! Turns a canvas into the fewest bytes that bring the terminal up to date.

use std::io::Write as _;
use std::sync::Arc;

use tete_ui::canvas::{DOTS_X, DOTS_Y, Tile};
use tete_ui::{Canvas, Glyph, Placed, Rect, Rgb, color, raster};

use super::blocks::block;
use super::sixel::{CellSize, Encoder};

/// How dots and pictures reach the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pixels {
    /// With characters. Works everywhere.
    Blocks,
    /// With pictures, which keeps every dot a sharp square.
    Sixel(CellSize),
}

/// Unchanged dots between two changed ones that are cheaper to send again than
/// to start another picture for.
const BRIDGE: i32 = 6;

pub struct Screen {
    pixels: Pixels,
    /// What the terminal shows now. `None`: nobody knows.
    shown: Option<Canvas>,
    out: Vec<u8>,
    encoder: Encoder,
}

/// The attributes that the terminal currently writes with.
#[derive(Default)]
struct Brush {
    at: Option<(i32, i32)>,
    fg: Option<Rgb>,
    bg: Option<Rgb>,
    bold: bool,
}

impl Screen {
    pub fn new(pixels: Pixels) -> Self {
        Self { pixels, shown: None, out: Vec::new(), encoder: Encoder::default() }
    }

    /// Draws everything again next time, for example after a resize.
    pub fn invalidate(&mut self) {
        self.shown = None;
    }

    /// The bytes that turn what is shown into `next`; empty if nothing changed.
    /// Afterwards `next` holds an older frame, ready to be drawn over.
    pub fn present(&mut self, next: &mut Canvas) -> &[u8] {
        const BEGIN: &[u8] = b"\x1b[?2026h";
        self.out.clear();
        self.out.extend_from_slice(BEGIN);
        if self.shown.as_ref().is_some_and(|s| s.area() != next.area()) {
            self.shown = None;
        }
        if self.shown.is_none() {
            let Rgb(r, g, b) = color::BG;
            let _ = write!(self.out, "\x1b[0m\x1b[48;2;{r};{g};{b}m\x1b[2J");
        }
        self.text(next);
        if let Pixels::Sixel(cell) = self.pixels {
            self.dots(next, cell);
            self.picture(next, cell);
        }
        let changed = self.out.len() > BEGIN.len();
        match &mut self.shown {
            Some(shown) => std::mem::swap(shown, next),
            None => self.shown = Some(next.clone()),
        }
        if changed {
            self.out.extend_from_slice(b"\x1b[?2026l");
            &self.out
        } else {
            &[]
        }
    }

    fn text(&mut self, next: &Canvas) {
        let mut brush = Brush::default();
        for y in 0..next.height() {
            for x in 0..next.width() {
                if !differs(self.shown.as_ref(), next, x, y) {
                    continue;
                }
                if let Some((glyph, pen_fg, bg, bold)) = self.character(next, x, y) {
                    brush.write(&mut self.out, (x, y), glyph, pen_fg, bg, bold);
                } else if let Some(bg) = self.hidden_text(next, x, y) {
                    brush.write(&mut self.out, (x, y), ' ', bg, bg, false);
                }
            }
        }
    }

    /// The background to blank a cell with, when a picture is about to cover
    /// text. Some terminals keep the old letters under a picture.
    fn hidden_text(&self, next: &Canvas, x: i32, y: i32) -> Option<Rgb> {
        let old = self.shown.as_ref()?.cell(x, y)?;
        let new = next.cell(x, y)?;
        let lettered = matches!(old.glyph, Glyph::Char(c) if c != ' ') || old.glyph == Glyph::Tail;
        (lettered && matches!(new.glyph, Glyph::Dots | Glyph::Picture)).then_some(new.bg)
    }

    /// What to write into a cell, or nothing if a picture will cover it.
    fn character(&self, next: &Canvas, x: i32, y: i32) -> Option<(char, Rgb, Rgb, bool)> {
        let cell = next.cell(x, y)?;
        let tile = match cell.glyph {
            Glyph::Char(c) => return Some((c, cell.fg, cell.bg, cell.bold)),
            // Written together with the first half, which changed as well.
            Glyph::Tail => return None,
            Glyph::Dots | Glyph::Picture if self.pixels != Pixels::Blocks => return None,
            Glyph::Dots => *next.tile(x, y)?,
            Glyph::Picture => sample(next.picture()?, x, y),
        };
        let (shape, fg, bg) = block(&tile);
        Some((shape, fg, bg, false))
    }

    fn dots(&mut self, next: &Canvas, cell: CellSize) {
        let is_dots = |x, y| next.cell(x, y).is_some_and(|c| c.glyph == Glyph::Dots);
        for y in 0..next.height() {
            let mut x = 0;
            while x < next.width() {
                if !is_dots(x, y) || !differs(self.shown.as_ref(), next, x, y) {
                    x += 1;
                    continue;
                }
                let from = x;
                let mut to = x + 1;
                while to < next.width() && to - x <= BRIDGE && is_dots(to, y) {
                    if differs(self.shown.as_ref(), next, to, y) {
                        x = to;
                    }
                    to += 1;
                }
                self.strip(next, cell, from, x + 1, y);
                x += 1;
            }
        }
    }

    fn strip(&mut self, next: &Canvas, cell: CellSize, from: i32, to: i32, y: i32) {
        let cols = (to - from) as u32;
        move_to(&mut self.out, from, y);
        let size = (cols * cell.width, cell.height);
        let blocks = (cols * DOTS_X as u32, DOTS_Y as u32);
        self.encoder.write(&mut self.out, size, blocks, |dx, dy| {
            let (dx, dy) = (dx as i32, dy as i32);
            next.tile(from + dx / DOTS_X, y)
                .map_or(color::BG, |tile| tile[(dy * DOTS_X + dx % DOTS_X) as usize])
        });
    }

    fn picture(&mut self, next: &Canvas, cell: CellSize) {
        let Some(placed) = next.picture() else { return };
        let area = Rect { h: placed.rows, ..placed.area };
        if area.clip(next.width(), next.height()) != area {
            return;
        }
        let known = self.shown.as_ref().and_then(Canvas::picture).is_some_and(|old| same(old, placed));
        let mut row = area.y;
        while row < area.bottom() {
            if known && self.covered(area, row) {
                row += 1;
                continue;
            }
            let from = row;
            while row < area.bottom() && !(known && self.covered(area, row)) {
                row += 1;
            }
            self.sheet(placed, cell, from - area.y, row - area.y);
        }
    }

    /// Whether the terminal still shows this whole row of the picture.
    fn covered(&self, area: Rect, y: i32) -> bool {
        self.shown.as_ref().is_some_and(|shown| {
            (area.x..area.right()).all(|x| shown.cell(x, y).is_some_and(|c| c.glyph == Glyph::Picture))
        })
    }

    fn sheet(&mut self, placed: &Placed, cell: CellSize, from: i32, to: i32) {
        let (rows, raster) = ((to - from) as u32, &placed.raster);
        move_to(&mut self.out, placed.area.x, placed.area.y + from);
        let size = (placed.area.w as u32 * cell.width, rows * cell.height);
        let top = from as u32 * raster::CELL_H;
        let blocks = (raster.width, rows * raster::CELL_H);
        self.encoder.write(&mut self.out, size, blocks, |x, y| raster.color(x, top + y));
    }
}

impl Brush {
    fn write(&mut self, out: &mut Vec<u8>, (x, y): (i32, i32), c: char, fg: Rgb, bg: Rgb, bold: bool) {
        match self.at {
            Some(at) if at == (x, y) => {}
            Some((ax, ay)) if ay == y && ax < x => {
                let _ = write!(out, "\x1b[{}C", x - ax);
            }
            _ => move_to(out, x, y),
        }
        if self.bold != bold {
            out.extend_from_slice(if bold { b"\x1b[1m" } else { b"\x1b[22m" });
            self.bold = bold;
        }
        // The colour of a space cannot be seen.
        if c != ' ' && self.fg != Some(fg) {
            let _ = write!(out, "\x1b[38;2;{};{};{}m", fg.0, fg.1, fg.2);
            self.fg = Some(fg);
        }
        if self.bg != Some(bg) {
            let _ = write!(out, "\x1b[48;2;{};{};{}m", bg.0, bg.1, bg.2);
            self.bg = Some(bg);
        }
        out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        self.at = Some((x + tete_ui::text::cells(c), y));
    }
}

fn move_to(out: &mut Vec<u8>, x: i32, y: i32) {
    let _ = write!(out, "\x1b[{};{}H", y + 1, x + 1);
}

fn differs(shown: Option<&Canvas>, next: &Canvas, x: i32, y: i32) -> bool {
    let Some(shown) = shown else { return true };
    let (Some(old), Some(new)) = (shown.cell(x, y), next.cell(x, y)) else { return true };
    match (old.glyph, new.glyph) {
        (Glyph::Dots, Glyph::Dots) => shown.tile(x, y) != next.tile(x, y),
        (Glyph::Picture, Glyph::Picture) => match (shown.picture(), next.picture()) {
            (Some(a), Some(b)) => !same(a, b),
            _ => true,
        },
        (Glyph::Char(' '), Glyph::Char(' ')) => old.bg != new.bg,
        _ => old != new,
    }
}

fn same(a: &Placed, b: &Placed) -> bool {
    a.area == b.area && Arc::ptr_eq(&a.raster, &b.raster)
}

/// The dots that come closest to one cell of a picture.
fn sample(placed: &Placed, x: i32, y: i32) -> Tile {
    let (w, h) = (raster::CELL_W / DOTS_X as u32, raster::CELL_H / DOTS_Y as u32);
    let (left, top) = ((x - placed.area.x) as u32, (y - placed.area.y) as u32);
    std::array::from_fn(|i| {
        let (dx, dy) = (i as u32 % DOTS_X as u32, i as u32 / DOTS_X as u32);
        let (px, py) = (left * raster::CELL_W + dx * w, top * raster::CELL_H + dy * h);
        let mut sum = [0u32; 3];
        for (sx, sy) in (0..w * h).map(|n| (px + n % w, py + n / w)) {
            let Rgb(r, g, b) = placed.raster.color(sx, sy);
            sum = [sum[0] + u32::from(r), sum[1] + u32::from(g), sum[2] + u32::from(b)];
        }
        let [r, g, b] = sum.map(|s| (s / (w * h)) as u8);
        Rgb(r, g, b)
    })
}

#[cfg(test)]
mod tests {
    use tete_ui::Raster;

    use super::*;

    const CELL: CellSize = CellSize { width: 10, height: 20 };
    const RED: Rgb = Rgb(255, 0, 0);

    fn bytes(screen: &mut Screen, canvas: &Canvas) -> String {
        String::from_utf8(screen.present(&mut canvas.clone()).to_vec()).unwrap()
    }

    fn blank() -> Canvas {
        let mut canvas = Canvas::new(20, 4);
        canvas.clear(color::BG);
        canvas
    }

    #[test]
    fn an_unchanged_frame_sends_nothing() {
        let mut screen = Screen::new(Pixels::Sixel(CELL));
        let mut canvas = blank();
        canvas.put(1, 1, "Tê Tê", RED);
        canvas.dots(0, 0, 40, 4, |x, _, _| Some(Rgb(x as u8, 0, 0)));
        assert!(!bytes(&mut screen, &canvas).is_empty());
        assert!(bytes(&mut screen, &canvas).is_empty());
    }

    #[test]
    fn only_the_changed_letter_is_sent() {
        let mut screen = Screen::new(Pixels::Blocks);
        let mut canvas = blank();
        canvas.put(0, 1, "abc", RED);
        bytes(&mut screen, &canvas);
        canvas.put(1, 1, "x", RED);
        let sent = bytes(&mut screen, &canvas);
        assert!(sent.contains("\x1b[2;2H") && sent.contains('x'));
        assert!(!sent.contains('a') && !sent.contains('c'));
    }

    #[test]
    fn one_changed_dot_sends_one_small_picture() {
        let mut screen = Screen::new(Pixels::Sixel(CELL));
        let mut canvas = blank();
        canvas.dots(0, 0, 40, 16, |_, _, _| Some(color::TEAL));
        bytes(&mut screen, &canvas);
        canvas.dots(21, 5, 1, 1, |_, _, _| Some(RED));
        let sent = bytes(&mut screen, &canvas);
        assert_eq!(sent.matches("\x1bP").count(), 1);
        assert!(sent.contains("\x1b[2;11H\x1bP0;1;0q\"1;1;10;20"));
    }

    #[test]
    fn close_changes_share_a_picture_and_distant_ones_do_not() {
        let mut screen = Screen::new(Pixels::Sixel(CELL));
        let mut canvas = blank();
        canvas.dots(0, 0, 40, 16, |_, _, _| Some(color::TEAL));
        bytes(&mut screen, &canvas);
        for x in [0, 6, 30] {
            canvas.dots(x, 0, 1, 1, |_, _, _| Some(RED));
        }
        let sent = bytes(&mut screen, &canvas);
        assert!(sent.contains("\x1b[1;1H\x1bP0;1;0q\"1;1;40;20"));
        assert!(sent.contains("\x1b[1;16H\x1bP0;1;0q\"1;1;10;20"));
        assert_eq!(sent.matches("\x1bP").count(), 2);
    }

    #[test]
    fn text_replaces_dots() {
        let mut screen = Screen::new(Pixels::Sixel(CELL));
        let mut canvas = blank();
        canvas.dots(0, 0, 40, 16, |_, _, _| Some(color::TEAL));
        bytes(&mut screen, &canvas);
        canvas.fill(Rect::new(3, 1, 2, 1), color::PANEL);
        let sent = bytes(&mut screen, &canvas);
        assert!(sent.contains("\x1b[2;4H") && !sent.contains("\x1bP"));
    }

    #[test]
    fn a_picture_grows_row_by_row_and_heals_where_it_was_covered() {
        let mut screen = Screen::new(Pixels::Sixel(CELL));
        let raster = Arc::new(Raster::sheet(6, 3, None));
        let area = Rect::new(2, 0, 6, 3);
        let frame = |rows| {
            let mut canvas = blank();
            canvas.place(area, raster.clone(), rows);
            canvas
        };
        assert!(bytes(&mut screen, &frame(1)).contains("\x1b[1;3H\x1bP0;1;0q\"1;1;60;20"));
        assert!(bytes(&mut screen, &frame(3)).contains("\x1b[2;3H\x1bP0;1;0q\"1;1;60;40"));
        assert!(bytes(&mut screen, &frame(3)).is_empty());
        let mut covered = frame(3);
        covered.fill(Rect::new(3, 1, 2, 1), RED);
        bytes(&mut screen, &covered);
        let sent = bytes(&mut screen, &frame(3));
        assert!(sent.contains("\x1b[2;3H\x1bP0;1;0q\"1;1;60;20"));
        assert_eq!(sent.matches("\x1bP").count(), 1);
    }

    #[test]
    fn letters_are_blanked_before_a_picture_covers_them() {
        let mut screen = Screen::new(Pixels::Sixel(CELL));
        let mut canvas = blank();
        canvas.put(0, 0, "abc", RED);
        bytes(&mut screen, &canvas);
        canvas.clear(color::BG);
        canvas.dots(0, 0, 40, 4, |_, _, _| Some(color::TEAL));
        let sent = bytes(&mut screen, &canvas);
        let picture = sent.find("\x1bP").unwrap();
        assert!(sent[..picture].contains("\x1b[1;1H") && sent[..picture].contains("   "));
    }

    #[test]
    fn a_new_size_starts_from_scratch() {
        let mut screen = Screen::new(Pixels::Blocks);
        bytes(&mut screen, &blank());
        assert!(bytes(&mut screen, &Canvas::new(10, 3)).contains("\x1b[2J"));
    }
}
