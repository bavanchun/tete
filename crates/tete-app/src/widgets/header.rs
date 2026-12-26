//! The name, the tabs and the PC they are about.

use tete_ui::canvas::Pen;
use tete_ui::{Rect, Rgb, color, text};

use super::{Ui, bar};
use crate::acts::{Act, Spot};
use crate::state::{Screen, State};
use crate::words;

pub fn draw(ui: &mut Ui, state: &State) {
    let left = state.layout().frame.x;
    ui.put(left + 3, 0, words::NAME, Pen::new(color::MOON).bold());
    let mut x = left + 13;
    let mut current = (0, 0);
    for (i, screen) in Screen::ALL.into_iter().enumerate() {
        let name = words::tab(screen);
        let name = name.get(ui.lang);
        let area = Rect::new(x - 1, 0, text::width(name) + 4, 2);
        let on = screen == state.screen;
        let ink = if on || ui.hovers(area) { color::INK } else { color::MUTED };
        ui.put(x, 0, &(i + 1).to_string(), if on { color::MOON } else { color::DIM });
        let end = ui.put(x + 2, 0, name, Pen::new(ink).bold_if(on));
        if on {
            current = (x, end);
        }
        ui.spot(area, Spot::Act(Act::Go(screen)));
        x = end + 4;
    }
    /// How long the line takes to reach another tab, in milliseconds.
    const SLIDE: f32 = 140.0;
    let from = ui.motion.tween("tab from", current.0 as f32, SLIDE);
    let to = ui.motion.tween("tab to", current.1 as f32, SLIDE);
    bar::underline(ui, 1, from, to);
    about(ui, state, x);
}

/// The most that fits to the right of the tabs.
fn about(ui: &mut Ui, state: &State, from: i32) {
    let right = state.layout().frame.right() - 3;
    let fits = |line: &String| right - text::width(line) >= from;
    if let Some((line, ink)) = labels(ui, state).into_iter().find(|(line, _)| fits(line)) {
        ui.right(right, 0, &line, ink);
    }
}

/// What could be said, the longest first.
fn labels(ui: &Ui, state: &State) -> Vec<(String, Rgb)> {
    if state.demo {
        let label = |phrase: tete_core::Phrase| (phrase.get(ui.lang).to_owned(), color::WARN);
        return vec![label(words::DEMO), label(words::DEMO_SHORT)];
    }
    let machine = state.pc.machine.as_ref().filter(|m| !m.name.is_empty());
    let Some(name) = machine.map(|m| text::cut(&m.name, 24).into_owned()) else { return Vec::new() };
    let battery = state.pc.vitals.as_ref().and_then(|v| v.battery);
    let mut labels = Vec::new();
    if let Some(battery) = battery {
        labels.push((format!("{name}   {}", words::battery(ui.lang, battery)), color::DIM));
    }
    labels.push((name, color::DIM));
    labels
}
