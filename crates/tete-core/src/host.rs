//! What the rest of the program may ask of the operating system.
//!
//! An answer of `None` always means "could not find out". Callers must treat
//! it as a reason to leave things alone, never as a "no".

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::finding::FileEntry;
use crate::machine::Drive;

/// Which file this is, no matter what its path says today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Identity {
    pub volume: u64,
    pub file: u128,
}

/// Well-known folders. On systems without one, the field is `None`.
#[derive(Debug, Clone, Default)]
pub struct Folders {
    pub home: Option<PathBuf>,
    pub temp: Option<PathBuf>,
    pub local_data: Option<PathBuf>,
    pub roaming_data: Option<PathBuf>,
    pub program_data: Option<PathBuf>,
    pub programs: Vec<PathBuf>,
    pub system: Option<PathBuf>,
    pub system_drive: Option<PathBuf>,
    pub desktop: Option<PathBuf>,
    pub documents: Option<PathBuf>,
    pub downloads: Option<PathBuf>,
    /// Roots of folders that a cloud service keeps in sync.
    pub synced: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Process {
    /// File name of the program, lower case: `revit.exe`.
    pub name: String,
    pub path: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct InstalledApp {
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub location: Option<PathBuf>,
    /// Not shown in the list of installed apps.
    pub hidden: bool,
}

/// The last time the system saw a program start.
#[derive(Debug, Clone)]
pub struct Launch {
    pub path: PathBuf,
    pub at: SystemTime,
}

/// A path that something in the system points at.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reference {
    pub path: PathBuf,
    pub need: Need,
}

/// What becomes of the one that points at a path when nothing is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    /// An installer looks there when it repairs or updates an app. The app
    /// runs without it.
    Repair,
    /// It stops working, or nobody can say.
    Use,
}

/// Reading the state of the system. Never changes anything.
pub trait Host: Send + Sync {
    fn folders(&self) -> Folders;
    fn drives(&self) -> Vec<Drive>;
    fn processes(&self) -> Option<Vec<Process>>;
    fn installed(&self) -> Option<Vec<InstalledApp>>;
    /// Every path that installers, services, tasks or shortcuts point at, and
    /// what for.
    fn references(&self) -> Option<Vec<Reference>>;
    fn launches(&self) -> Option<Vec<Launch>>;
    /// Is an installer working, or is one waiting for a restart?
    fn installer_busy(&self) -> Option<bool>;
    /// Follows no link: a link has an identity of its own.
    fn identity(&self, path: &Path) -> Option<Identity>;
    /// Does another program hold this file open?
    fn in_use(&self, file: &Path) -> Option<bool>;
    /// Is this a link, a junction, or a file that lives in the cloud?
    fn detour(&self, path: &Path) -> Option<bool>;
}

/// What the trash checks right before recycling, so a swapped or changed
/// target is left alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedItem {
    pub identity: Identity,
    /// Every file inside, sorted, or the item itself if it is a file.
    pub contents: Vec<ExpectedFile>,
}

impl ExpectedItem {
    pub fn bytes(&self) -> u64 {
        self.contents.iter().fold(0, |sum, file| sum.saturating_add(file.entry.bytes))
    }
}

/// What a file looks like, and which file it is. Another one can take its
/// name, its size and its times, but not its identity.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExpectedFile {
    pub entry: FileEntry,
    pub identity: Identity,
}

/// Where something in the Recycle Bin can be found again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashRef(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrashError {
    /// Another program is using it.
    InUse,
    Denied,
    /// Too large, too long, or on a drive without a Recycle Bin.
    Refused,
    /// It is no longer where it was.
    Missing,
    /// Something else already sits at the original place.
    Occupied,
    /// Replaced or changed before the move started; nothing was moved.
    Changed,
    Unsupported,
    Other(String),
}

impl fmt::Display for TrashError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InUse => f.write_str("in use"),
            Self::Denied => f.write_str("access denied"),
            Self::Refused => f.write_str("refused by the Recycle Bin"),
            Self::Missing => f.write_str("missing"),
            Self::Occupied => f.write_str("the original place is taken"),
            Self::Changed => f.write_str("changed before it could be moved"),
            Self::Unsupported => f.write_str("not supported on this system"),
            Self::Other(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for TrashError {}

/// The Recycle Bin. An implementation must never fall back to deleting.
pub trait Trash: Send + Sync {
    fn recycle(&self, path: &Path, expected: &ExpectedItem) -> Result<TrashRef, TrashError>;
    /// Puts it back, and refuses if anything exists at `original`.
    fn restore(&self, item: &TrashRef, original: &Path) -> Result<(), TrashError>;
    /// Deletes this one item from the bin for good.
    fn purge(&self, item: &TrashRef) -> Result<(), TrashError>;
    fn holds(&self, item: &TrashRef) -> Option<bool>;
    /// Does the bin still hold an item with this identity?
    fn holds_identity(&self, item: &TrashRef, expected: Identity) -> Option<bool>;
    /// Bytes the bin of this path's drive still accepts.
    fn room(&self, path: &Path) -> Option<u64>;
}
