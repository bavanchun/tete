//! Moving junk to the Recycle Bin, and every check in front of it.
//!
//! There is one way in, `Cleaner::recycle`, and it takes findings, not paths.
//! Each target passes all gates right before it is moved, whatever the scan
//! said. A gate that gets no answer refuses. The journal knows about every
//! step before it happens, so an interrupted run can be explained afterwards.

mod cleaner;
mod gate;
mod journal;
mod place;
mod plain;
mod protect;
mod recent;
mod report;
mod settle;
mod tree;
mod undo;

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

pub use cleaner::Cleaner;
pub use journal::{Journal, JournalError};
pub use protect::Protected;
pub use report::{Kept, KeptReason, Outcome, Progress, Report};
pub use settle::{Fate, Find, Settled};
pub use undo::{Purged, UndoError, Undone};
