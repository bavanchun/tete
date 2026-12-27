//! After a power cut: finding out what became of things that were announced.

use std::path::{Path, PathBuf};

use tete_core::{Identity, TrashError, TrashRef};

use crate::cleaner::Cleaner;
use crate::gate::is_missing;
use crate::journal::{Event, Item, Stage};

/// Where an item really is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// At its old place, as if nothing had happened.
    InPlace,
    /// In the bin. It can be undone like any other. If it was being purged, a
    /// part of a folder may already be gone.
    InTrash,
    /// Deleted for good, as it was meant to be.
    Purged,
    /// In neither place.
    Gone,
    /// Could not be found out. It will be looked at again next time.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    pub path: PathBuf,
    pub fate: Fate,
}

/// Looks through the bin for an item by its old place and identity.
/// `Ok(None)` means that it is certainly not there.
pub type Find<'a> = dyn Fn(&Path, Identity) -> Result<Option<TrashRef>, TrashError> + 'a;

impl Cleaner {
    /// Looks at everything that an earlier run announced without writing down
    /// a result, and notes how it really is. Continues nothing. Also notes
    /// what somebody else has removed from the bin since.
    ///
    /// Call it once at the start. The answer is what the user should know.
    pub fn settle(&self, find: &Find<'_>) -> Vec<Settled> {
        let _busy = self.busy();
        // Without the lock, these may be the live steps of another instance.
        if self.journal.is_read_only() {
            return Vec::new();
        }
        let settled = self
            .journal
            .unsettled()
            .into_iter()
            .map(|item| {
                let fate = self.settle_one(&item, find).unwrap_or(Fate::Unknown);
                Settled { path: item.path, fate }
            })
            .collect();
        for (item, place) in self.journal.in_trash() {
            if self.trash.holds(&place) == Some(false) {
                // If this cannot be written, the next start tries again.
                let _ = self.journal.write(Event::Gone { item });
            }
        }
        settled
    }

    /// `None` if it could not be found out or not be written down.
    fn settle_one(&self, item: &Item, find: &Find<'_>) -> Option<Fate> {
        let seq = item.seq;
        let in_place = self.host.identity(&item.path) == Some(item.identity);
        let (event, fate) = match &item.stage {
            Stage::Leaving if in_place => {
                let reason = "interrupted".to_owned();
                (Event::Kept { item: seq, reason }, Fate::InPlace)
            }
            Stage::Leaving => match find(&item.path, item.identity).ok()? {
                Some(TrashRef(trash_ref)) => {
                    let event = Event::Trashed { item: seq, trash_ref };
                    (event, Fate::InTrash)
                }
                None if self.has_left(item)? => (Event::Gone { item: seq }, Fate::Gone),
                None => return None,
            },
            Stage::Returning(_) if in_place => (Event::Restored { item: seq }, Fate::InPlace),
            Stage::Returning(place) => match self.trash.holds(place)? {
                true => (Event::StillTrashed { item: seq }, Fate::InTrash),
                false if self.has_left(item)? => (Event::Gone { item: seq }, Fate::Gone),
                false => return None,
            },
            Stage::Purging(place) => match self.trash.holds(place)? {
                true => (Event::StillTrashed { item: seq }, Fate::InTrash),
                false => (Event::Purged { item: seq }, Fate::Purged),
            },
            _ => return None,
        };
        self.journal.write(event).ok()?;
        Some(fate)
    }

    /// Is the old place certainly empty, or taken by something else? `None` if
    /// its drive is not connected, or another one is there instead.
    fn has_left(&self, item: &Item) -> Option<bool> {
        for place in item.path.ancestors() {
            if is_missing(place)? {
                continue;
            }
            let found = self.host.identity(place)?;
            return (found.volume == item.identity.volume).then_some(found != item.identity);
        }
        None
    }
}
