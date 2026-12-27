//! What the lines of the journal add up to.

use std::collections::BTreeMap;
use std::mem::discriminant;
use std::path::PathBuf;

use chrono::{DateTime, Local};
use tete_core::journal::Moved;
use tete_core::{Identity, Record, RecordKind, RecordState, TrashRef};

use super::line::{Event, Line};

/// How far one item got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// Announced, and no word since.
    Leaving,
    Kept,
    InTrash(TrashRef),
    /// Announced to go back, and no word since.
    Returning(TrashRef),
    /// Announced to be deleted for good, and no word since.
    Purging(TrashRef),
    Restored(TrashRef),
    Purged(TrashRef),
    /// In the bin once, and removed from it by somebody else.
    Emptied(TrashRef),
    /// Never seen again after it was announced.
    Lost,
}

impl Stage {
    /// Where the item is or was in the bin, if it ever got there.
    fn trash_ref(&self) -> Option<&TrashRef> {
        match self {
            Self::InTrash(item)
            | Self::Returning(item)
            | Self::Purging(item)
            | Self::Restored(item)
            | Self::Purged(item)
            | Self::Emptied(item) => Some(item),
            Self::Leaving | Self::Kept | Self::Lost => None,
        }
    }

    fn is_unsettled(&self) -> bool {
        matches!(self, Self::Leaving | Self::Returning(_) | Self::Purging(_))
    }

    /// Could it turn out that it is gone?
    fn can_vanish(&self) -> bool {
        !matches!(self, Self::Kept | Self::Purged(_) | Self::Emptied(_) | Self::Lost)
    }

    /// Could it still be put back?
    fn is_open(&self) -> bool {
        matches!(self, Self::InTrash(_) | Self::Returning(_) | Self::Purging(_))
    }
}

#[derive(Debug, Clone)]
pub struct Item {
    /// The number of the line that announced it.
    pub seq: u64,
    pub record: u64,
    pub finding: String,
    pub path: PathBuf,
    pub identity: Identity,
    pub bytes: u64,
    pub is_dir: Option<bool>,
    pub stage: Stage,
    purge: Option<u64>,
}

#[derive(Debug)]
enum Entry {
    Recycled,
    Purged,
    Switch { kind: RecordKind, state: RecordState },
}

#[derive(Debug, Default)]
pub struct State {
    records: BTreeMap<u64, (DateTime<Local>, Entry)>,
    items: BTreeMap<u64, Item>,
    /// The number for the next line.
    pub next: u64,
}

impl State {
    /// Does the line make sense here?
    ///
    /// What is finished stays finished: no line can put a restored or deleted
    /// item into the bin again. Between the steps of an item that is still
    /// open, any order will do, because a line in between may be damaged.
    pub fn accepts(&self, line: &Line) -> bool {
        let is = |item: &u64, stage: fn(&Stage) -> bool| {
            self.items.get(item).is_some_and(|item| stage(&item.stage))
        };
        let fits = match &line.event {
            Event::Intent { record, identity, .. } => {
                identity.identity().is_some()
                    && self.is_new(line.seq)
                    && self.can_join(*record, line.seq, &Entry::Recycled)
            }
            // Only the first answer about an item that was announced counts.
            Event::Trashed { item, .. } | Event::Kept { item, .. } => {
                is(item, |stage| *stage == Stage::Leaving)
            }
            Event::Gone { item } => is(item, Stage::can_vanish),
            Event::UndoIntent { item }
            | Event::Restored { item }
            | Event::Purged { item }
            | Event::StillTrashed { item } => is(item, Stage::is_open),
            Event::PurgeIntent { record, item } => {
                is(item, Stage::is_open) && self.can_join(*record, line.seq, &Entry::Purged)
            }
            Event::Startup { .. } | Event::Pinned { .. } => self.is_new(line.seq),
            Event::Undone { record } | Event::Final { record } => self.is_open_switch(*record),
        };
        fits && line.time().is_some()
    }

    /// `None` if the line is not accepted. Then it changes nothing.
    pub fn apply(&mut self, line: &Line) -> Option<()> {
        self.accepts(line).then_some(())?;
        let at = line.time()?;
        match &line.event {
            Event::Intent { record, finding, path, identity, bytes, is_dir, .. } => {
                let identity = identity.identity()?;
                self.join(*record, at, Entry::Recycled);
                self.items.insert(
                    line.seq,
                    Item {
                        seq: line.seq,
                        record: *record,
                        finding: finding.clone(),
                        path: PathBuf::from(path),
                        identity,
                        bytes: *bytes,
                        is_dir: *is_dir,
                        stage: Stage::Leaving,
                        purge: None,
                    },
                );
            }
            Event::Trashed { item, trash_ref } => {
                self.items.get_mut(item)?.stage = Stage::InTrash(TrashRef(trash_ref.clone()));
            }
            Event::Kept { item, .. } => self.items.get_mut(item)?.stage = Stage::Kept,
            Event::Gone { item } => {
                let item = self.items.get_mut(item)?;
                let place = item.stage.trash_ref().cloned();
                item.stage = place.map_or(Stage::Lost, Stage::Emptied);
            }
            Event::UndoIntent { item } => self.advance(*item, Stage::Returning)?,
            Event::Restored { item } => self.advance(*item, Stage::Restored)?,
            Event::PurgeIntent { record, item } => {
                self.join(*record, at, Entry::Purged);
                self.advance(*item, Stage::Purging)?;
                self.items.get_mut(item)?.purge = Some(*record);
            }
            Event::Purged { item } => self.advance(*item, Stage::Purged)?,
            Event::StillTrashed { item } => {
                self.advance(*item, Stage::InTrash)?;
                self.items.get_mut(item)?.purge = None;
            }
            Event::Startup { id, name, enabled } => {
                let kind = RecordKind::Startup { id: id.clone(), name: name.clone(), enabled: *enabled };
                self.switch(line.seq, at, kind);
            }
            Event::Pinned { name, pinned } => {
                let kind = RecordKind::Pinned { name: name.clone(), pinned: *pinned };
                self.switch(line.seq, at, kind);
            }
            Event::Undone { record } => self.close(*record, RecordState::Undone)?,
            Event::Final { record } => self.close(*record, RecordState::Final)?,
        }
        Some(())
    }

