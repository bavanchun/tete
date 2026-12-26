//! The short message above the key hints.

use tete_ui::{color, text};

use super::Ui;
use crate::state::State;

pub fn draw(ui: &mut Ui, state: &State) {
    /// Milliseconds in, and seconds out.
    const IN: f32 = 90.0;
    const OUT: f64 = 0.25;
    let Some(toast) = &state.toast else { return };
    let layout = state.layout();
    let fading = toast.since + toast.stay - OUT;
    if ui.motion.now() < fading {
        ui.motion.wake_in(fading - ui.motion.now());
    }
    let gone = if ui.motion.now() < fading { 0.0 } else { ui.motion.since(fading, OUT as f32 * 1000.0) };
    let shown = if ui.motion.calm() { 1.0 } else { ui.motion.since(toast.since, IN).min(1.0 - gone) };
    let line = text::cut(toast.text.get(ui.lang), layout.frame.w - 8);
    ui.put(layout.frame.x + 3, layout.bottom, &line, color::BG.mix(toast.ink, shown));
}
