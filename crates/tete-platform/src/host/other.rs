//! The answers of macOS and Linux, as far as they can be given honestly.

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use sysinfo::{Disks, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System, UpdateKind};
use tete_core::host::{Folders, InstalledApp, Launch, Process, Reference};
use tete_core::{Drive, Identity};

use super::mounts::is_local;

pub fn folders() -> Folders {
    let home = std::env::var_os("HOME").map(PathBuf::from).filter(|path| path.is_absolute());
    let inside = |name: &str| home.as_ref().map(|home| home.join(name)).filter(|path| path.is_dir());
    Folders {
        temp: std::env::temp_dir().canonicalize().ok(),
        desktop: inside("Desktop"),
        documents: inside("Documents"),
        downloads: inside("Downloads"),
        // Which folders are synced is not known here.
        synced: home.iter().cloned().collect(),
        home,
        ..Folders::default()
    }
}

pub fn drives() -> Vec<Drive> {
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    disks
        .iter()
        .filter(|disk| !disk.is_removable() && is_local(&disk.file_system().to_string_lossy()))
        .map(|disk| Drive {
            name: disk.mount_point().display().to_string(),
            root: disk.mount_point().to_path_buf(),
            total: disk.total_space(),
            free: disk.available_space(),
            system: disk.mount_point() == Path::new("/"),
        })
        .collect()
}

pub fn processes() -> Option<Vec<Process>> {
    let mut system = System::new_with_specifics(RefreshKind::nothing()).ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    let found: Vec<_> = system
        .processes()
        .values()
        .map(|process| Process {
            name: process.name().to_string_lossy().to_lowercase(),
            path: process.exe().map(Path::to_path_buf),
        })
        .collect();
    // At least this program is running, so nothing found means a failure.
    (!found.is_empty()).then_some(found)
}

pub fn installed() -> Option<Vec<InstalledApp>> {
    None
}

pub fn references() -> Option<Vec<Reference>> {
    None
}

pub fn launches() -> Option<Vec<Launch>> {
    None
}

pub fn installer_busy() -> Option<bool> {
    None
}

pub fn identity(path: &Path) -> Option<Identity> {
    let found = fs::symlink_metadata(path).ok()?;
    Some(Identity { volume: found.dev(), file: found.ino().into() })
}

/// Neither system can tell this without administrator rights.
pub fn in_use(_file: &Path) -> Option<bool> {
    None
}

pub fn detour(path: &Path) -> Option<bool> {
    let found: io::Result<_> = fs::symlink_metadata(path);
    let found = found.ok()?;
    Some(found.is_symlink() || is_placeholder(&found))
}

#[cfg(target_os = "macos")]
fn is_placeholder(found: &fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt as _;
    /// `SF_DATALESS`: the content is in the cloud.
    const DATALESS: u32 = 0x4000_0000;
    found.st_flags() & DATALESS != 0
}

#[cfg(not(target_os = "macos"))]
fn is_placeholder(_found: &fs::Metadata) -> bool {
    false
}
