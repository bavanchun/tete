//! The row of buttons at the foot of a dialog.

use tete_ui::canvas::Pen;
use tete_ui::{Rect, color, text};

use super::Ui;
use crate::acts::Spot;
use crate::state::overlay::Choice;

/// Arrow keys move the selection, Enter agrees. `dialog` is the whole area of
/// the dialog.
pub fn buttons(ui: &mut Ui, dialog: Rect, choices: &[Choice], selected: usize) {
    /// Empty cells between the buttons and both edges of the dialog.
    const MARGIN: i32 = 3;
    let (mut x, y) = (dialog.x + MARGIN, dialog.bottom() - 2);
    for (i, choice) in choices.iter().enumerate() {
        let on = i == selected;
        let label = choice.label.get(ui.lang);
        let key = choice.key.map(|k| format!("{} ", k.to_ascii_uppercase())).unwrap_or_default();
        let width = text::width(label) + text::width(&key) + 2;
        if choice.apart {
            x = x.max(dialog.right() - MARGIN - width);
        }
        let area = Rect::new(x, y, width, 1);
        let hover = ui.hovers(area);
        let back = match (on, hover) {
            (true, _) => color::SELECTED,
            (false, true) => color::PANEL.mix(color::SELECTED, 0.5),
            (false, false) => color::PANEL,
        };
        ui.canvas.fill(area, back);
        let ink = match (choice.grave, on || hover) {
            (true, _) => color::CRITICAL,
            (false, true) => color::INK,
            (false, false) => color::MUTED,
        };
        if on {
            ui.canvas.put(x, y, "▌", if choice.grave { color::CRITICAL } else { color::MOON });
        }
        let after = ui.put(x + 1, y, &key, color::MOON);
        ui.put(after, y, label, Pen::new(ink));
        ui.spot(area, Spot::Choice(i));
        x = area.right() + 1;
    }
}