    /// No item and no record has this number yet.
    fn is_new(&self, seq: u64) -> bool {
        !self.items.contains_key(&seq) && !self.records.contains_key(&seq)
    }

    /// Could line `seq` be a part of this record?
    fn can_join(&self, record: u64, seq: u64, entry: &Entry) -> bool {
        let known = self.records.get(&record);
        record <= seq && known.is_none_or(|(_, known)| discriminant(known) == discriminant(entry))
    }

    /// Opens the record if needed. That is not always done by its first line,
    /// which may be damaged.
    fn join(&mut self, record: u64, at: DateTime<Local>, entry: Entry) {
        self.records.entry(record).or_insert((at, entry));
    }

    /// The next step of an item that is in the bin.
    fn advance(&mut self, item: u64, to: impl Fn(TrashRef) -> Stage) -> Option<()> {
        let item = self.items.get_mut(&item)?;
        item.stage = to(item.stage.trash_ref()?.clone());
        Some(())
    }

    fn switch(&mut self, seq: u64, at: DateTime<Local>, kind: RecordKind) {
        let state = RecordState::Open;
        self.records.insert(seq, (at, Entry::Switch { kind, state }));
    }

    fn close(&mut self, record: u64, to: RecordState) -> Option<()> {
        match &mut self.records.get_mut(&record)?.1 {
            Entry::Switch { state, .. } => *state = to,
            Entry::Recycled | Entry::Purged => return None,
        }
        Some(())
    }

    /// Is this an open startup or pinned record?
    pub fn is_open_switch(&self, record: u64) -> bool {
        matches!(self.records.get(&record), Some((_, Entry::Switch { state: RecordState::Open, .. })))
    }

    /// The items of a run of the cleaner, or `None` if it was none.
    pub fn items_of(&self, record: u64) -> Option<Vec<Item>> {
        matches!(self.records.get(&record)?.1, Entry::Recycled).then(|| {
            let items = self.items.values();
            items.filter(|item| item.record == record).cloned().collect()
        })
    }

    /// Items whose last announcement has no answer.
    pub fn unsettled(&self) -> Vec<Item> {
        let items = self.items.values();
        items.filter(|item| item.stage.is_unsettled()).cloned().collect()
    }

    /// Items that should be lying in the bin, and where.
    pub fn in_trash(&self) -> Vec<(u64, TrashRef)> {
        self.items
            .values()
            .filter_map(|item| match &item.stage {
                Stage::InTrash(place) => Some((item.seq, place.clone())),
                _ => None,
            })
            .collect()
    }

    /// Newest first. A run in which everything stayed is left out.
    pub fn records(&self) -> Vec<Record> {
        self.records
            .iter()
            .rev()
            .filter_map(|(id, (at, entry))| {
                let (kind, state) = match entry {
                    Entry::Recycled => self.recycled(*id)?,
                    Entry::Purged => self.purged(*id)?,
                    Entry::Switch { kind, state } => (kind.clone(), *state),
                };
                Some(Record { id: *id, at: *at, kind, state })
            })
            .collect()
    }

    fn recycled(&self, record: u64) -> Option<(RecordKind, RecordState)> {
        let items: Vec<&Item> = self
            .items
            .values()
            .filter(|item| item.record == record && item.stage.trash_ref().is_some())
            .collect();
        let moved: Vec<Moved> = items
            .iter()
            .filter_map(|item| {
                Some(Moved {
                    finding: item.finding.clone(),
                    original: item.path.clone(),
                    item: item.stage.trash_ref()?.clone(),
                    identity: item.identity,
                    bytes: item.bytes,
                })
            })
            .collect();
        let state = if items.iter().any(|item| item.stage.is_open()) {
            RecordState::Open
        } else if items.iter().all(|item| matches!(item.stage, Stage::Restored(_))) {
            RecordState::Undone
        } else {
            RecordState::Final
        };
        (!moved.is_empty()).then(|| {
            let kind = RecordKind::Recycled {
                items: count(moved.len()),
                bytes: moved.iter().map(|item| item.bytes).sum(),
                moved,
            };
            (kind, state)
        })
    }

    fn purged(&self, record: u64) -> Option<(RecordKind, RecordState)> {
        let bytes: Vec<u64> = self
            .items
            .values()
            .filter(|item| item.purge == Some(record) && matches!(item.stage, Stage::Purged(_)))
            .map(|item| item.bytes)
            .collect();
        (!bytes.is_empty()).then(|| {
            let kind = RecordKind::Purged { items: count(bytes.len()), bytes: bytes.iter().sum() };
            (kind, RecordState::Final)
        })
    }
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}
