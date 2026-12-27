//! What the keys do right now.

use tete_core::{Action, Group, Lang, Phrase, Switch};
use tete_ui::{Rect, Rgb, color, text};

use super::Ui;
use crate::acts::{Act, Spot};
use crate::state::cleanup::Cursor;
use crate::state::health::Issue;
use crate::state::{Screen, State};
use crate::words::{self, keys};

/// Empty cells between two hints.
const GAP: i32 = 3;

pub struct Hint {
    key: &'static str,
    label: String,
    act: Option<Act>,
}

impl Hint {
    pub fn new(key: &'static str, label: impl Into<String>, act: impl Into<Option<Act>>) -> Self {
        Self { key, label: label.into(), act: act.into() }
    }

    fn width(&self) -> i32 {
        text::width(self.key) + 1 + text::width(&self.label)
    }
}

/// Writes hints next to each other, as many as fit before `end`.
pub fn hints(ui: &mut Ui, x: i32, y: i32, end: i32, hints: &[Hint]) {
    let mut x = x;
    for hint in hints {
        let area = Rect::new(x, y, hint.width(), 1);
        if area.right() > end {
            break;
        }
        let ink: Rgb = if hint.act.is_some() && ui.hovers(area) { color::INK } else { color::MUTED };
        let after = ui.put(x, y, hint.key, color::MOON);
        ui.put(after + 1, y, &hint.label, ink);
        if let Some(act) = hint.act {
            ui.spot(area, Spot::Act(act));
        }
        x = area.right() + GAP;
    }
}

pub fn draw(ui: &mut Ui, state: &State) {
    let frame = state.layout().frame;
    let (y, l) = (frame.h - 1, ui.lang);
    let quit = Hint::new("Q", keys::QUIT.get(l), Act::Quit);
    let quit_at = frame.right() - 3 - quit.width();
    let mut list = match state.screen {
        Screen::Health => health(state, l),
        Screen::Cleanup => cleanup(state, l),
        Screen::Startup => startup(state, l),
        Screen::Drawings => drawings(state, l),
    };
    if state.drawings.typing {
        // Every letter goes to the search field, so nothing else would work.
        hints(ui, frame.x + 3, y, frame.right(), &list);
        return;
    }
    list.push(Hint::new("?", keys::KEYS.get(l), Act::Help));
    // The list of all keys has to stay, whatever else has to go.
    let room = quit_at - GAP - (frame.x + 3);
    let width = |list: &[Hint]| list.iter().map(|h| h.width() + GAP).sum::<i32>() - GAP;
    while list.len() > 2 && width(&list) > room {
        list.remove(list.len() - 2);
    }
    hints(ui, frame.x + 3, y, quit_at, &list);
    hints(ui, quit_at, y, frame.right(), &[quit]);
}

fn hint(l: Lang, key: &'static str, label: Phrase, act: impl Into<Option<Act>>) -> Hint {
    Hint::new(key, label.get(l), act)
}

fn move_around(l: Lang) -> Hint {
    hint(l, "↑↓", keys::MOVE, None)
}

fn health(state: &State, l: Lang) -> Vec<Hint> {
    let mut list = if state.scan.running() {
        vec![hint(l, "Esc", keys::STOP, Act::Esc)]
    } else {
        let halted = matches!(state.issues().get(state.issue), Some(Issue::Halted(_)));
        let open = if halted { keys::GO_ON } else { keys::OPEN };
        vec![move_around(l), hint(l, "Enter", open, Act::Enter)]
    };
    list.push(hint(l, "N", keys::LOG, Act::Log));
    list.push(Hint::new("L", keys::other_language(l), Act::Language));
    if !state.scan.running() {
        list.push(hint(l, "R", keys::CHECK_AGAIN, Act::Recheck));
    }
    list
}

