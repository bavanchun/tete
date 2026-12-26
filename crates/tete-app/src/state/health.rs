//! What is worth a look, and the score that follows from it.
//!
//! The score starts at 100 and loses points only for facts that are listed on
//! the screen. As long as the PC was not checked completely there is no score.

use tete_core::{Group, Phrase};

use super::State;
use super::pc::{LOW, is_low};

const GIB: u64 = 1 << 30;
/// Caches below this size are not worth a word.
const NOTABLE_CACHE: u64 = 200 << 20;
/// A single finding this large is pointed out.
const LARGE: u64 = GIB;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// The scan was stopped after this many areas.
    Halted(usize),
    Junk(u64),
    /// Files of Tê Tê in the Recycle Bin.
    Waiting(u64),
    LowDrive {
        name: String,
        free: u64,
        /// How much should be free.
        wanted: u64,
    },
    PinnedOff {
        id: String,
        name: String,
    },
    Caches(u64),
    Large {
        id: String,
        name: Phrase,
        bytes: u64,
    },
    Idle {
        id: String,
        name: Phrase,
        bytes: u64,
    },
    /// How many programs start with the PC. `None` while that is unknown.
    Startup(Option<usize>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Good,
    Tip,
    Warning,
    Critical,
}

impl Issue {
    pub fn points(&self) -> u32 {
        match self {
            // 5 points for having junk at all, one more for each gigabyte.
            Self::Junk(bytes) => (5 + ((bytes + GIB / 2) / GIB) as u32).min(20),
            Self::Waiting(_) => 2,
            Self::LowDrive { .. } => 12,
            Self::PinnedOff { .. } => 5,
            Self::Halted(_) | Self::Caches(_) | Self::Large { .. } | Self::Idle { .. } | Self::Startup(_) => {
                0
            }
        }
    }

    pub const fn mood(&self) -> Mood {
        match self {
            Self::Junk(_) | Self::Waiting(_) | Self::PinnedOff { .. } | Self::Halted(_) => Mood::Warning,
            Self::LowDrive { .. } => Mood::Critical,
            Self::Caches(_) | Self::Large { .. } | Self::Idle { .. } | Self::Startup(None) => Mood::Tip,
            Self::Startup(Some(_)) => Mood::Good,
        }
    }
}

impl State {
    /// In the order in which they are best dealt with.
    pub fn issues(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        if !self.scan.running() && !self.scan.complete() {
            issues.push(Issue::Halted(self.scan.done()));
        }
        let junk = self.cleanup.bytes(Group::Junk);
        if junk > 0 {
            issues.push(Issue::Junk(junk));
        }
        if self.journal.waiting().next().is_some() {
            issues.push(Issue::Waiting(self.journal.waiting_bytes()));
        }
        if let Some(drive) = self.pc.system_drive().filter(|d| is_low(d)) {
            let wanted = (drive.total as f64 * LOW) as u64;
            issues.push(Issue::LowDrive { name: drive.name.clone(), free: drive.free, wanted });
        }
        let off = self.startup.apps().iter().filter(|a| !a.enabled && self.is_pinned(&a.id));
        issues.extend(off.map(|a| Issue::PinnedOff { id: a.id.clone(), name: a.name.clone() }));
        issues.extend(self.tips());
        let on = self.startup.apps().iter().filter(|a| a.enabled).count();
        issues.push(Issue::Startup(self.startup.known().then_some(on)));
        issues
    }

    /// Worth knowing, but nothing that makes the PC worse.
    fn tips(&self) -> Vec<Issue> {
        let caches = self.cleanup.bytes(Group::Cache);
        let largest = |group| self.cleanup.live(group).find(|e| e.finding.bytes >= LARGE).map(|e| &e.finding);
        let caches = (caches >= NOTABLE_CACHE).then_some(Issue::Caches(caches));
        let large = largest(Group::Review).map(|f| Issue::Large {
            id: f.id.clone(),
            name: f.name.clone(),
            bytes: f.bytes,
        });
        let idle = largest(Group::Unused).map(|f| Issue::Idle {
            id: f.id.clone(),
            name: f.name.clone(),
            bytes: f.bytes,
        });
        [caches, large, idle].into_iter().flatten().collect()
    }

    /// `None` until everything that counts was looked at.
    pub fn score(&self) -> Option<u8> {
        let lost: u32 = self.issues().iter().map(Issue::points).sum();
        let known = self.scan.complete() && self.pc.vitals.is_some();
        known.then(|| 100u32.saturating_sub(lost) as u8)
    }
}
