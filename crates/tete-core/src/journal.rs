//! What was changed, when, and whether it can still be undone.

use std::path::PathBuf;

use chrono::{DateTime, Local};

use crate::host::{Identity, TrashRef};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordKind {
    /// Files that went to the Recycle Bin together.
    Recycled {
        items: u32,
        bytes: u64,
        moved: Vec<Moved>,
    },
    /// Files of an earlier record that were deleted from the bin for good.
    Purged {
        items: u32,
        bytes: u64,
    },
    /// A startup entry was switched to `enabled`.
    Startup {
        id: String,
        name: String,
        enabled: bool,
    },
    Pinned {
        name: String,
        pinned: bool,
    },
}

/// One thing in the bin and the place it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub finding: String,
    pub original: PathBuf,
    pub item: TrashRef,
    pub identity: Identity,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordState {
    /// Can still be undone.
    Open,
    Undone,
    /// Deleted for good, or no longer in the bin.
    Final,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub id: u64,
    pub at: DateTime<Local>,
    pub kind: RecordKind,
    pub state: RecordState,
}
