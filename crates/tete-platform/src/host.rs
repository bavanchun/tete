//! Reading the state of the system. Nothing here changes anything.
//!
//! Every source decides for itself which read errors matter. The rule: an
//! error that could hide a reason to keep a file makes the whole answer `None`.

use std::path::Path;

use tete_core::host::{Folders, InstalledApp, Launch, Process, Reference};
use tete_core::{Drive, Host, Identity};

#[cfg(any(windows, test))]
mod commands;
#[cfg(any(windows, test))]
mod launches;
#[cfg(any(not(windows), test))]
mod mounts;
#[cfg(not(windows))]
mod other;
#[cfg(windows)]
pub(crate) mod windows;

#[cfg(not(windows))]
use self::other as system;
#[cfg(windows)]
use self::windows as system;

/// The computer this program runs on. Holds nothing, so every answer is fresh.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemHost;

impl Host for SystemHost {
    /// If the list of synced folders cannot be read, the whole home folder
    /// counts as synced, because `Folders` has no other way to say "unknown".
    fn folders(&self) -> Folders {
        system::folders()
    }

    /// Fixed drives only. Nothing on a stick or a network share is offered.
    fn drives(&self) -> Vec<Drive> {
        system::drives()
    }

    fn processes(&self) -> Option<Vec<Process>> {
        system::processes()
    }

    fn installed(&self) -> Option<Vec<InstalledApp>> {
        system::installed()
    }

    fn references(&self) -> Option<Vec<Reference>> {
        system::references()
    }

    fn launches(&self) -> Option<Vec<Launch>> {
        system::launches()
    }

    fn installer_busy(&self) -> Option<bool> {
        system::installer_busy()
    }

    fn identity(&self, path: &Path) -> Option<Identity> {
        system::identity(path)
    }

    fn in_use(&self, file: &Path) -> Option<bool> {
        system::in_use(file)
    }

    fn detour(&self, path: &Path) -> Option<bool> {
        system::detour(path)
    }
}
