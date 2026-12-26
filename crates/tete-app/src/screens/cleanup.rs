//! The findings in their groups, and what clearing them would bring.

use tete_core::Group;
use tete_ui::canvas::Pen;
use tete_ui::{Rect, color, text};

use super::{FINDINGS, cleanup_details, details_area};
use crate::acts::{Act, Spot};
use crate::layout::Split;
use crate::state::cleanup::{Entry, Line, Place};
use crate::state::scan::Scan;
use crate::state::{CLEANUP_FOOT, CLEANUP_HEAD, State};
use crate::widgets::bar::{Bar, scrollbar};
use crate::widgets::footer::{Hint, hints};
use crate::widgets::{Ui, row};
use crate::words::{cleanup as words, items, keys};

/// Cells from the start of the reasons to the end of the sizes.
const REASONS: i32 = 32;
/// Narrower lists leave the reasons to the details.
const WITH_REASONS: i32 = 60;

pub fn draw(ui: &mut Ui, state: &State) {
    let layout = state.layout();
    let details = details_area(state, layout);
    if let (true, Some(area)) = (state.details && !layout.wide(), details) {
        cleanup_details::draw(ui, state, area);
        return;
    }
    let split = layout.split();
    summary(ui, state, split.list);
    list(ui, state, split);
    status(ui, state, split.list);
    if let Some(area) = details {
        cleanup_details::draw(ui, state, area);
    }
}

/// How much there is, and what the drive would look like afterwards.
fn summary(ui: &mut Ui, state: &State, area: Rect) {
    let l = ui.lang;
    let (junk, caches) = (state.cleanup.bytes(Group::Junk), state.cleanup.bytes(Group::Cache));
    let title = if state.scan.running() {
        words::LOOKING.get(l).to_owned()
    } else if junk > 0 {
        words::found(l, junk, caches)
    } else if state.journal.waiting().next().is_some() {
        words::IN_THE_BIN.get(l).to_owned()
    } else if state.scan.complete() {
        words::CLEAN.get(l).to_owned()
    } else {
        words::NO_JUNK_YET.get(l).to_owned()
    };
    let mut room = area.w;
    if let Some(drive) = state.pc.system_drive() {
        let chosen = ui.motion.tween("chosen", state.cleanup.chosen_on(&drive.root) as f32, 160.0) as u64;
        let label = if chosen > 0 {
            words::free_later(l, &drive.name, drive.free + chosen)
        } else {
            words::free_now(l, &drive.name, drive.free)
        };
        // The figure gives way when both do not fit.
        if text::width(&title) + 2 + text::width(&label) <= area.w {
            ui.right(area.right(), area.y, &label, color::MUTED);
            room -= text::width(&label) + 2;
        }
        gain(ui, area, drive.total, drive.free, chosen);
    }
    ui.put(area.x, area.y, &text::cut(&title, room), Pen::new(color::INK).bold());
}

/// The system drive as a bar, with the part that would become free.
fn gain(ui: &mut Ui, area: Rect, total: u64, free: u64, chosen: u64) {
    let y = area.y + 1;
    let total = total.max(1) as f32;
    let used = 1.0 - free as f32 / total;
    let bar = Bar { x: area.x, y, width: area.w, ink: color::TEAL, back: color::LINE };
    bar.draw(ui, used);
    if chosen > 0 {
        let column = |part: f32| (part * area.w as f32).round() as i32;
        let end = column(used);
        let start = column(used - chosen as f32 / total).clamp(0, (end - 1).max(0));
        for x in start..end {
            ui.canvas.put(area.x + x, y, "━", color::MOON);
        }
    }
}

fn list(ui: &mut Ui, state: &State, split: Split) {
    let area = split.list;
    let top = area.y + CLEANUP_HEAD;
    let rows = area.h - CLEANUP_HEAD - CLEANUP_FOOT;
    let lines = state.cleanup.lines();
    for (line, y) in lines.iter().skip(state.cleanup.top).zip(top..top + rows) {
        let row_area = Rect::new(area.x - 1, y, area.w + 1, 1);
        let Some(cursor) = line.cursor() else {
            if matches!(line, Line::Nothing) {
                nothing(ui, state, area.x + 5, y);
            }
            continue;
        };
        let on = row::highlight(ui, FINDINGS, &cursor.key(), row_area);
        ui.spot(row_area, Spot::Line(cursor.clone()));
        match line {
            Line::Head { group, count, bytes } => {
                head(ui, state, row_area, on, *group, (*count, *bytes));
            }
            Line::More { group, count, bytes } => {
                more(ui, row_area, on, (*count, *bytes));
                ui.spot(row_area, Spot::More(*group));
            }
            Line::Row(entry) => {
                finding(ui, state, row_area, on, entry);
                if entry.tickable() {
                    ui.spot(Rect::new(area.x + 2, y, 3, 1), Spot::Tick(cursor));
                }
            }
            Line::Gap | Line::Nothing => {}
        }
    }
    scrollbar(ui, split.bar, top, rows, state.cleanup.top, lines.len());
}

