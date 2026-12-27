//! What the scan found, what is ticked, and where the cursor is.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use tete_core::{Area, Finding, Group};

use crate::layout::keep_visible;

/// A long group shows this many rows until it is opened.
const SHORT: usize = 5;

/// Where the files of a finding are now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Here,
    /// In the Recycle Bin, under this record of the journal.
    Bin(u64),
    Gone,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub finding: Finding,
    pub place: Place,
    /// Left over from the last scan and not confirmed by this one yet.
    stale: bool,
}

impl Entry {
    pub fn here(&self) -> bool {
        self.place == Place::Here
    }

    pub fn tickable(&self) -> bool {
        self.here() && self.finding.selectable()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Cursor {
    Head(Group),
    Row(String),
    More(Group),
}

impl Cursor {
    /// A name for this line that does not change when lines move.
    pub fn key(&self) -> String {
        match self {
            Self::Head(group) => format!("h:{group:?}"),
            Self::Row(id) => format!("r:{id}"),
            Self::More(group) => format!("m:{group:?}"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Line<'a> {
    Gap,
    Head {
        group: Group,
        count: usize,
        bytes: u64,
    },
    /// Stands in for the rows of an empty group.
    Nothing,
    Row(&'a Entry),
    More {
        group: Group,
        count: usize,
        bytes: u64,
    },
}

impl Line<'_> {
    pub fn cursor(&self) -> Option<Cursor> {
        match self {
            Self::Gap | Self::Nothing => None,
            Self::Head { group, .. } => Some(Cursor::Head(*group)),
            Self::Row(entry) => Some(Cursor::Row(entry.finding.id.clone())),
            Self::More { group, .. } => Some(Cursor::More(*group)),
        }
    }

    fn is_at(&self, cursor: &Cursor) -> bool {
        match (self, cursor) {
            (Self::Head { group, .. }, Cursor::Head(at)) | (Self::More { group, .. }, Cursor::More(at)) => {
                group == at
            }
            (Self::Row(entry), Cursor::Row(id)) => entry.finding.id == *id,
            _ => false,
        }
    }
}

/// Many ticks that change one after the other.
#[derive(Debug, Clone, Default)]
pub struct Wave {
    pub started: f64,
    /// Milliseconds until this finding shows its new tick.
    pub delay: HashMap<String, f32>,
}

#[derive(Debug, Clone)]
pub struct Cleanup {
    /// By group, then largest first.
    entries: Vec<Entry>,
    ticked: HashSet<String>,
    /// The group a finding had when its tick was last decided.
    decided: HashMap<String, Group>,
    /// Findings that were put back. Somebody wanted them, so only the user
    /// ticks them again.
    wanted: HashSet<String>,
    folded: HashSet<Group>,
    /// Groups that show all of their rows.
    opened: HashSet<Group>,
    pub cursor: Cursor,
    pub top: usize,
    pub wave: Wave,
    /// When the tick of a finding last changed.
    pub changed: HashMap<String, f64>,
}

impl Default for Cleanup {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            ticked: HashSet::new(),
            decided: HashMap::new(),
            wanted: HashSet::new(),
            folded: HashSet::from([Group::Hold]),
            opened: HashSet::new(),
            cursor: Cursor::Head(Group::Junk),
            top: 0,
            wave: Wave::default(),
            changed: HashMap::new(),
        }
    }
}

fn rank(group: Group) -> usize {
    Group::ALL.iter().position(|&g| g == group).unwrap_or(Group::ALL.len())
}

fn total<'a>(entries: impl Iterator<Item = &'a Entry>) -> u64 {
    entries.map(|e| e.finding.bytes).sum()
}

// What the scan reports.
impl Cleanup {
    /// A new scan starts from the beginning. Rows stay until it proves them
    /// wrong, so the list does not collapse under the cursor.
    pub fn expect_all(&mut self) {
        self.entries.iter_mut().for_each(|e| e.stale = true);
    }

    pub fn enter(&mut self, area: Area) {
        self.entries.iter_mut().filter(|e| e.finding.area == area).for_each(|e| e.stale = true);
    }

    pub fn leave(&mut self, area: Area) {
        self.forget(|e| e.stale && e.finding.area == area);
    }

    /// The scan has seen everything.
    pub fn complete(&mut self) {
        self.forget(|e| e.stale);
    }

    fn forget(&mut self, gone: impl Fn(&Entry) -> bool) {
        self.keeping_still(|this| this.entries.retain(|e| !gone(e)));
    }

    pub fn found(&mut self, finding: Finding) {
        let id = finding.id.clone();
        let known = self.decided.insert(id.clone(), finding.group);
        if known != Some(finding.group) {
            // An old tick must not follow a finding into a more careful group.
            self.ticked.remove(&id);
            if finding.group == Group::Junk && !self.wanted.contains(&id) {
                self.ticked.insert(id.clone());
            }
        }
        if !finding.selectable() {
            self.ticked.remove(&id);
        }
        self.keeping_still(|this| {
            this.entries.retain(|e| e.finding.id != id);
            let place = |e: &Entry| (rank(e.finding.group), std::cmp::Reverse(e.finding.bytes));
            let new = Entry { finding, place: Place::Here, stale: false };
            let at = this.entries.partition_point(|e| place(e) <= place(&new));
            this.entries.insert(at, new);
        });
    }

    /// Changes the lines without moving the cursor on the screen.
    fn keeping_still(&mut self, change: impl FnOnce(&mut Self)) {
        let before = self.position();
        let group = self.group();
        change(self);
        if self.position().is_none() {
            self.cursor = Cursor::Head(group);
        }
        if let (Some(before), Some(after)) = (before, self.position()) {
            self.top = (self.top + after).saturating_sub(before);
        }
    }
}

// What was cleared.
impl Cleanup {
    pub fn recycled(&mut self, ids: &[String], record: u64) {
        for entry in self.entries.iter_mut().filter(|e| ids.contains(&e.finding.id)) {
            entry.place = Place::Bin(record);
        }
        for id in ids {
            self.ticked.remove(id);
            self.decided.remove(id);
            self.wanted.remove(id);
        }
    }

    /// Everything of this record is back where it was. It comes back unticked,
    /// because what was wanted back must be chosen again before it goes. `ids`
    /// also names what the list has forgotten or found anew since then.
    pub fn restored(&mut self, record: u64, ids: impl IntoIterator<Item = String>) {
        let mut back: HashSet<String> = ids.into_iter().collect();
        for entry in self.entries.iter_mut().filter(|e| e.place == Place::Bin(record)) {
            entry.place = Place::Here;
            self.decided.insert(entry.finding.id.clone(), entry.finding.group);
            back.insert(entry.finding.id.clone());
        }
        self.ticked.retain(|id| !back.contains(id));
        self.wanted.extend(back);
    }

    pub fn purged(&mut self, record: u64) {
        for entry in self.entries.iter_mut().filter(|e| e.place == Place::Bin(record)) {
            entry.place = Place::Gone;
        }
    }
}

// Questions about the findings.
impl Cleanup {
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.finding.id == id)
    }

