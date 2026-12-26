//! What one folder holds: the folders to go into and the drawings to report.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use tete_core::{Drawing, DrawingKind};

use super::{Root, skip};
use crate::read;

/// A folder that is waiting to be read.
pub(super) struct Place<'a> {
    root: &'a Root,
    /// The path as it grew from the root the caller gave.
    path: PathBuf,
    /// The resolved path, which tells whether two folders are the same one.
    real: PathBuf,
}

impl<'a> Place<'a> {
    pub(super) fn of(root: &'a Root, real: PathBuf) -> Self {
        Self { root, path: root.path.clone(), real }
    }

    fn child(&self, name: &OsString) -> Self {
        Self { root: self.root, path: self.path.join(name), real: self.real.join(name) }
    }

    /// The folder as people know it.
    fn shown(&self) -> String {
        let Some(label) = &self.root.label else {
            return self.path.display().to_string();
        };
        match self.path.strip_prefix(&self.root.path) {
            Ok(rest) if !rest.as_os_str().is_empty() => Path::new(label).join(rest).display().to_string(),
            _ => label.clone(),
        }
    }
}

struct Entry {
    name: OsString,
    /// The name in lower case, as Windows compares it.
    key: String,
    metadata: Metadata,
}

/// Returns the folders to read next and the drawings found here. A folder that
/// cannot be read gives nothing.
pub(super) fn read<'a>(
    place: &Place<'a>,
    taken: &HashSet<PathBuf>,
    stop: &AtomicBool,
) -> (Vec<Place<'a>>, Vec<Drawing>) {
    let (folders, files) = entries(&place.path);
    let names: HashSet<&str> = files.iter().map(|file| file.key.as_str()).collect();
    (subfolders(place, &folders, &names, taken), drawings(place, &files, &names, stop))
}

/// The folders to go into. Those that are roots themselves are read as such.
fn subfolders<'a>(
    place: &Place<'a>,
    folders: &[Entry],
    files: &HashSet<&str>,
    taken: &HashSet<PathBuf>,
) -> Vec<Place<'a>> {
    let at_drive_root = place.real.parent().is_none();
    folders
        .iter()
        .filter(|folder| !skip::folder(&folder.key, &folder.metadata, at_drive_root))
        .filter(|folder| !skip::revit_backups(&folder.key, files))
        .map(|folder| place.child(&folder.name))
        .filter(|child| !taken.contains(&child.real))
        .collect()
}

/// The drawings to report. Numbered copies count towards their model if that is
/// here, and are reported themselves if it is not.
fn drawings(place: &Place<'_>, files: &[Entry], names: &HashSet<&str>, stop: &AtomicBool) -> Vec<Drawing> {
    let mut backups: HashMap<String, u32> = HashMap::new();
    let mut listed = Vec::new();
    for file in files {
        match skip::main_of_backup(&file.key).filter(|main| names.contains(main.as_str())) {
            Some(main) => *backups.entry(main).or_default() += 1,
            None => listed.push(file),
        }
    }

    let shown = place.shown();
    listed
        .into_iter()
        // Opening a file that lives only in the cloud would download it.
        .filter(|file| !skip::placeholder(&file.metadata))
        .take_while(|_| !stop.load(Ordering::Relaxed))
        .filter_map(|file| {
            let kind = kind_of(&file.name)?;
            let path = place.path.join(&file.name);
            Some(Drawing {
                name: file.name.to_string_lossy().into_owned(),
                kind,
                release: read::release(&path, kind),
                bytes: file.metadata.len(),
                modified: file.metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                folder: shown.clone(),
                sample: place.root.sample,
                backups: backups.get(&file.key).copied().unwrap_or(0),
                path,
            })
        })
        .collect()
}

/// The folders, and the files that matter here: drawings and the Revit families
/// and templates that can own a backup folder. Links are left out.
fn entries(path: &Path) -> (Vec<Entry>, Vec<Entry>) {
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for found in fs::read_dir(path).into_iter().flatten().flatten() {
        // Does not follow links.
        let Ok(metadata) = found.metadata() else {
            continue;
        };
        if metadata.is_symlink() {
            continue;
        }
        let name = found.file_name();
        let key = name.to_string_lossy().to_lowercase();
        let entry = Entry { name, key, metadata };
        if entry.metadata.is_dir() {
            folders.push(entry);
        } else if entry.metadata.is_file()
            // Opening a pipe could wait for ever.
            && (kind_of(&entry.name).is_some() || skip::is_model(&entry.key))
        {
            files.push(entry);
        }
    }
    (folders, files)
}

fn kind_of(name: &OsString) -> Option<DrawingKind> {
    let extension = Path::new(name).extension()?;
    if extension.eq_ignore_ascii_case("rvt") {
        Some(DrawingKind::Revit)
    } else if extension.eq_ignore_ascii_case("dwg") {
        Some(DrawingKind::AutoCad)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_of_a_drive_has_no_parent_once_resolved() {
        let temporary = std::env::temp_dir();
        let drive = temporary.ancestors().last().unwrap();
        assert!(fs::canonicalize(drive).unwrap().parent().is_none());
    }
}
