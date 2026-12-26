//! The Recycle Bin.

use std::path::Path;

use tete_core::{ExpectedItem, Identity, Trash, TrashError, TrashRef};

#[cfg(any(windows, test))]
mod address;
#[cfg(windows)]
mod bin;
#[cfg(any(windows, test))]
mod note;
#[cfg(not(windows))]
mod other;
#[cfg(windows)]
mod shell;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
use self::other as system;
#[cfg(windows)]
use self::windows as system;

/// The Recycle Bin of the current user.
///
/// Usable from any thread: the shell needs a single-threaded apartment, so
/// each call that talks to it runs on a short-lived thread of its own.
///
/// Nothing here falls back to deleting. Items get into the bin through
/// `ITransferSource::RecycleItem`, which leaves an item alone when the bin
/// refuses it. `IFileOperation` would delete such an item for good.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemTrash;

impl SystemTrash {
    /// Looks for something that was recycled when nobody could write down
    /// where it went, for example because the power failed.
    ///
    /// `Ok(None)` means that the whole bin was read and it is not there.
    pub fn find(&self, original: &Path, identity: Identity) -> Result<Option<TrashRef>, TrashError> {
        system::find(original, identity)
    }
}

impl Trash for SystemTrash {
    fn recycle(&self, path: &Path, expected: &ExpectedItem) -> Result<TrashRef, TrashError> {
        system::recycle(path, expected)
    }

    fn restore(&self, item: &TrashRef, original: &Path) -> Result<(), TrashError> {
        system::restore(item, original)
    }

    fn purge(&self, item: &TrashRef) -> Result<(), TrashError> {
        system::purge(item)
    }

    fn holds(&self, item: &TrashRef) -> Option<bool> {
        system::holds(item)
    }

    fn holds_identity(&self, item: &TrashRef, expected: Identity) -> Option<bool> {
        system::holds_identity(item, expected)
    }

    /// Zero if the bin of that drive is switched off.
    fn room(&self, path: &Path) -> Option<u64> {
        system::room(path)
    }
}
