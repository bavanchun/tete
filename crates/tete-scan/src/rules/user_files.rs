//! The user's own files, listed once and shared by the rules that compare them.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use crate::case::Item;
use crate::context::Scan;
use crate::pool::{crawl, lock};
use crate::protect;
use crate::references::{Key, within};
use crate::walk::{self, Entry, Reading, Tree};

/// Files below this are not worth comparing.
pub const LARGE: u64 = 8 << 20;

/// Smaller files that some rule asks about.
const WANTED: [&str; 8] = ["rvt", "rfa", "rte", "rft", "dwg", "bak", "exe", "msi"];

/// Folders full of files that belong together: games, packages, programs.
const NOT_BY_HAND: [&str; 11] = [
    "node_modules",
    "steamlibrary",
    "steam",
    "epic games",
    "riot games",
    "rockstar games",
    "xboxgames",
    "garena",
    "my games",
    "saved games",
    "drivers",
];

#[derive(Debug, Clone)]
pub struct UserFile {
    pub root: PathBuf,
    pub path: PathBuf,
    pub entry: Entry,
}

impl UserFile {
    pub fn has_extension(&self, extensions: &[&str]) -> bool {
        self.path.extension().is_some_and(|own| extensions.iter().any(|e| own.eq_ignore_ascii_case(e)))
    }

    pub fn item(&self) -> Item {
        Item::new(&self.root, self.path.clone(), Tree::of_file(&self.entry))
    }
}

/// Lists Downloads, Desktop, Documents and the drives beside the system drive.
pub fn list(scan: &Scan) -> Vec<UserFile> {
    let roots = roots(scan);
    let mut closed: Vec<Key> = roots.iter().map(|root| Key::new(root)).collect();
    closed.extend(
        scan.installed().unwrap_or_default().iter().filter_map(|app| app.location.as_deref()).map(Key::new),
    );

    let found = Mutex::new(Vec::new());
    let first = roots.iter().map(|root| (root, root.clone())).collect();
    crawl(scan.stop, first, &|(root, folder): (&PathBuf, PathBuf)| {
        let Some(reading) = walk::read(scan, &folder) else {
            return Vec::new();
        };
        if folder != *root && !by_hand(&reading) {
            return Vec::new();
        }
        let files: Vec<UserFile> = reading
            .entries
            .iter()
            .filter(|entry| entry.is_file())
            .map(|entry| UserFile {
                root: root.clone(),
                path: folder.join(&entry.name),
                entry: entry.clone(),
            })
            .filter(|file| file.entry.bytes >= LARGE || file.has_extension(&WANTED))
            .collect();
        lock(&found).extend(files);
        reading
            .entries
            .iter()
            .filter(|entry| entry.is_folder() && worth_entering(entry))
            .map(|entry| (root, folder.join(&entry.name)))
            .filter(|(_, path)| !closed.contains(&Key::new(path)))
            .collect()
    });
    let mut files = found.into_inner().unwrap_or_else(PoisonError::into_inner);
    files.sort_by(|a: &UserFile, b| a.path.cmp(&b.path));
    files
}

fn roots(scan: &Scan) -> Vec<PathBuf> {
    let folders = &scan.folders;
    let synced = |path: &Path| folders.synced.iter().any(|root| within(path, root));
    [&folders.downloads, &folders.desktop, &folders.documents]
        .into_iter()
        .flatten()
        .cloned()
        .chain(scan.drives().iter().filter(|drive| !drive.system).map(protect::drive_root))
        .filter(|root| !synced(root))
        .collect()
}

fn worth_entering(entry: &Entry) -> bool {
    let name = entry.text().to_lowercase();
    !name.starts_with(['.', '$'])
        && !NOT_BY_HAND.contains(&name.as_str())
        && !protect::forbidden_name(&entry.name)
        && !protect::system_folder(&entry.name)
}

/// A repository or an unpacked program is one thing, not a pile of files.
fn by_hand(reading: &Reading) -> bool {
    !reading.entries.iter().any(|entry| {
        protect::forbidden_name(&entry.name) && entry.is_folder()
            || Path::new(&entry.name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("dll"))
    })
}