/// Stands in for the rows of an empty group, and says how sure that is.
fn nothing(ui: &mut Ui, state: &State, x: i32, y: i32) {
    let phrase = match state.scan {
        Scan::Running { .. } => words::CHECKING,
        Scan::Stopped { .. } => words::NOT_REACHED,
        Scan::Finished { .. } => words::NOTHING,
    };
    ui.put(x, y, phrase.get(ui.lang), color::DIM);
}

fn head(ui: &mut Ui, state: &State, area: Rect, on: bool, group: Group, (count, bytes): (usize, u64)) {
    let l = ui.lang;
    let quiet = if on { color::MUTED } else { color::DIM };
    let about = words::group(group);
    ui.canvas.put(area.x + 2, area.y, if state.cleanup.is_folded(group) { "▸" } else { "▾" }, quiet);
    ui.spot(Rect::new(area.x, area.y, 5, 1), Spot::Fold(group));
    let ink = if group == Group::Hold && !on { color::MUTED } else { color::INK };
    let end = ui.put(area.x + 4, area.y, about.name.get(l), Pen::new(ink).bold());
    if count == 0 {
        return;
    }
    ui.put(end + 2, area.y, &items(l, count as u64), quiet);
    if area.w > WITH_REASONS {
        ui.put(area.right() - REASONS, area.y, about.short.get(l), quiet);
    }
    let ink = if group == Group::Junk { color::MOON } else { color::MUTED };
    ui.right(area.right(), area.y, &l.size(bytes), ink);
}

fn more(ui: &mut Ui, area: Rect, on: bool, (count, bytes): (usize, u64)) {
    let quiet = if on { color::MUTED } else { color::DIM };
    ui.canvas.put(area.x + 4, area.y, "▸", quiet);
    ui.put(area.x + 6, area.y, &words::more(ui.lang, count), if on { color::INK } else { color::MUTED });
    ui.right(area.right(), area.y, &ui.lang.size(bytes), quiet);
}

/// Is the row ticked, as far as the eye is concerned? When many change at
/// once, they do so one after the other.
fn looks_ticked(ui: &Ui, state: &State, id: &str) -> bool {
    let ticked = state.cleanup.is_ticked(id);
    let wave = &state.cleanup.wave;
    let waiting = wave.delay.get(id).is_some_and(|&ms| ms > 0.0 && ui.motion.since(wave.started, ms) < 1.0);
    ticked != waiting
}

fn finding(ui: &mut Ui, state: &State, area: Rect, on: bool, entry: &Entry) {
    /// How long a size glows after its tick changed, in milliseconds.
    const GLOW: f32 = 200.0;
    let l = ui.lang;
    let finding = &entry.finding;
    let quiet = if on { color::MUTED } else { color::DIM };
    let (mark, mark_ink) = match entry.place {
        Place::Gone => ("✓", color::GOOD),
        Place::Bin(_) => ("○", color::MOON),
        Place::Here if !entry.tickable() => ("·", quiet),
        Place::Here if looks_ticked(ui, state, &finding.id) => ("■", color::MOON),
        Place::Here => ("□", color::MUTED),
    };
    ui.canvas.put(area.x + 4, area.y, mark, mark_ink);
    let ink = match (entry.here(), finding.group == Group::Hold, on) {
        (false, ..) => quiet,
        (true, true, false) => color::DIM,
        (true, _, true) => color::INK,
        (true, false, false) => color::MUTED,
    };
    let size = l.size(finding.bytes);
    let sizes = area.right() - text::width(&size);
    let reasons = area.right() - REASONS;
    let with_reasons = area.w > WITH_REASONS;
    let name_end = if with_reasons { reasons } else { sizes } - 2;
    let name = text::cut(finding.name.get(l), name_end - area.x - 6);
    ui.put(area.x + 6, area.y, &name, ink);
    if with_reasons {
        let reason = match entry.place {
            Place::Gone => &words::GONE,
            Place::Bin(_) => &words::BINNED,
            Place::Here => &finding.reason,
        };
        ui.put(reasons, area.y, &text::cut(reason.get(l), sizes - reasons - 1), quiet);
    }
    let changed = state.cleanup.changed.get(&finding.id);
    let glow = changed.map_or(0.0, |&at| 1.0 - ui.motion.since(at, GLOW));
    ui.put(sizes, area.y, &size, ink.mix(color::MOON, glow));
}

/// What is still open always stands here.
fn status(ui: &mut Ui, state: &State, area: Rect) {
    let l = ui.lang;
    let y = area.bottom() - 1;
    let waiting = state.journal.waiting_bytes();
    let line = match state.scan {
        Scan::Running { .. } => words::progress(l, state.scan),
        _ if state.journal.waiting().next().is_some() => {
            let end = ui.put(area.x, y, &words::waiting(l, waiting), color::MOON);
            let choices = [
                Hint::new("X", keys::DELETE.get(l), Act::Purge),
                Hint::new("U", keys::PUT_BACK.get(l), Act::Undo),
            ];
            hints(ui, end + 3, y, area.right() + 1, &choices);
            return;
        }
        Scan::Stopped { done, .. } => words::halted(l, done),
        Scan::Finished { at, skipped } => words::finished(l, at, skipped),
    };
    let ink = if state.scan.running() { color::MUTED } else { color::DIM };
    ui.put(area.x, y, &text::cut(&line, area.w), ink);
}
