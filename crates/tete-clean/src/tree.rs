//! Reading everything inside a target.

use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use tete_core::{ExpectedFile, FileEntry, Host};

use crate::plain::{is_plain_name, is_too_long, literal};
use crate::protect::Protected;
use crate::report::KeptReason;

/// Beyond these a target counts as not completely read.
const MOST_ENTRIES: usize = 100_000;
const LONGEST_WALK: Duration = Duration::from_secs(15);

/// All that lies inside a target, or the target itself if it is a file.
/// Two equal trees mean that nothing changed in between.
#[derive(Debug, PartialEq, Eq)]
pub struct Tree {
    pub bytes: u64,
    /// In a fixed order.
    pub files: Vec<PathBuf>,
    /// What each file looks like and which one it is, sorted.
    pub contents: Vec<ExpectedFile>,
    pub is_dir: bool,
    /// The newest creation or write time of a file, if there is one.
    pub newest_file: Option<SystemTime>,
    /// The same, with folders counted.
    pub newest: SystemTime,
}

impl Tree {
    /// Reads the whole tree or refuses. Nothing is skipped silently.
    pub fn read(host: &dyn Host, protected: &Protected, top: &Path) -> Result<Self, KeptReason> {
        Self::read_within(host, protected, top, MOST_ENTRIES, LONGEST_WALK)
    }

    pub(crate) fn read_within(
        host: &dyn Host,
        protected: &Protected,
        top: &Path,
        most_entries: usize,
        longest: Duration,
    ) -> Result<Self, KeptReason> {
        let deadline = Instant::now() + longest;
        let found = fs::symlink_metadata(literal(top)).map_err(|error| unread(&error))?;
        let mut tree = Self {
            bytes: 0,
            files: Vec::new(),
            contents: Vec::new(),
            is_dir: found.is_dir(),
            newest_file: None,
            newest: newest_time(&found)?,
        };
        let mut folders = Vec::new();
        tree.add(host, top, top, &found, &mut folders)?;
        let mut entries = 0;
        while let Some(folder) = folders.pop() {
            let listing = fs::read_dir(literal(&folder)).map_err(|error| unread(&error))?;
            each_name(listing.map(|entry| Ok(entry?.file_name())), |name| {
                entries += 1;
                if entries > most_entries || Instant::now() > deadline {
                    return Err(KeptReason::Incomplete);
                }
                if !name.to_str().is_some_and(is_plain_name) {
                    return Err(KeptReason::OddPath);
                }
                let path = folder.join(name);
                if is_too_long(&path) {
                    return Err(KeptReason::PathTooLong);
                }
                if protected.forbids_inside(&path) {
                    return Err(KeptReason::Protected);
                }
                // Not what the folder says about it: that can be outdated if the
                // file was written through a second hard link.
                let found = fs::symlink_metadata(literal(&path)).map_err(|error| unread(&error))?;
                tree.add(host, top, &path, &found, &mut folders)
            })?;
        }
        tree.files.sort_unstable();
        tree.contents.sort_unstable();
        Ok(tree)
    }

    fn add(
        &mut self,
        host: &dyn Host,
        top: &Path,
        path: &Path,
        found: &Metadata,
        folders: &mut Vec<PathBuf>,
    ) -> Result<(), KeptReason> {
        match host.detour(path) {
            Some(false) => {}
            Some(true) => return Err(KeptReason::Detour),
            None => return Err(KeptReason::Unknown),
        }
        let time = newest_time(found)?;
        self.newest = self.newest.max(time);
        if found.is_dir() {
            folders.push(path.to_path_buf());
        } else if found.is_file() {
            let relative = path.strip_prefix(top).map(Path::to_path_buf).map_err(|_| KeptReason::Unknown)?;
            let modified = found.modified().map_err(|_| KeptReason::Unknown)?;
            let created = match found.created() {
                Ok(created) => Some(created),
                Err(error) if error.kind() == io::ErrorKind::Unsupported => None,
                Err(_) => return Err(KeptReason::Unknown),
            };
            self.bytes = self.bytes.saturating_add(found.len());
            self.newest_file = self.newest_file.max(Some(time));
            self.files.push(path.to_path_buf());
            let entry = FileEntry { path: relative, bytes: found.len(), created, modified };
            let identity = host.identity(path).ok_or(KeptReason::Unknown)?;
            self.contents.push(ExpectedFile { entry, identity });
        } else {
            // Neither a file nor a folder: a link, a pipe, a device.
            return Err(KeptReason::Detour);
        }
        Ok(())
    }
}

/// Visits every name in a folder. A listing that breaks off is an error, not
/// the end: what comes after the break is unknown.
fn each_name(
    listing: impl Iterator<Item = io::Result<OsString>>,
    mut visit: impl FnMut(OsString) -> Result<(), KeptReason>,
) -> Result<(), KeptReason> {
    for name in listing {
        visit(name.map_err(|error| unread(&error))?)?;
    }
    Ok(())
}

/// The later of creation and last write. An unpacked file keeps an old write
/// time, a rewritten one an old creation time.
fn newest_time(found: &Metadata) -> Result<SystemTime, KeptReason> {
    let written = found.modified().map_err(|_| KeptReason::Unknown)?;
    match found.created() {
        Ok(created) => Ok(written.max(created)),
        // Some file systems outside Windows do not keep it.
        Err(error) if error.kind() == io::ErrorKind::Unsupported => Ok(written),
        Err(_) => Err(KeptReason::Unknown),
    }
}

fn unread(error: &io::Error) -> KeptReason {
    match error.kind() {
        // It was there a moment ago, so somebody is at work in this folder.
        io::ErrorKind::NotFound => KeptReason::Changed,
        _ => KeptReason::Incomplete,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_that_breaks_off_halfway_is_refused() {
        let read = |broken: Option<io::ErrorKind>| {
            let halfway = broken.map_or_else(|| Ok("b".into()), |kind| Err(kind.into()));
            each_name([Ok("a".into()), halfway, Ok("c".into())].into_iter(), |_| Ok(()))
        };
        assert_eq!(read(None), Ok(()));
        assert_eq!(read(Some(io::ErrorKind::PermissionDenied)), Err(KeptReason::Incomplete));
        assert_eq!(read(Some(io::ErrorKind::Other)), Err(KeptReason::Incomplete));
        assert_eq!(read(Some(io::ErrorKind::NotFound)), Err(KeptReason::Changed));
    }

    #[test]
    fn a_name_that_is_refused_ends_the_listing() {
        let mut seen = Vec::new();
        let names = ["a", "b", "c"].map(|name| Ok(name.into()));
        let result = each_name(names.into_iter(), |name| {
            seen.push(name);
            if seen.len() == 2 { Err(KeptReason::OddPath) } else { Ok(()) }
        });
        assert_eq!(result, Err(KeptReason::OddPath));
        assert_eq!(seen, ["a", "b"]);
    }
}