    /// Findings of a group that are still on the disk.
    pub fn live(&self, group: Group) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |e| e.finding.group == group && e.here())
    }

    pub fn bytes(&self, group: Group) -> u64 {
        total(self.live(group))
    }

    pub fn is_ticked(&self, id: &str) -> bool {
        self.ticked.contains(id)
    }

    /// Everything that would be cleared now, largest first.
    pub fn chosen(&self) -> Vec<&Entry> {
        let mut chosen: Vec<&Entry> =
            self.entries.iter().filter(|e| e.tickable() && self.is_ticked(&e.finding.id)).collect();
        chosen.sort_by_key(|e| std::cmp::Reverse(e.finding.bytes));
        chosen
    }

    pub fn chosen_bytes(&self) -> u64 {
        total(self.chosen().into_iter())
    }

    /// The part of the ticked findings that takes up room on one drive.
    pub fn chosen_on(&self, root: &Path) -> u64 {
        let targets = self.chosen().into_iter().flat_map(|e| &e.finding.targets);
        targets.filter(|t| t.path.starts_with(root)).map(|t| t.bytes).sum()
    }

    /// Junk and caches: what `A` ticks together.
    pub fn easy(&self) -> Vec<String> {
        self.tickable(|g| matches!(g, Group::Junk | Group::Cache))
    }

    pub fn tickable(&self, wanted: impl Fn(Group) -> bool) -> Vec<String> {
        let entries = self.entries.iter().filter(|e| e.tickable() && wanted(e.finding.group));
        entries.map(|e| e.finding.id.clone()).collect()
    }

    pub fn all_ticked(&self, ids: &[String]) -> bool {
        ids.iter().all(|id| self.is_ticked(id))
    }
}

