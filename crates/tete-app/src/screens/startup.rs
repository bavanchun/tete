//! The programs that open together with the PC, each with a switch.

use tete_core::{Scope, StartupApp, Switch};
use tete_ui::canvas::Pen;
use tete_ui::{Rect, color, text};

use super::{APPS, details_area};
use crate::acts::Spot;
use crate::layout::Split;
use crate::state::startup::Line;
use crate::state::{STARTUP_HEAD, State};
use crate::widgets::bar::scrollbar;
use crate::widgets::panel::Panel;
use crate::widgets::{Ui, row};
use crate::words::startup as words;

pub fn draw(ui: &mut Ui, state: &State) {
    let layout = state.layout();
    let details = details_area(state, layout);
    if let (true, Some(area)) = (state.details && !layout.wide(), details) {
        about(ui, state, area);
        return;
    }
    let split = layout.split();
    summary(ui, state, split.list);
    list(ui, state, split);
    if let Some(area) = details {
        about(ui, state, area);
    }
}

fn summary(ui: &mut Ui, state: &State, area: Rect) {
    let l = ui.lang;
    let apps = state.startup.apps();
    let bold = Pen::new(color::INK).bold();
    if !state.startup.known() || apps.is_empty() {
        ui.put(area.x, area.y, words::NOT_KNOWN.get(l), bold);
        let line = if state.startup.known() { words::NONE } else { words::READING };
        ui.put(area.x + 1, area.y + STARTUP_HEAD, line.get(l), color::MUTED);
        return;
    }
    let on = apps.iter().filter(|a| a.enabled).count();
    ui.put(area.x, area.y, &words::count(l, on), bold);
    ui.right(area.right(), area.y, &words::count_off(l, apps.len() - on), color::MUTED);
}

fn list(ui: &mut Ui, state: &State, split: Split) {
    let area = split.list;
    let top = area.y + STARTUP_HEAD;
    let rows = area.h - STARTUP_HEAD;
    let lines = state.startup.lines(&state.settings.pins);
    for (line, y) in lines.iter().skip(state.startup.top).zip(top..top + rows) {
        match line {
            Line::Gap => {}
            Line::Pinned => {
                ui.put(area.x + 1, y, words::PINNED.get(ui.lang), color::DIM);
            }
            Line::Rest => {
                ui.put(area.x + 1, y, words::REST.get(ui.lang), color::DIM);
            }
            Line::App(app) => app_row(ui, state, app, Rect::new(area.x - 1, y, area.w + 1, 1)),
        }
    }
    scrollbar(ui, split.bar, top, rows, state.startup.top, lines.len());
}

fn app_row(ui: &mut Ui, state: &State, app: &StartupApp, area: Rect) {
    /// The longest name of a maker.
    const MAKER: i32 = 26;
    let l = ui.lang;
    let pinned = state.is_pinned(&app.id);
    let on = row::highlight(ui, APPS, &app.id, area);
    if let Some((_, since)) = state.startup.moved.as_ref().filter(|(id, _)| *id == app.id) {
        row::flash(ui, area, *since);
    }
    knob(ui, state, app, pinned, area.x + 2, area.y);
    let quiet = if on { color::MUTED } else { color::DIM };
    let (off, unknown) = (words::TURNED_OFF, words::MAKER_MISSING);
    let (aside, ink) = if pinned && !app.enabled {
        (off.get(l), color::WARN)
    } else if app.publisher.trim().is_empty() {
        (unknown.get(l), quiet)
    } else {
        (app.publisher.as_str(), quiet)
    };
    let aside = text::cut(aside, MAKER);
    let room = area.w - 7 - text::width(&aside) - 2;
    let name = text::cut_middle(&app.name, room);
    ui.put(area.x + 7, area.y, &name, if app.enabled || on { color::INK } else { color::MUTED });
    ui.right(area.right(), area.y, &aside, ink);
    ui.spot(area, Spot::App(app.id.clone()));
    ui.spot(Rect::new(area.x + 1, area.y, 5, 1), Spot::Switch(app.id.clone()));
}

/// A little switch. A pinned one leans over and springs back when someone
/// tries to turn it off.
fn knob(ui: &mut Ui, state: &State, app: &StartupApp, pinned: bool, x: i32, y: i32) {
    const SLIDE: f32 = 120.0;
    const LEAN: f32 = 170.0;
    let refused = state.startup.refused.as_ref().filter(|(id, _)| *id == app.id);
    let lean = refused.map_or(0.0, |(_, at)| (std::f32::consts::PI * ui.motion.since(*at, LEAN)).sin());
    let target = f32::from(u8::from(app.enabled));
    let place = ui.motion.tween(&format!("knob {}", app.id), target, SLIDE) - 0.6 * lean;
    let lit = color::DIM.mix(if pinned { color::MOON } else { color::GOOD }, place);
    for i in 0..3 {
        ui.canvas.put(x + i, y, "━", color::LINE.mix(lit, 0.55));
    }
    let at = (place * 2.0).round().clamp(0.0, 2.0) as i32;
    ui.canvas.put(x + at, y, "●", if app.enabled { lit } else { color::MUTED });
}

fn about(ui: &mut Ui, state: &State, area: Rect) {
    let l = ui.lang;
    let mut panel = Panel::new(ui, area);
    let Some(app) = state.startup.current(&state.settings.pins) else { return };
    panel.title(ui, &app.name);
    let (line, ink) = match (app.enabled, state.is_pinned(&app.id)) {
        (true, _) => (words::ON, color::GOOD),
        (false, true) => (words::OFF_THOUGH_PINNED, color::WARN),
        (false, false) => (words::OFF, color::MUTED),
    };
    panel.say(ui, line.get(l), ink);
    panel.skip();
    let (unknown, later, nameless) = (words::UNKNOWN_APP, words::JUST_LATER, words::NO_MAKER);
    let what = match &app.about {
        Some(about) => (words::WHAT, about.get(l), color::INK),
        None => (words::WHAT, unknown.get(l), color::MUTED),
    };
    let when = if app.enabled { words::IF_OFF } else { words::WHILE_OFF };
    let maker = match app.publisher.trim() {
        "" => (words::MAKER, nameless.get(l), color::MUTED),
        maker => (words::MAKER, maker, color::INK),
    };
    let whom = match (app.switch, app.scope) {
        (Switch::Settings, _) => words::ON_SYSTEM_PAGE,
        (Switch::Here, Scope::User) => words::YOU,
        (Switch::Here, Scope::Machine) => words::EVERYONE,
    };
    let mut sections = vec![
        what,
        (when, app.without.as_ref().unwrap_or(&later).get(l), color::INK),
        maker,
        (words::APPLIES_TO, whom.get(l), color::MUTED),
    ];
    if app.about.is_none() {
        sections.push((words::COMMAND, &app.command, color::MUTED));
    }
    panel.sections(ui, &sections);
}