fn cleanup(state: &State, l: Lang) -> Vec<Hint> {
    let cleanup = &state.cleanup;
    let mut list = Vec::new();
    if state.scan.running() {
        list.push(hint(l, "Esc", keys::STOP, Act::Esc));
    }
    let page = cleanup.at_cursor().filter(|e| e.here()).and_then(|e| match e.finding.action {
        Action::OpenUri(_) => Some(e.finding.group),
        Action::Recycle | Action::Report => None,
    });
    match (&cleanup.cursor, page) {
        (_, Some(Group::Unused)) => list.push(Hint::new("Enter", keys::uninstall(l), Act::Enter)),
        (_, Some(_)) => list.push(hint(l, "Enter", keys::SYSTEM_PAGE, Act::Enter)),
        (Cursor::More(_), _) => list.push(hint(l, "Enter", keys::SHOW_THEM, Act::Enter)),
        (Cursor::Head(Group::Junk | Group::Cache | Group::Review), _) => {
            list.push(hint(l, "Space", keys::TICK_GROUP, Act::Toggle));
        }
        (Cursor::Row(_), _) if cleanup.at_cursor().is_some_and(|e| e.tickable()) => {
            list.push(hint(l, "Space", keys::TICK, Act::Toggle));
        }
        _ => {}
    }
    let clearable = page.is_none() && !matches!(cleanup.cursor, Cursor::More(_)) && !state.scan.running();
    let chosen = cleanup.chosen().len();
    if clearable && chosen > 0 {
        let bytes = state.layout().wide().then(|| cleanup.chosen_bytes());
        list.push(Hint::new("Enter", keys::clear(l, chosen, bytes), Act::Enter));
    }
    if !state.layout().wide() && !matches!(cleanup.cursor, Cursor::More(_)) {
        list.push(details(state, l));
    }
    let easy = cleanup.easy();
    if !easy.is_empty() {
        let label = if cleanup.all_ticked(&easy) { keys::UNTICK_ALL } else { keys::TICK_CACHES };
        list.push(hint(l, "A", label, Act::TickEasy));
    }
    if matches!(cleanup.cursor, Cursor::Head(_)) && state.layout().wide() {
        list.push(hint(l, "←→", keys::FOLD, None));
    }
    if cleanup.at_cursor().is_some_and(|e| e.finding.reveal.is_some()) {
        list.push(hint(l, "O", keys::FOLDER, Act::Reveal));
    }
    list
}

fn details(state: &State, l: Lang) -> Hint {
    if state.details {
        hint(l, "←", words::BACK, Act::Details)
    } else {
        hint(l, "→", words::DETAILS, Act::Details)
    }
}

fn startup(state: &State, l: Lang) -> Vec<Hint> {
    let mut list = Vec::new();
    if let Some(app) = state.startup.current(&state.settings.pins) {
        let label = match (app.switch, app.enabled) {
            (Switch::Settings, _) => keys::SYSTEM_PAGE,
            (Switch::Here, true) => keys::TURN_OFF,
            (Switch::Here, false) => keys::TURN_ON,
        };
        list.push(hint(l, "Space", label, Act::Toggle));
        let pin = if state.is_pinned(&app.id) { keys::UNPIN } else { keys::PIN };
        list.push(hint(l, "P", pin, Act::Pin));
        if !state.layout().wide() {
            list.push(details(state, l));
        }
    }
    list.push(hint(l, "U", keys::UNDO, Act::Undo));
    list
}

fn drawings(state: &State, l: Lang) -> Vec<Hint> {
    if state.drawings.typing {
        return vec![
            move_around(l),
            hint(l, "Enter", keys::OPEN_FILE, Act::Enter),
            hint(l, "Esc", keys::CLEAR_SEARCH, Act::Esc),
        ];
    }
    let mut list = vec![hint(l, "/", keys::FIND, Act::Find)];
    if !state.drawings.is_empty() {
        list.push(hint(l, "Enter", keys::OPEN_FILE, Act::Enter));
        if !state.layout().wide() {
            // Right belongs to the shelves, so here it is another key.
            let open = hint(l, "Space", words::DETAILS, Act::Details);
            list.push(if state.details { details(state, l) } else { open });
        }
        list.push(hint(l, "O", keys::FOLDER, Act::Reveal));
    }
    if !state.details {
        list.push(hint(l, "←→", keys::SHELVES, None));
    }
    list
}
