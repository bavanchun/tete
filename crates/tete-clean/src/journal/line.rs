//! The format of the journal, one JSON object per line.
//!
//! Codes, names and paths only. Text for people is written when it is shown,
//! so old entries follow a change of language.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use tete_core::Identity;

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub v: u32,
    /// Counts up through the whole file. Never used twice.
    pub seq: u64,
    pub at: String,
    #[serde(flatten)]
    pub event: Event,
}

impl Line {
    pub fn time(&self) -> Option<DateTime<Local>> {
        DateTime::parse_from_rfc3339(&self.at).ok().map(|at| at.with_timezone(&Local))
    }
}

/// `record` is the number of the first line of a record. `item` is the number
/// of the `Intent` that announced the item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    /// About to go to the bin.
    Intent {
        record: u64,
        rule: String,
        finding: String,
        path: String,
        identity: FileId,
        bytes: u64,
        files: u64,
        #[serde(default)]
        is_dir: Option<bool>,
    },
    Trashed {
        item: u64,
        trash_ref: String,
    },
    Kept {
        item: u64,
        reason: String,
    },
    /// Neither at its place nor in the bin any more.
    Gone {
        item: u64,
    },
    /// About to go back.
    UndoIntent {
        item: u64,
    },
    Restored {
        item: u64,
    },
    /// About to be deleted for good.
    PurgeIntent {
        record: u64,
        item: u64,
    },
    Purged {
        item: u64,
    },
    /// The last intent for this item came to nothing. It is still in the bin.
    StillTrashed {
        item: u64,
    },
    Startup {
        id: String,
        name: String,
        enabled: bool,
    },
    Pinned {
        name: String,
        pinned: bool,
    },
    /// A startup or pinned entry was switched back.
    Undone {
        record: u64,
    },
    /// A startup or pinned entry can no longer be switched back.
    Final {
        record: u64,
    },
}

/// In hexadecimal, because JSON numbers are too small.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileId {
    volume: String,
    file: String,
}

impl From<Identity> for FileId {
    fn from(identity: Identity) -> Self {
        Self { volume: format!("{:x}", identity.volume), file: format!("{:x}", identity.file) }
    }
}

impl FileId {
    pub fn identity(&self) -> Option<Identity> {
        Some(Identity {
            volume: u64::from_str_radix(&self.volume, 16).ok()?,
            file: u128::from_str_radix(&self.file, 16).ok()?,
        })
    }
}
