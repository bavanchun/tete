//! What the scanner reports: something on disk, how sure we are about it, and
//! why.

use std::path::PathBuf;
use std::time::SystemTime;

use crate::host::{ExpectedFile, Identity};
use crate::text::Phrase;

/// How sure Tê Tê is about a finding, from most to least removable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    /// Passed every check. The only group that is ticked in advance.
    Junk,
    /// The owner rebuilds it on demand, at the price of a slower start.
    Cache,
    /// Could go, but something argues against it. The user decides.
    Review,
    /// Tracked for long enough without a single use.
    Unused,
    /// In use, too new, or owned by the system. Never removable.
    Hold,
}

impl Group {
    pub const ALL: [Self; 5] = [Self::Junk, Self::Cache, Self::Review, Self::Unused, Self::Hold];

    pub fn removable(self) -> bool {
        self != Self::Hold
    }
}

/// The places a scan walks through, in the order they are announced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Area {
    Temp,
    RecycleBin,
    Browsers,
    Graphics,
    Steam,
    Autodesk,
    Nvidia,
    CrashReports,
    WindowsUpdate,
    Thumbnails,
    Downloads,
    Duplicates,
    Leftovers,
    LastUse,
}

impl Area {
    pub const ALL: [Self; 14] = [
        Self::Temp,
        Self::RecycleBin,
        Self::Browsers,
        Self::Graphics,
        Self::Steam,
        Self::Autodesk,
        Self::Nvidia,
        Self::CrashReports,
        Self::WindowsUpdate,
        Self::Thumbnails,
        Self::Downloads,
        Self::Duplicates,
        Self::Leftovers,
        Self::LastUse,
    ];
}

/// One reason, and whether it speaks for or against removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub supports: bool,
    pub text: Phrase,
}

impl Evidence {
    pub fn yes(text: Phrase) -> Self {
        Self { supports: true, text }
    }

    pub fn no(text: Phrase) -> Self {
        Self { supports: false, text }
    }
}

/// A large thing inside a finding, shown so the user knows what they look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub bytes: u64,
}

/// One file that was inside a target when it was scanned.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileEntry {
    /// Relative to the target (empty when the target itself is a file).
    pub path: PathBuf,
    pub bytes: u64,
    pub created: Option<SystemTime>,
    pub modified: SystemTime,
}

/// Another file that must still hold before this target may go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Companion {
    /// A kept copy of a duplicate: same file, same size, same write time.
    Unchanged { path: PathBuf, identity: Identity, bytes: u64, modified: SystemTime },
    /// The main drawing or model behind a backup: still there, non-empty, and
    /// at least as new as the backup.
    NewerMain { path: PathBuf, not_older_than: SystemTime },
}

/// One file or folder that would be moved, exactly as it was when scanned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub path: PathBuf,
    /// The folder the rule is allowed to work in. Never a target itself.
    pub root: PathBuf,
    pub identity: Identity,
    pub bytes: u64,
    pub files: u64,
    /// The newest creation or write time anywhere inside.
    pub newest: SystemTime,
    /// Every file inside the target as scanned, and which one it was, sorted.
    pub entries: Vec<ExpectedFile>,
    /// Another file that must still be intact before this target may go.
    pub companion: Option<Companion>,
}

/// Conditions that are checked again right before anything is moved.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Guard {
    /// Program names, lower case, that have to be closed: `msedge.exe`.
    pub owners: Vec<&'static str>,
    pub min_age_days: u32,
    /// Refuse while any installer is running.
    pub no_installer: bool,
    /// Refuse if the system still points at the target.
    pub unreferenced: bool,
    /// Refuse if anything needs the target for more than repairs. Says less
    /// than `unreferenced`.
    pub only_for_repairs: bool,
}

/// What pressing Enter on a finding does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Its targets can go to the Recycle Bin.
    Recycle,
    /// Handled by a page of the system: `ms-settings:appsfeatures`.
    OpenUri(&'static str),
    /// Nothing. It is only reported.
    Report,
}

/// One row of the Cleanup screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Stable between scans, so a selection survives a rescan.
    pub id: String,
    /// The rule that produced it, as written to the journal.
    pub rule: &'static str,
    pub area: Area,
    pub group: Group,
    pub name: Phrase,
    /// The short reason in the list. At most 24 cells wide.
    pub reason: Phrase,
    pub about: Phrase,
    pub evidence: Vec<Evidence>,
    /// What happens if it is cleared, or what happens next if it is held.
    pub outcome: Phrase,
    pub bytes: u64,
    /// Zero when a count means nothing, for example for an app.
    pub files: u64,
    pub largest: Vec<Part>,
    pub targets: Vec<Target>,
    pub guard: Guard,
    pub action: Action,
    /// The folder that `O` opens.
    pub reveal: Option<PathBuf>,
}

impl Finding {
    /// Only findings with targets can be ticked.
    pub fn selectable(&self) -> bool {
        self.group.removable() && self.action == Action::Recycle && !self.targets.is_empty()
    }
}
