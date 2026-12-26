//! Thin lines that show an amount, and the scroll bar.

use tete_ui::{Rgb, color};

use super::Ui;

/// How one bar looks.
#[derive(Debug, Clone, Copy)]
pub struct Bar {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub ink: Rgb,
    pub back: Rgb,
}

impl Bar {
    /// Fills the bar up to `part`, 0 to 1, exact to half a cell.
    pub fn draw(&self, ui: &mut Ui, part: f32) {
        let halves = (part.clamp(0.0, 1.0) * self.width as f32 * 2.0).round() as i32;
        let full = halves / 2;
        for i in 0..self.width {
            let (glyph, ink) = match i {
                i if i < full => ("━", self.ink),
                i if i == full && halves % 2 == 1 => ("╸", self.ink),
                _ => ("━", self.back),
            };
            ui.canvas.put(self.x + i, self.y, glyph, ink);
        }
    }
}

/// Marks the visible part of a list. Nothing if all of it is visible.
pub fn scrollbar(ui: &mut Ui, x: i32, y: i32, rows: i32, top: usize, count: usize) {
    let count = count as i32;
    if count <= rows || rows < 1 {
        return;
    }
    let length = ((rows * rows + count / 2) / count).max(1);
    let hidden = count - rows;
    let start = ((top as i32).min(hidden) * (rows - length) + hidden / 2) / hidden;
    for i in 0..length {
        ui.canvas.put(x, y + start + i, "│", color::GLOW);
    }
}

/// A line under a word, whose ends may lie between two cells.
pub fn underline(ui: &mut Ui, y: i32, from: f32, to: f32) {
    /// Less than this is not worth a glyph.
    const FAINT: f32 = 0.02;
    for i in from.floor() as i32..=to.ceil() as i32 {
        let cover = ((i + 1) as f32).min(to) - (i as f32).max(from);
        if cover > FAINT {
            ui.canvas.put(i, y, "─", color::BG.mix(color::MOON, cover.min(1.0)));
        }
    }
}
