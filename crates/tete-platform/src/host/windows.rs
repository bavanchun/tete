//! The answers of Windows.

pub(crate) mod com;
pub(crate) mod files;
mod folders;
mod installed;
mod installer;
mod processes;
mod references;
pub(crate) mod registry;
mod shortcuts;

pub use files::{detour, identity, in_use};
pub use folders::{drives, folders};
pub use installed::installed;
pub use installer::installer_busy;
pub use processes::processes;
pub use references::references;

use tete_core::host::Launch;

/// Written by the Program Compatibility Assistant. Undocumented, but readable
/// without administrator rights.
pub fn launches() -> Option<Vec<Launch>> {
    let system = folders::system()?;
    let log = system.join(r"appcompat\pca\PcaAppLaunchDic.txt");
    super::launches::parse(&std::fs::read(log).ok()?)
}