// The list and its cursor.
impl Cleanup {
    pub fn lines(&self) -> Vec<Line<'_>> {
        let mut lines = Vec::new();
        for group in Group::ALL {
            if !lines.is_empty() {
                lines.push(Line::Gap);
            }
            let rows: Vec<&Entry> = self.entries.iter().filter(|e| e.finding.group == group).collect();
            let live = || rows.iter().copied().filter(|e| e.here());
            lines.push(Line::Head { group, count: live().count(), bytes: total(live()) });
            if self.folded.contains(&group) {
                continue;
            }
            if rows.is_empty() {
                lines.push(Line::Nothing);
            }
            let whole = self.opened.contains(&group) || rows.len() <= SHORT + 1;
            let shown = if whole { rows.len() } else { SHORT };
            lines.extend(rows[..shown].iter().copied().map(Line::Row));
            if !whole {
                let hidden = &rows[shown..];
                let bytes = total(hidden.iter().copied());
                lines.push(Line::More { group, count: hidden.len(), bytes });
            }
        }
        lines
    }

    fn position(&self) -> Option<usize> {
        self.lines().iter().position(|line| line.is_at(&self.cursor))
    }

    pub fn at_cursor(&self) -> Option<&Entry> {
        match &self.cursor {
            Cursor::Row(id) => self.entry(id),
            _ => None,
        }
    }

    /// The group the cursor is in.
    pub fn group(&self) -> Group {
        match &self.cursor {
            Cursor::Head(group) | Cursor::More(group) => *group,
            Cursor::Row(id) => self.entry(id).map_or(Group::Junk, |e| e.finding.group),
        }
    }

    pub fn step(&mut self, by: i32) {
        let stops: Vec<Cursor> = self.lines().iter().filter_map(Line::cursor).collect();
        let at = stops.iter().position(|c| *c == self.cursor).unwrap_or(0);
        let next = at.saturating_add_signed(by as isize).min(stops.len().saturating_sub(1));
        if let Some(cursor) = stops.into_iter().nth(next) {
            self.cursor = cursor;
        }
    }

    /// Scrolls until the cursor is visible, together with its heading.
    pub fn scroll(&mut self, rows: usize) {
        let lines = self.lines();
        let at = lines.iter().position(|line| line.is_at(&self.cursor)).unwrap_or(0);
        let under_heading = at > 0 && matches!(lines[at - 1], Line::Head { .. });
        self.top = keep_visible(self.top, at - usize::from(under_heading), at, rows, lines.len());
    }

    pub fn is_folded(&self, group: Group) -> bool {
        self.folded.contains(&group)
    }

    pub fn fold(&mut self, group: Group, folded: bool) {
        if folded {
            self.folded.insert(group);
            self.cursor = Cursor::Head(group);
        } else {
            self.folded.remove(&group);
        }
    }

    /// Shows all rows of a long group and goes to the first new one.
    pub fn open(&mut self, group: Group) {
        self.opened.insert(group);
        let new = self.entries.iter().filter(|e| e.finding.group == group).nth(SHORT);
        if let Some(entry) = new {
            self.cursor = Cursor::Row(entry.finding.id.clone());
        }
    }

    /// Goes to a finding, wherever it hides.
    pub fn show(&mut self, id: &str) {
        let Some(entry) = self.entry(id) else { return };
        let group = entry.finding.group;
        self.folded.remove(&group);
        self.cursor = Cursor::Row(id.to_owned());
        if self.position().is_none() {
            self.opened.insert(group);
        }
    }
}

// Ticking.
impl Cleanup {
    pub fn tick(&mut self, id: &str, on: bool, now: f64) {
        self.wave.delay.clear();
        self.set(id, on, now);
    }

    pub fn tick_all(&mut self, ids: &[String], on: bool, now: f64) {
        /// The next row follows after this long, in milliseconds.
        const STEP: f32 = 25.0;
        /// However many rows there are, the wave ends after this.
        const LONGEST: f32 = 250.0;
        let changing: Vec<&String> = ids.iter().filter(|id| self.is_ticked(id) != on).collect();
        let step = STEP.min(LONGEST / changing.len().max(1) as f32);
        let delay = changing.iter().enumerate().map(|(i, id)| ((*id).clone(), i as f32 * step)).collect();
        self.wave = Wave { started: now, delay };
        ids.iter().for_each(|id| self.set(id, on, now));
    }

    fn set(&mut self, id: &str, on: bool, now: f64) {
        let changed = if on { self.ticked.insert(id.to_owned()) } else { self.ticked.remove(id) };
        if changed {
            self.changed.insert(id.to_owned(), now);
        }
    }
}
