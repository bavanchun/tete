//! The drawings on this PC, with a search and a preview.

use tete_core::{Drawing, DrawingKind};
use tete_ui::canvas::Pen;
use tete_ui::{Rect, color, text};

use super::{FILES, details_area, file_key};
use crate::acts::{Act, Spot};
use crate::layout::Split;
use crate::state::drawings::{Sheet, Shelf};
use crate::state::previews::Preview;
use crate::state::{DRAWINGS_HEAD, State};
use crate::widgets::bar::{scrollbar, underline};
use crate::widgets::panel::Panel;
use crate::widgets::{Ui, cut_start, row};
use crate::words::drawings as words;

/// Room for a date and the gap before it.
const DATES: i32 = 13;
/// Room for `Revit 2027` and the gap before it.
const RELEASES: i32 = 12;

pub fn draw(ui: &mut Ui, state: &State) {
    let layout = state.layout();
    let details = details_area(state, layout);
    if let (true, Some(area)) = (state.details && !layout.wide(), details) {
        about(ui, state, area);
        return;
    }
    let split = layout.drawings();
    search(ui, state, split.list);
    shelves(ui, state, split.list);
    list(ui, state, split);
    if let Some(area) = details {
        about(ui, state, area);
    }
}

fn search(ui: &mut Ui, state: &State, area: Rect) {
    let l = ui.lang;
    let drawings = &state.drawings;
    let field = Rect::new(area.x, area.y, area.w, 1);
    let back = match (drawings.typing, ui.hovers(field)) {
        (true, _) => color::SELECTED,
        (false, true) => color::PANEL.mix(color::SELECTED, 0.5),
        (false, false) => color::PANEL,
    };
    ui.canvas.fill(field, back);
    ui.spot(field, Spot::Act(Act::Find));
    let count = words::count(l, drawings.len(), drawings.searching);
    ui.right(field.right() - 1, field.y, &count, color::MUTED);
    ui.put(field.x + 1, field.y, "/", if drawings.typing { color::MOON } else { color::DIM });
    let hint = words::HINT;
    let x = field.x + 3;
    let room = field.right() - 1 - text::width(&count) - 2 - x;
    let end = if !drawings.query.is_empty() {
        ui.put(x, field.y, &cut_start(&drawings.query, room - 1), color::INK)
    } else if drawings.typing {
        x
    } else {
        ui.put(x, field.y, &text::cut(hint.get(l), room), color::DIM)
    };
    if drawings.typing {
        ui.canvas.put(end, field.y, "▏", color::MOON);
    }
}

fn shelves(ui: &mut Ui, state: &State, area: Rect) {
    /// How long the line takes to the other shelf, in milliseconds.
    const SLIDE: f32 = 100.0;
    let l = ui.lang;
    let y = area.y + 2;
    let mut x = area.x + 1;
    let mut current = (0, 0);
    for (shelf, name) in [(Shelf::Yours, &words::YOURS), (Shelf::Samples, &words::SAMPLES)] {
        let name = name.get(l);
        let count = l.count(state.drawings.count(shelf) as u64);
        let on = state.drawings.shelf == shelf;
        let spot = Rect::new(x - 1, y, text::width(name) + text::width(&count) + 3, 2);
        let ink = if on || ui.hovers(spot) { color::INK } else { color::MUTED };
        let after = ui.put(x, y, name, ink);
        let end = ui.put(after + 1, y, &count, if on { color::MOON } else { color::DIM });
        if on {
            current = (x, end);
        }
        ui.spot(spot, Spot::Shelf(shelf));
        x = end + 3;
    }
    let from = ui.motion.tween("shelf from", current.0 as f32, SLIDE);
    let to = ui.motion.tween("shelf to", current.1 as f32, SLIDE);
    underline(ui, y + 1, from, to);
    if !state.drawings.is_empty() {
        ui.right(area.right() - DATES, y, words::SAVED_IN.get(l), color::DIM);
        ui.right(area.right(), y, words::MODIFIED.get(l), color::DIM);
    }
}

