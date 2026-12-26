//! Everything that was changed, and what can still be undone.

use chrono::{DateTime, Local};
use tete_core::{Record, RecordKind, RecordState};

use crate::layout::keep_visible;

#[derive(Debug, Clone, Copy)]
pub enum Line<'a> {
    Gap,
    Day(DateTime<Local>),
    /// A record and its position among all of them.
    Record(usize, &'a Record),
}

#[derive(Debug, Clone, Default)]
pub struct Journal {
    /// Newest first.
    records: Vec<Record>,
    pub cursor: usize,
    pub top: usize,
    /// Records whose undo was asked for and has not been answered.
    undoing: Vec<u64>,
}

impl Journal {
    pub fn hear(&mut self, records: Vec<Record>) {
        self.records = records;
        self.cursor = self.cursor.min(self.records.len().saturating_sub(1));
    }

    pub fn record(&self, id: u64) -> Option<&Record> {
        self.records.iter().find(|r| r.id == id)
    }

    pub fn at_cursor(&self) -> Option<&Record> {
        self.records.get(self.cursor)
    }

    fn can_undo(&self, record: &Record) -> bool {
        record.state == RecordState::Open && !self.undoing.contains(&record.id)
    }

    /// The last change that can be taken back.
    pub fn newest_open(&self) -> Option<u64> {
        self.records.iter().find(|r| self.can_undo(r)).map(|r| r.id)
    }

    /// Notes that a record is being undone. False if it cannot be.
    pub fn start_undo(&mut self, id: u64) -> bool {
        let possible = self.record(id).is_none_or(|r| self.can_undo(r)) && !self.undoing.contains(&id);
        if possible {
            self.undoing.push(id);
        }
        possible
    }

    pub fn undone(&mut self, id: u64) {
        self.undoing.retain(|&u| u != id);
        if let Some(record) = self.records.iter_mut().find(|r| r.id == id) {
            record.state = RecordState::Undone;
        }
    }

    /// Something went wrong, so everything may be tried again.
    pub fn release(&mut self) {
        self.undoing.clear();
    }

    /// Records whose files wait in the Recycle Bin.
    pub fn waiting(&self) -> impl Iterator<Item = &Record> {
        self.records
            .iter()
            .filter(|r| r.state == RecordState::Open && matches!(r.kind, RecordKind::Recycled { .. }))
    }

    pub fn waiting_bytes(&self) -> u64 {
        self.waiting().map(bytes_of).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn lines(&self) -> Vec<Line<'_>> {
        let mut lines = Vec::new();
        let mut day = None;
        for (i, record) in self.records.iter().enumerate() {
            let date = record.at.date_naive();
            if day != Some(date) {
                if day.is_some() {
                    lines.push(Line::Gap);
                }
                lines.push(Line::Day(record.at));
                day = Some(date);
            }
            lines.push(Line::Record(i, record));
        }
        lines
    }

    pub fn step(&mut self, by: i32) {
        let last = self.records.len().saturating_sub(1);
        self.cursor = self.cursor.saturating_add_signed(by as isize).min(last);
    }

    pub fn scroll(&mut self, rows: usize) {
        let lines = self.lines();
        let at = lines.iter().position(|l| matches!(l, Line::Record(i, _) if *i == self.cursor)).unwrap_or(0);
        let under_day = at > 0 && matches!(lines[at - 1], Line::Day(_));
        self.top = keep_visible(self.top, at - usize::from(under_day), at, rows, lines.len());
    }
}

pub fn bytes_of(record: &Record) -> u64 {
    match record.kind {
        RecordKind::Recycled { bytes, .. } | RecordKind::Purged { bytes, .. } => bytes,
        RecordKind::Startup { .. } | RecordKind::Pinned { .. } => 0,
    }
}
