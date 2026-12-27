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

struct Root {
    path: PathBuf,
    /// Top-level folders on a non-system drive may themselves be apps or repos.
    check_by_hand: bool,
}

/// Lists Downloads, Desktop, Documents and the top-level folders of drives
/// beside the system drive. Files directly on a drive root stay unlisted.
pub fn list(scan: &Scan) -> Vec<UserFile> {
    let installed = scan.installed();
    let mut closed: Vec<Key> = scan.folders.synced.iter().map(|path| Key::new(path)).collect();
    if let Some(apps) = installed {
        closed.extend(apps.iter().filter_map(|app| app.location.as_deref()).map(Key::new));
    }
    let roots = roots(scan, installed.is_some(), &closed);
    closed.extend(roots.iter().map(|root| Key::new(&root.path)));

    let found = Mutex::new(Vec::new());
    let first = roots.iter().map(|root| (root, root.path.clone())).collect();
    crawl(scan.stop, first, &|(root, folder): (&Root, PathBuf)| {
        let Some(reading) = walk::read(scan, &folder) else {
            return Vec::new();
        };
        if (root.check_by_hand || folder != root.path) && !by_hand(&reading) {
            return Vec::new();
        }
        let files: Vec<UserFile> = reading
            .entries
            .iter()
            .filter(|entry| entry.is_file())
            .map(|entry| UserFile {
                root: root.path.clone(),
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

fn roots(scan: &Scan, include_drives: bool, closed: &[Key]) -> Vec<Root> {
    let folders = &scan.folders;
    let synced = |path: &Path| folders.synced.iter().any(|root| within(path, root));
    let mut roots: Vec<Root> = Vec::new();
    let mut seen: Vec<Key> = Vec::new();
    for path in [&folders.downloads, &folders.desktop, &folders.documents].into_iter().flatten() {
        let key = Key::new(path);
        if !synced(path) && !seen.contains(&key) {
            seen.push(key);
            roots.push(Root { path: path.clone(), check_by_hand: false });
        }
    }
    if include_drives {
        for drive in scan.drives().iter().filter(|drive| !drive.system) {
            let drive_root = protect::drive_root(drive);
            if synced(&drive_root) {
                continue;
            }
            if let Some(reading) = walk::read(scan, &drive_root) {
                for entry in reading.entries.iter().filter(|entry| entry.is_folder() && worth_entering(entry))
                {
                    let path = drive_root.join(&entry.name);
                    let key = Key::new(&path);
                    if !synced(&path) && !closed.contains(&key) && !seen.contains(&key) {
                        seen.push(key);
                        roots.push(Root { path, check_by_hand: true });
                    }
                }
            }
        }
    }
    roots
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::answers::Answers;
    use crate::testing::{MB, Pc};

    fn list_entries(pc: &Pc) -> Vec<UserFile> {
        let stop = AtomicBool::new(false);
        let answers = Answers::default();
        let scan = Scan::new(&pc.host, pc.now, &stop, &|_| {}, &answers);
        std::thread::scope(|threads| {
            answers.ask(&pc.host, threads);
            list(&scan)
        })
    }

    fn listed(pc: &Pc) -> Vec<PathBuf> {
        list_entries(pc).into_iter().map(|file| file.path).collect()
    }

    #[test]
    fn without_installed_apps_non_system_drives_are_not_listed() {
        let mut pc = Pc::new();
        pc.add_drive("Other");
        pc.file("Other/MyApp/data.bin", 9 * MB, 5);
        pc.host.installed = None;
        let files = listed(&pc);
        let other = pc.path("Other");
        assert!(!files.iter().any(|path| path.starts_with(&other)), "{files:?}");
    }

    #[test]
    fn synced_subfolders_inside_roots_are_not_entered() {
        let mut pc = Pc::new();
        pc.add_drive("Other");
        pc.host.folders.synced.push(pc.path("Other/OneDrive"));
        pc.host.folders.synced.push(pc.path("home/Documents/Synced"));
        pc.file("Other/OneDrive/cloud.bin", 9 * MB, 5);
        pc.file("home/Documents/Synced/cloud.bin", 9 * MB, 5);
        pc.file("home/Documents/local.bin", 9 * MB, 5);
        let files = listed(&pc);
        assert!(files.contains(&pc.path("home/Documents/local.bin")), "{files:?}");
        assert!(!files.contains(&pc.path("Other/OneDrive/cloud.bin")), "{files:?}");
        assert!(!files.contains(&pc.path("home/Documents/Synced/cloud.bin")), "{files:?}");
    }

    #[test]
    fn non_system_drive_files_use_a_subfolder_as_root() {
        let mut pc = Pc::new();
        pc.add_drive("Other");
        pc.file("Other/Projects/movie.bin", 9 * MB, 5);
        pc.file("Other/top.bin", 9 * MB, 5);
        let files = list_entries(&pc);
        let movie = files.iter().find(|file| file.path.ends_with("movie.bin")).unwrap();
        assert_eq!(movie.root, pc.path("Other/Projects"));
        assert!(!files.iter().any(|file| file.path.ends_with("top.bin")));
    }

    #[test]
    fn a_known_folder_on_a_non_system_drive_is_listed_once() {
        let mut pc = Pc::new();
        pc.add_drive("Other");
        pc.host.folders.downloads = Some(pc.path("Other/Downloads"));
        pc.file("Other/Downloads/movie.bin", 9 * MB, 5);
        assert_eq!(listed(&pc), [pc.path("Other/Downloads/movie.bin")]);
    }

    #[test]
    fn two_names_for_one_folder_list_it_once() {
        let mut pc = Pc::new();
        pc.host.folders.desktop = pc.host.folders.downloads.clone();
        pc.file("home/Downloads/movie.bin", 9 * MB, 5);
        assert_eq!(listed(&pc), [pc.path("home/Downloads/movie.bin")]);
    }
}
