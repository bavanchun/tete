//! The Revit and AutoCAD files, and the search over them.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local};
use tete_core::{Drawing, DrawingKind};

use crate::fold::{fold, matches};
use crate::layout::keep_visible;

/// Longer than any search that makes sense.
const LONGEST_QUERY: usize = 60;

#[derive(Debug, Clone)]
pub struct Sheet {
    pub file: Drawing,
    /// When it was changed. `None` if the date makes no sense.
    pub day: Option<DateTime<Local>>,
    /// What a search looks at.
    folded: String,
}

impl Sheet {
    fn new(file: Drawing) -> Self {
        let kind = match file.kind {
            DrawingKind::Revit => "rvt revit",
            DrawingKind::AutoCad => "dwg autocad",
        };
        let release = file.release.map(|r| r.to_string()).unwrap_or_default();
        let folded = fold(&format!("{} {} {release} {kind}", file.name, file.folder));
        Self { day: local(file.modified), folded, file }
    }
}

fn local(at: SystemTime) -> Option<DateTime<Local>> {
    let since = at.duration_since(UNIX_EPOCH).ok()?;
    let utc = DateTime::from_timestamp(i64::try_from(since.as_secs()).ok()?, 0)?;
    Some(utc.with_timezone(&Local))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shelf {
    Yours,
    Samples,
}

#[derive(Debug, Clone)]
pub struct Drawings {
    /// Newest first.
    sheets: Vec<Sheet>,
    /// Files still arrive.
    pub searching: bool,
    /// Files that this search has reported so far.
    confirmed: HashSet<PathBuf>,
    pub shelf: Shelf,
    /// The user picked a shelf, so it is not changed for them any more.
    picked: bool,
    pub query: String,
    pub typing: bool,
    /// Positions of the sheets on the shelf that match the search.
    shown: Vec<usize>,
    /// `None` stays on the first row while files arrive.
    cursor: Option<PathBuf>,
    pub top: usize,
}

impl Default for Drawings {
    fn default() -> Self {
        Self {
            sheets: Vec::new(),
            searching: true,
            confirmed: HashSet::new(),
            shelf: Shelf::Yours,
            picked: false,
            query: String::new(),
            typing: false,
            shown: Vec::new(),
            cursor: None,
            top: 0,
        }
    }
}

// Files arrive.
impl Drawings {
    /// Looks for files again. What is known stays until the search is over.
    pub fn restart(&mut self) {
        self.searching = true;
        self.confirmed.clear();
    }

    pub fn hear(&mut self, files: Vec<Drawing>) {
        let row = self.row();
        let paths: HashSet<&Path> = files.iter().map(|f| f.path.as_path()).collect();
        self.sheets.retain(|s| !paths.contains(s.file.path.as_path()));
        self.confirmed.extend(files.iter().map(|f| f.path.clone()));
        self.sheets.extend(files.into_iter().map(Sheet::new));
        self.sheets.sort_by(|a, b| {
            b.file.modified.cmp(&a.file.modified).then_with(|| a.file.name.cmp(&b.file.name))
        });
        self.refresh(row);
    }

    pub fn finish(&mut self) {
        let row = self.row();
        self.searching = false;
        self.sheets.retain(|s| self.confirmed.contains(&s.file.path));
        self.confirmed.clear();
        if !self.picked && self.count(Shelf::Yours) == 0 && self.count(Shelf::Samples) > 0 {
            self.shelf = Shelf::Samples;
        }
        self.refresh(row);
    }

    /// Picks the rows again. `row` is where the cursor was before.
    fn refresh(&mut self, row: usize) {
        let query = fold(&self.query);
        let samples = self.shelf == Shelf::Samples;
        let fits = |s: &Sheet| s.file.sample == samples && matches(&s.folded, &query);
        self.shown = (0..self.sheets.len()).filter(|&i| fits(&self.sheets[i])).collect();
        if self.cursor.is_some() {
            // New files above must not push the current row down the screen.
            self.top = (self.top + self.row()).saturating_sub(row);
        }
    }
}

// Questions.
impl Drawings {
    pub fn count(&self, shelf: Shelf) -> usize {
        self.sheets.iter().filter(|s| s.file.sample == (shelf == Shelf::Samples)).count()
    }

    pub fn len(&self) -> usize {
        self.shown.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    pub fn rows(&self) -> impl Iterator<Item = (usize, &Sheet)> {
        self.shown.iter().map(|&i| &self.sheets[i]).enumerate()
    }

    /// The row of the cursor.
    pub fn row(&self) -> usize {
        let Some(path) = &self.cursor else { return 0 };
        self.shown.iter().position(|&i| self.sheets[i].file.path == *path).unwrap_or(0)
    }

    pub fn current(&self) -> Option<&Sheet> {
        self.shown.get(self.row()).map(|&i| &self.sheets[i])
    }

    /// The newest Revit on this PC, judged by the samples it brought along.
    /// Files of the user say nothing: they may come from someone else.
    pub fn installed_revit(&self) -> Option<u16> {
        let samples = self.sheets.iter().filter(|s| s.file.sample && s.file.kind == DrawingKind::Revit);
        samples.filter_map(|s| s.file.release).max()
    }

    /// The Revit that would open this file and make it unreadable for the
    /// older one that wrote it.
    pub fn outgrown_by(&self, file: &Drawing) -> Option<(u16, u16)> {
        let (old, new) = (file.release?, self.installed_revit()?);
        (file.kind == DrawingKind::Revit && old < new).then_some((old, new))
    }
}

// Cursor, shelves and search.
impl Drawings {
    pub fn select(&mut self, row: usize) {
        let sheet = self.shown.get(row).map(|&i| &self.sheets[i]);
        self.cursor = sheet.map(|s| s.file.path.clone());
    }

    pub fn step(&mut self, by: i32) {
        let last = self.len().saturating_sub(1);
        self.select(self.row().saturating_add_signed(by as isize).min(last));
    }

    pub fn scroll(&mut self, rows: usize) {
        self.top = keep_visible(self.top, self.row(), self.row(), rows, self.len());
    }

    pub fn show_shelf(&mut self, shelf: Shelf) {
        self.picked = true;
        self.shelf = shelf;
        self.rewind();
    }

    pub fn other_shelf(&mut self) {
        self.show_shelf(match self.shelf {
            Shelf::Yours => Shelf::Samples,
            Shelf::Samples => Shelf::Yours,
        });
    }

    pub fn type_char(&mut self, c: char) {
        if self.query.chars().count() < LONGEST_QUERY {
            self.query.push(c);
            self.rewind();
        }
    }

    pub fn erase(&mut self) {
        self.query.pop();
        self.rewind();
    }

    pub fn clear_search(&mut self) {
        self.typing = false;
        self.query.clear();
        self.rewind();
    }

    fn rewind(&mut self) {
        self.cursor = None;
        self.top = 0;
        self.refresh(0);
    }
}
