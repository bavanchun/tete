//! What lies on top of a screen.

mod ask;
mod cleaning;
mod help;
mod log;

use tete_ui::{Rect, color};

use crate::acts::{Act, Spot};
use crate::state::State;
use crate::state::cleaning::Stage;
use crate::state::overlay::{Kind, Overlay};
use crate::widgets::Ui;

pub fn draw(ui: &mut Ui, state: &State) {
    let Some(overlay) = &state.overlay else { return };
    match &overlay.kind {
        Kind::Help => help::draw(ui, state, overlay),
        Kind::Log => log::draw(ui, state, overlay),
        Kind::Ask(question) => ask::draw(ui, overlay, question),
        Kind::Cleaning(cleaning) => cleaning::draw(ui, state, overlay, cleaning),
    }
}

/// A dialog that unfolds from its top edge over a dimmed screen.
struct Sheet {
    area: Rect,
}

impl Sheet {
    /// Dims the screen, which no longer reacts to the mouse.
    fn open(ui: &mut Ui, overlay: &Overlay, (w, h): (i32, i32)) -> Self {
        /// How much of the screen behind the dialog is lost in the dark.
        const DIMMED: f32 = 0.62;
        let all = ui.canvas.area();
        ui.cover();
        ui.canvas.tint(all, color::BG, DIMMED);
        let running = matches!(&overlay.kind, Kind::Cleaning(c) if matches!(c.stage, Stage::Running { .. }));
        // A stray click must not stop what is under way.
        ui.spot(all, if running { Spot::Nothing } else { Spot::Act(Act::Esc) });
        let area = Rect::new((all.w - w) / 2, ((all.h - h) / 2).max(0), w, h);
        ui.spot(area, Spot::Nothing);
        Self { area }
    }

    /// Draws the inside. While the dialog opens, its lower part is not there
    /// yet.
    fn show(self, ui: &mut Ui, overlay: &Overlay, inside: impl FnOnce(&mut Ui, Rect)) {
        const UNFOLD: f32 = 100.0;
        let area = self.area;
        let open = tete_ui::motion::ease_out(ui.motion.since(overlay.opened, UNFOLD));
        let rows = (area.h as f32 * open).ceil() as i32;
        let rest = Rect::new(area.x, area.y + rows, area.w, area.h - rows);
        let behind = (rest.h > 0).then(|| ui.canvas.copy(rest));
        ui.canvas.fill(area, color::PANEL);
        inside(ui, area);
        if let Some(behind) = behind {
            ui.canvas.paste(&behind);
        }
    }
}