fn list(ui: &mut Ui, state: &State, split: Split) {
    let area = split.list;
    let top = area.y + DRAWINGS_HEAD - 1;
    let rows = area.h - DRAWINGS_HEAD;
    let drawings = &state.drawings;
    if drawings.is_empty() {
        ui.paragraph(area.x + 1, top, &nothing(ui, state), area.w - 4, color::MUTED);
        return;
    }
    for ((i, sheet), y) in drawings.rows().skip(drawings.top).zip(top..top + rows) {
        file_row(ui, state, sheet, i, Rect::new(area.x - 1, y, area.w + 1, 1));
    }
    scrollbar(ui, split.bar, top, rows, drawings.top, drawings.len());
    let only_samples = !drawings.searching && drawings.count(Shelf::Yours) == 0;
    if only_samples && drawings.shelf == Shelf::Samples {
        let line = words::ONLY_SAMPLES;
        let line = text::cut(line.get(ui.lang), area.w - 2);
        ui.put(area.x + 1, area.bottom() - 1, &line, color::DIM);
    }
}

/// Why the list is empty.
fn nothing(ui: &Ui, state: &State) -> String {
    let l = ui.lang;
    let drawings = &state.drawings;
    if drawings.count(drawings.shelf) > 0 {
        return words::no_match(l, &text::cut(drawings.query.trim(), 24));
    }
    let phrase = match (drawings.searching, drawings.shelf) {
        (true, _) => words::LOOKING,
        (false, Shelf::Yours) => words::NONE_OF_YOURS,
        (false, Shelf::Samples) => words::NO_SAMPLES,
    };
    phrase.get(l).to_owned()
}

/// The name without the ending that the first column already shows.
fn bare(name: &str) -> &str {
    let ending = name.rsplit_once('.').filter(|(_, e)| matches!(&*e.to_lowercase(), "rvt" | "dwg"));
    ending.map_or(name, |(bare, _)| bare)
}

fn file_row(ui: &mut Ui, state: &State, sheet: &Sheet, i: usize, area: Rect) {
    let l = ui.lang;
    let file = &sheet.file;
    let on = row::highlight(ui, FILES, &file_key(&state.drawings, i), area);
    let quiet = if on { color::MUTED } else { color::DIM };
    let kind_ink = if file.kind == DrawingKind::Revit { color::GLOW } else { quiet };
    ui.put(area.x + 2, area.y, words::kind(file.kind), kind_ink);
    let room = area.right() - DATES - RELEASES - (area.x + 6);
    let name = text::cut_middle(bare(&file.name), room);
    ui.put(area.x + 6, area.y, &name, if on { color::INK } else { color::MUTED });
    let outgrown = state.drawings.outgrown_by(file).is_some();
    let release = words::release(l, file);
    ui.right(area.right() - DATES, area.y, &release, if outgrown { color::WARN } else { quiet });
    let day = sheet.day.map_or_else(|| words::UNKNOWN.get(l).to_owned(), |day| l.date(day));
    ui.right(area.right(), area.y, &day, quiet);
    ui.spot(area, Spot::File(i));
}

