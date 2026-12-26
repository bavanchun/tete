//! All keys that work everywhere.

use tete_ui::canvas::Pen;
use tete_ui::{Rect, color};

use super::Sheet;
use crate::acts::{Act, Spot};
use crate::state::State;
use crate::state::overlay::Overlay;
use crate::widgets::Ui;
use crate::words::keys;

pub fn draw(ui: &mut Ui, state: &State, overlay: &Overlay) {
    const WIDTH: i32 = 54;
    let l = ui.lang;
    let still = if state.settings.still { keys::LET_MOVE } else { keys::KEEP_STILL };
    let all = keys::ALL;
    let mut lines: Vec<(&str, &str)> = all.iter().map(|(key, does)| (*key, does.get(l))).collect();
    // Before the key to quit.
    let last = lines.len() - 1;
    lines.splice(last..last, [("L", keys::LANGUAGES), ("M", still.get(l))]);
    let height = lines.len() as i32 + 6;
    Sheet::open(ui, overlay, (WIDTH, height)).show(ui, overlay, |ui, area| {
        ui.put(area.x + 4, area.y + 2, keys::HELP.get(l), Pen::new(color::INK).bold());
        for ((key, does), y) in lines.iter().zip(area.y + 4..) {
            ui.put(area.x + 4, y, key, color::MOON);
            ui.put(area.x + 14, y, does, color::MUTED);
            if *key == "L" {
                ui.spot(Rect::new(area.x + 4, y, WIDTH - 8, 1), Spot::Act(Act::Language));
            }
        }
    });
}
