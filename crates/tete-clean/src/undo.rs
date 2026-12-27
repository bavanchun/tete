//! Putting things back, and deleting them for good.

use std::fmt;
use std::path::{Path, PathBuf};

use tete_core::{TrashError, TrashRef};

use crate::cleaner::{Cleaner, refusal};
use crate::gate::{is_direct, is_missing};
use crate::journal::{Event, Item, JournalError, Stage};
use crate::plain::is_plain;
use crate::report::{Kept, KeptReason};

/// Why nothing at all was undone or purged.
#[derive(Debug)]
pub enum UndoError {
    /// No run of the cleaner has this number.
    NoSuchRecord,
    /// Nothing of it is in the bin any more.
    NothingLeft,
    Journal(JournalError),
}

impl fmt::Display for UndoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchRecord => f.write_str("no such record"),
            Self::NothingLeft => f.write_str("nothing of it is left in the Recycle Bin"),
            Self::Journal(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for UndoError {}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Undone {
    pub restored: Vec<PathBuf>,
    pub bytes: u64,
    /// What is still in the bin or gone, and why.
    pub kept: Vec<Kept>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Purged {
    pub items: u32,
    /// This much is really free now.
    pub bytes: u64,
    pub kept: Vec<Kept>,
}

impl Cleaner {
    /// Puts back everything of this record that is still in the bin. Never
    /// replaces anything.
    pub fn undo(&self, record: u64) -> Result<Undone, UndoError> {
        let _busy = self.busy();
        let mut undone = Undone::default();
        let mut halted = false;
        // Last in, first out.
        for (item, place) in self.still_trashed(record)?.into_iter().rev() {
            if halted {
                undone.kept.push(Kept { path: item.path, reason: KeptReason::Halted });
                continue;
            }
            match self.put_back(&item, &place) {
                Ok(()) => {
                    undone.bytes += item.bytes;
                    undone.restored.push(item.path);
                }
                Err(reason) => {
                    halted = matches!(reason, KeptReason::JournalFailed | KeptReason::Unconfirmed);
                    undone.kept.push(Kept { path: item.path, reason });
                }
            }
        }
        Ok(undone)
    }

    /// Deletes for good what this record put into the bin, and nothing else.
    ///
    /// Call it only after the user has confirmed exactly this.
    pub fn purge(&self, record: u64) -> Result<Purged, UndoError> {
        let _busy = self.busy();
        let mut purged = Purged::default();
        let mut purge = None;
        let mut halted = false;
        for (item, place) in self.still_trashed(record)? {
            if halted {
                purged.kept.push(Kept { path: item.path, reason: KeptReason::Halted });
                continue;
            }
            match self.purge_one(&item, &place, &mut purge) {
                Ok(()) => {
                    purged.items += 1;
                    purged.bytes += item.bytes;
                }
                Err(reason) => {
                    halted = matches!(reason, KeptReason::JournalFailed | KeptReason::Unconfirmed);
                    purged.kept.push(Kept { path: item.path, reason });
                }
            }
        }
        Ok(purged)
    }

    fn still_trashed(&self, record: u64) -> Result<Vec<(Item, TrashRef)>, UndoError> {
        if self.journal.is_read_only() {
            return Err(UndoError::Journal(JournalError::ReadOnly));
        }
        let items = self.journal.items_of(record);
        let items: Vec<_> = items
            .ok_or(UndoError::NoSuchRecord)?
            .into_iter()
            .filter_map(|item| match item.stage.clone() {
                Stage::InTrash(place) => Some((item, place)),
                _ => None,
            })
            .collect();
        if items.is_empty() {
            return Err(UndoError::NothingLeft);
        }
        Ok(items)
    }

    fn put_back(&self, item: &Item, place: &TrashRef) -> Result<(), KeptReason> {
        self.is_in_trash(item, place)?;
        self.way_back_is_clear(item)?;
        self.note(Event::UndoIntent { item: item.seq })?;
        let result = self.trash.restore(place, &item.path);
        if self.host.identity(&item.path) == Some(item.identity) {
            // It is back, whatever else may have gone wrong.
            return self.note(Event::Restored { item: item.seq });
        }
        self.explain(item, place, result)
    }

    fn purge_one(&self, item: &Item, place: &TrashRef, purge: &mut Option<u64>) -> Result<(), KeptReason> {
        self.is_in_trash(item, place)?;
        let announced = self
            .journal
            .write_numbered(|seq| Event::PurgeIntent { record: purge.unwrap_or(seq), item: item.seq });
        purge.get_or_insert(announced.map_err(|_| KeptReason::JournalFailed)?);
        let result = self.trash.purge(place);
        if result.is_ok() && self.trash.holds(place) == Some(false) {
            return self.note(Event::Purged { item: item.seq });
        }
        // A failed purge of a folder (or an older record whose kind is unknown)
        // may have removed part of it. Leave it unsettled instead of claiming
        // it is still intact in the bin.
        if result.is_err() && item.is_dir != Some(false) {
            return Err(KeptReason::Unconfirmed);
        }
        self.explain(item, place, result)
    }

    /// Something did not work. Says so, and corrects the journal if the item
    /// is certainly still in the bin.
    fn explain(
        &self,
        item: &Item,
        place: &TrashRef,
        result: Result<(), TrashError>,
    ) -> Result<(), KeptReason> {
        if self.trash.holds(place) != Some(true) {
            return Err(KeptReason::Unconfirmed);
        }
        self.note(Event::StillTrashed { item: item.seq })?;
        Err(match result {
            Ok(()) => KeptReason::Unconfirmed,
            Err(TrashError::Missing) => KeptReason::NotInTrash,
            Err(error) => refusal(&error),
        })
    }

    fn is_in_trash(&self, item: &Item, place: &TrashRef) -> Result<(), KeptReason> {
        match self.trash.holds(place) {
            Some(true) => Ok(()),
            Some(false) => {
                self.note(Event::Gone { item: item.seq })?;
                Err(KeptReason::NotInTrash)
            }
            None => Err(KeptReason::Unknown),
        }
    }

    /// The folders above may have been swapped for links in the meantime, and
    /// the path comes from a file that anyone may have edited.
    fn way_back_is_clear(&self, item: &Item) -> Result<(), KeptReason> {
        if !is_plain(&item.path) {
            return Err(KeptReason::OddPath);
        }
        if !is_missing(&item.path).ok_or(KeptReason::Unknown)? {
            return Err(KeptReason::Occupied);
        }
        is_direct(&*self.host, existing_above(&item.path, is_missing)?.into_iter())
    }

    fn note(&self, event: Event) -> Result<(), KeptReason> {
        self.journal.write(event).map(|_| ()).map_err(|_| KeptReason::JournalFailed)
    }
}

/// The folders above that are there. Those that are gone will be made again,
/// but only below the ones that exist: a gap further up, or a folder that
/// cannot be asked about, means that somebody is at work there.
fn existing_above(path: &Path, is_missing: impl Fn(&Path) -> Option<bool>) -> Result<Vec<&Path>, KeptReason> {
    let mut existing = Vec::new();
    for folder in path.ancestors().skip(1) {
        match is_missing(folder) {
            Some(true) if existing.is_empty() => {}
            Some(false) => existing.push(folder),
            Some(true) | None => return Err(KeptReason::Unknown),
        }
    }
    // Then the drive itself is missing.
    if existing.is_empty() { Err(KeptReason::Unknown) } else { Ok(existing) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The answers from the folder right above the item up to the drive.
    fn above(answers: [Option<bool>; 3]) -> Result<usize, KeptReason> {
        let path = PathBuf::from_iter(["/", "a", "b", "item"]);
        let depth = |folder: &Path| folder.components().count();
        let top = depth(&path) - 1;
        existing_above(&path, |folder| answers[top - depth(folder)]).map(|found| found.len())
    }

    #[test]
    fn folders_that_are_gone_right_above_the_item_are_no_obstacle() {
        assert_eq!(above([Some(false), Some(false), Some(false)]), Ok(3));
        assert_eq!(above([Some(true), Some(false), Some(false)]), Ok(2));
        assert_eq!(above([Some(true), Some(true), Some(false)]), Ok(1));
    }

    #[test]
    fn a_folder_that_vanishes_above_an_existing_one_stops() {
        assert_eq!(above([Some(false), Some(true), Some(false)]), Err(KeptReason::Unknown));
        assert_eq!(above([Some(true), Some(false), Some(true)]), Err(KeptReason::Unknown));
    }

    #[test]
    fn a_folder_that_cannot_be_asked_about_stops() {
        assert_eq!(above([None, Some(false), Some(false)]), Err(KeptReason::Unknown));
        assert_eq!(above([Some(true), None, Some(false)]), Err(KeptReason::Unknown));
        assert_eq!(above([Some(false), Some(false), None]), Err(KeptReason::Unknown));
    }

    #[test]
    fn without_a_drive_there_is_no_way_back() {
        assert_eq!(above([Some(true), Some(true), Some(true)]), Err(KeptReason::Unknown));
    }
}