fn about(ui: &mut Ui, state: &State, area: Rect) {
    let l = ui.lang;
    let mut panel = Panel::new(ui, area);
    let Some(sheet) = state.drawings.current() else {
        panel.say(ui, words::EMPTY_SHEET.get(l), color::DIM);
        return;
    };
    let file = &sheet.file;
    let paper = state.layout().paper(area);
    preview(ui, state, paper);
    panel.go_to(paper.bottom() + 1);
    let outgrown = state.drawings.outgrown_by(file);
    let warning = outgrown.map(|(old, new)| words::outgrown(l, old, new));
    // The facts and the warning always fit. What is left goes to the empty
    // rows first, and then to a second row for a long name.
    let facts = 3 + i32::from(file.backups > 0);
    let must = 1 + facts + warning.as_ref().map_or(0, |line| panel.rows(line));
    let gaps = 1 + i32::from(warning.is_some());
    let spare = panel.left() - must;
    let name = if spare > gaps { 2 * paper.w - 2 } else { paper.w };
    panel.title(ui, &text::cut_middle(&file.name, name));
    if spare > 0 {
        panel.skip();
    }
    let release_ink = if outgrown.is_some() { color::WARN } else { color::INK };
    panel.pair(ui, &words::RELEASE, &words::long_release(l, file), release_ink);
    panel.pair(ui, &words::SIZE, &l.size(file.bytes), color::INK);
    panel.pair(ui, &words::FOLDER, &file.folder, color::MUTED);
    if file.backups > 0 {
        panel.pair(ui, &words::BACKUPS, &words::backups(l, file.backups), color::MUTED);
    }
    if let Some(warning) = warning {
        if spare > 1 {
            panel.skip();
        }
        panel.say(ui, &warning, color::WARN);
    }
}

/// The picture appears from the top, three rows at a time.
fn preview(ui: &mut Ui, state: &State, paper: Rect) {
    /// Milliseconds for one band, and rows in it.
    const BAND: f32 = 30.0;
    const ROWS: i32 = 3;
    ui.canvas.fill(paper, color::PAPER);
    match state.previews.shown() {
        Some(Preview::Ready(raster, since)) => {
            let bands = (paper.h + ROWS - 1) / ROWS;
            let part = ui.motion.since(*since, BAND * bands as f32);
            let rows = ((part * bands as f32).floor() as i32 * ROWS).min(paper.h);
            ui.canvas.place(paper, raster.clone(), rows);
        }
        Some(Preview::Missing) => blank_sheet(ui, state.drawings.current().map(|s| &s.file), paper),
        Some(Preview::Waiting(since)) => {
            /// Most previews arrive sooner than this, in seconds.
            const SLOW: f64 = 0.4;
            let left = since + SLOW - ui.motion.now();
            if left > 0.0 {
                ui.motion.wake_in(left);
            } else {
                centred(ui, paper, 0, words::READING.get(ui.lang), color::DIM.into());
            }
        }
        None => {}
    }
}

/// An empty drawing sheet with its border and title block, for files without
/// a picture.
fn blank_sheet(ui: &mut Ui, file: Option<&Drawing>, paper: Rect) {
    let line = color::PAPER.mix(color::TEAL, 0.7);
    let (w, h) = (paper.w * 2, paper.h * 4);
    let (block_w, block_h) = (w / 3, (h / 5).max(6));
    ui.canvas.dots(paper.x * 2, paper.y * 4, w, h, |x, y, _| {
        let (right, bottom) = (w - 3, h - 3);
        if !(2..=right).contains(&x) || !(2..=bottom).contains(&y) {
            return None;
        }
        let border = x == 2 || x == right || y == 2 || y == bottom;
        let (left, top) = (right - block_w, bottom - block_h);
        let block = (x >= left && y == top) || (x == left && y >= top);
        let ruled = x > left && y == top + block_h / 2;
        (border || block || ruled).then_some(line)
    });
    let l = ui.lang;
    let kind = file.map(|f| words::kind(f.kind)).unwrap_or_default();
    centred(ui, paper, -1, kind, Pen::new(color::GLOW).bold());
    centred(ui, paper, 0, words::NO_PREVIEW.get(l), color::MUTED.into());
}

fn centred(ui: &mut Ui, area: Rect, offset: i32, line: &str, pen: Pen) {
    let line = text::cut(line, area.w - 4);
    let x = area.x + (area.w - text::width(&line)) / 2;
    ui.put(x, area.y + area.h / 2 + offset, &line, pen);
}
