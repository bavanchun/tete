//! Everything Tê Tê has changed, day by day.

use tete_core::{Record, RecordState};
use tete_ui::canvas::Pen;
use tete_ui::{Rect, color, text};

use super::Sheet;
use crate::acts::{Act, Spot};
use crate::screens::RECORDS;
use crate::state::State;
use crate::state::journal::Line;
use crate::state::overlay::{Overlay, log_rows};
use crate::widgets::bar::scrollbar;
use crate::widgets::footer::{Hint, hints};
use crate::widgets::{Ui, row};
use crate::words::{dialogs as words, keys};

pub fn draw(ui: &mut Ui, state: &State, overlay: &Overlay) {
    const WIDTH: i32 = 72;
    let l = ui.lang;
    let lines = state.journal.lines();
    let rows = (lines.len() as i32).clamp(1, log_rows(state.size.1));
    Sheet::open(ui, overlay, (WIDTH, rows + 8)).show(ui, overlay, |ui, area| {
        ui.put(area.x + 4, area.y + 2, words::LOG.get(l), Pen::new(color::INK).bold());
        let top = area.y + 4;
        if state.journal.is_empty() {
            ui.put(area.x + 4, top, words::LOG_EMPTY.get(l), color::MUTED);
        }
        for (line, y) in lines.iter().skip(state.journal.top).zip(top..top + rows) {
            match line {
                Line::Gap => {}
                Line::Day(day) => {
                    ui.put(area.x + 4, y, &l.date(*day), color::DIM);
                }
                Line::Record(i, record) => {
                    record_row(ui, record, *i, Rect::new(area.x + 2, y, area.w - 4, 1));
                }
            }
        }
        scrollbar(ui, area.right() - 1, top, rows, state.journal.top, lines.len());
        let mut choices = vec![Hint::new("Esc", words::CLOSE_LOG.get(l), Act::Esc)];
        if state.journal.at_cursor().is_some_and(|r| r.state == RecordState::Open) {
            choices.insert(0, Hint::new("U", words::UNDO_LINE.get(l), Act::Undo));
        }
        choices.push(Hint::new("L", keys::other_language(l), Act::Language));
        hints(ui, area.x + 4, area.bottom() - 2, area.right(), &choices);
    });
}

fn record_row(ui: &mut Ui, record: &Record, i: usize, area: Rect) {
    let l = ui.lang;
    let on = row::highlight(ui, RECORDS, &i.to_string(), area);
    let quiet = if on { color::MUTED } else { color::DIM };
    ui.put(area.x + 2, area.y, &l.time(record.at), quiet);
    let state = words::record_state(record);
    let state = state.get(l);
    let open = record.state == RecordState::Open;
    let end = area.right() - 2;
    ui.right(end, area.y, state, if open { color::MOON } else { quiet });
    let x = area.x + 9;
    let line = text::cut(&words::record(l, record), end - text::width(state) - 2 - x).into_owned();
    ui.put(x, area.y, &line, if on { color::INK } else { color::MUTED });
    ui.spot(area, Spot::Record(i));
}
