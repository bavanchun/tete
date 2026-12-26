//! What the caller learns, while the work goes on and afterwards.

use std::path::PathBuf;

/// Why something stayed where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeptReason {
    /// Held by its rule, or not something for the Recycle Bin at all.
    NotOffered,
    /// The rule went beyond the folder it may work in.
    OutsideRoot,
    /// A name or path that could mean something else.
    OddPath,
    PathTooLong,
    /// On the list of things that are never touched, or holding one of them.
    Protected,
    /// Not on a fixed drive of this PC.
    NotLocal,
    Missing,
    /// Something else has taken its place since the scan.
    Replaced,
    /// Grew, or was written to, since the scan.
    Changed,
    /// A link or a file in the cloud, on the way or inside.
    Detour,
    /// This program has to be closed first.
    OwnerOpen(&'static str),
    InstallerBusy,
    /// Something in the system still points at it.
    Referenced,
    InUse,
    TooNew,
    /// Not everything inside could be read, or not in time.
    Incomplete,
    /// The Recycle Bin has no room for the whole run.
    TrashFull,
    TrashRefused,
    Denied,
    /// A check could not be answered.
    Unknown,
    /// The user stopped the run before its turn.
    Stopped,
    /// The journal could not be written, so nothing more was done.
    JournalFailed,
    /// Another Tê Tê is running and holds the journal.
    AnotherInstance,
    /// The move could not be confirmed. The run ended here, and `settle` will
    /// tell what became of the item.
    Unconfirmed,
    /// The run ended early because an earlier item could not be confirmed.
    Halted,
    /// Only when undoing: something else is at the old place by now.
    Occupied,
    /// Only for what was in the bin: it is no longer there.
    NotInTrash,
}

impl KeptReason {
    /// The code in the journal. Never shown, never changed.
    pub fn code(self) -> &'static str {
        match self {
            Self::NotOffered => "not_offered",
            Self::OutsideRoot => "outside_root",
            Self::OddPath => "odd_path",
            Self::PathTooLong => "path_long",
            Self::Protected => "protected",
            Self::NotLocal => "not_local",
            Self::Missing => "missing",
            Self::Replaced => "replaced",
            Self::Changed => "changed",
            Self::Detour => "detour",
            Self::OwnerOpen(_) => "owner_open",
            Self::InstallerBusy => "installer_busy",
            Self::Referenced => "referenced",
            Self::InUse => "in_use",
            Self::TooNew => "too_new",
            Self::Incomplete => "incomplete",
            Self::TrashFull => "trash_full",
            Self::TrashRefused => "trash_refused",
            Self::Denied => "denied",
            Self::Unknown => "unknown",
            Self::Stopped => "stopped",
            Self::JournalFailed => "journal_failed",
            Self::AnotherInstance => "another_instance",
            Self::Unconfirmed => "unconfirmed",
            Self::Halted => "halted",
            Self::Occupied => "occupied",
            Self::NotInTrash => "not_in_trash",
        }
    }
}

/// News from a run. `finding` is the position in the list that was passed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Started {
        finding: usize,
    },
    /// Bytes of this finding that are in the bin by now.
    Moved {
        finding: usize,
        bytes: u64,
    },
    /// All of it is in the bin.
    Done {
        finding: usize,
    },
    /// Some or all of it stayed. This is the first reason.
    Kept {
        finding: usize,
        reason: KeptReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub path: PathBuf,
    pub reason: KeptReason,
}

/// What became of one finding.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub id: String,
    /// Files and folders that went to the bin as one piece each.
    pub items: u32,
    pub bytes: u64,
    pub kept: Vec<Kept>,
}

/// What a run did. The bytes are in the bin: the drive has no more free space
/// until they are purged.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// The journal's record of this run, if anything moved.
    pub record: Option<u64>,
    /// One for each finding, in the same order.
    pub outcomes: Vec<Outcome>,
}

impl Report {
    pub fn items(&self) -> u32 {
        self.outcomes.iter().map(|outcome| outcome.items).sum()
    }

    pub fn bytes(&self) -> u64 {
        self.outcomes.iter().map(|outcome| outcome.bytes).sum()
    }
}
