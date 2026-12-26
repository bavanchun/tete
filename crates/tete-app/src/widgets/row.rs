//! The background of a list row: current, just left, under the mouse, or
//! just changed.

use tete_ui::{Rect, color};

use super::Ui;

/// How strongly the row under the mouse lights up.
const HOVER: f32 = 0.38;

/// Paints the background and returns whether this is the current row.
pub fn highlight(ui: &mut Ui, list: &'static str, key: &str, area: Rect) -> bool {
    let current = ui.motion.is_current(list, key);
    let hover = if ui.hovers(area) { HOVER } else { 0.0 };
    let glow = ui.motion.glow(list, key).max(hover);
    ui.canvas.tint_behind(area, color::SELECTED, glow);
    if current {
        for y in area.y..area.bottom() {
            ui.canvas.put(area.x, y, "▌", color::MOON);
        }
    }
    current
}

/// A short flash of moonlight on a row that moved or changed at `since`.
pub fn flash(ui: &mut Ui, area: Rect, since: f64) {
    const FADE: f32 = 240.0;
    const STRENGTH: f32 = 0.3;
    let left = 1.0 - ui.motion.since(since, FADE);
    ui.canvas.tint_behind(area, color::MOON, STRENGTH * left);
}
