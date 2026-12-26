//! The four screens. They show the state and mark what can be clicked. They
//! never decide anything.

pub mod cleanup;
mod cleanup_details;
pub mod drawings;
pub mod health;
pub mod startup;

use tete_scene::Scene;
use tete_ui::Motion;
use tete_ui::{color, text};

use crate::layout::{Layout, MIN_HEIGHT, MIN_WIDTH};
use crate::state::cleanup::Cursor;
use crate::state::drawings::Drawings;
use crate::state::{Screen, State};
use crate::widgets::Ui;
use crate::words;

/// Names of the lists for the highlight that follows the cursor.
const ISSUES: &str = "issues";
const FINDINGS: &str = "findings";
const APPS: &str = "apps";
const FILES: &str = "files";
pub const RECORDS: &str = "records";

/// Tells the motion which rows are current, so that the ones that were left
/// can fade.
pub fn follow(motion: &mut Motion, state: &State) {
    motion.follow(ISSUES, &state.issue.to_string());
    motion.follow(FINDINGS, &Cursor::key(&state.cleanup.cursor));
    if let Some(app) = state.startup.current(&state.settings.pins) {
        motion.follow(APPS, &app.id);
    }
    motion.follow(FILES, &file_key(&state.drawings, state.drawings.row()));
    motion.follow(RECORDS, &state.journal.cursor.to_string());
}

/// Rows of different shelves or searches must not fade into each other.
fn file_key(drawings: &Drawings, row: usize) -> String {
    format!("{:?} {} {row}", drawings.shelf, drawings.query)
}

pub fn draw(ui: &mut Ui, scene: &mut Scene, state: &State) {
    match state.screen {
        Screen::Health => health::draw(ui, scene, state),
        Screen::Cleanup => cleanup::draw(ui, state),
        Screen::Startup => startup::draw(ui, state),
        Screen::Drawings => drawings::draw(ui, state),
    }
}

/// All there is to see in a window that is too small.
pub fn too_small(ui: &mut Ui, state: &State) {
    let (width, height) = state.size;
    let x = 2.min(width / 8);
    let room = width - 2 * x;
    let y = if height > 5 { 1 } else { 0 };
    let after = ui.paragraph(x, y, words::TOO_SMALL.get(ui.lang), room, color::INK);
    let size = words::window_size(ui.lang, state.size, (MIN_WIDTH, MIN_HEIGHT));
    ui.paragraph(x, after + y, &size, room, color::MUTED);
}

/// A heading with a quiet word at the other end of the row.
fn heading(ui: &mut Ui, area: tete_ui::Rect, title: &str, aside: &str) {
    let room = area.w - text::width(aside) - 1;
    let title = text::cut(title, room);
    ui.put(area.x, area.y, &title, tete_ui::Pen::new(color::INK).bold());
    ui.right(area.right(), area.y, aside, color::DIM);
}

/// Where the details go: next to the list, or in its place.
fn details_area(state: &State, layout: Layout) -> Option<tete_ui::Rect> {
    let split = if state.screen == Screen::Drawings { layout.drawings() } else { layout.split() };
    split.side.or(state.details.then(|| layout.sheet()))
}
