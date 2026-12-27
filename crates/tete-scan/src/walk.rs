//! Reading folders. Follows no link, opens no file.

use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use tete_core::{FileEntry, Part};

use crate::context::Scan;
use crate::kinds;
use crate::pool::{crawl, lock};
use crate::protect;

/// How many of the largest things inside are remembered.
pub const LARGEST: usize = 3;
/// How many entries are read between two looks at the stop flag.
const STOP_EVERY: usize = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File,
    /// A link or a junction. What it leads to is not looked at.
    Link,
    /// Lives in the cloud. Opening it would download it.
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    Cloud,
}

/// When something was created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Created {
    At(SystemTime),
    /// This file system does not keep it. Happens outside Windows.
    NotKept,
    Unknown,
}

impl Created {
    pub fn at(self) -> Option<SystemTime> {
        match self {
            Self::At(time) => Some(time),
            Self::NotKept | Self::Unknown => None,
        }
    }
}

impl From<io::Result<SystemTime>> for Created {
    fn from(answer: io::Result<SystemTime>) -> Self {
        match answer {
            Ok(time) => Self::At(time),
            Err(error) if error.kind() == ErrorKind::Unsupported => Self::NotKept,
            Err(_) => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: OsString,
    pub kind: Kind,
    pub bytes: u64,
    pub created: Created,
    pub modified: Option<SystemTime>,
}

impl Entry {
    pub fn new(name: OsString, meta: &Metadata) -> Self {
        Self {
            name,
            kind: kind(meta),
            bytes: if meta.is_file() { meta.len() } else { 0 },
            created: meta.created().into(),
            modified: meta.modified().ok(),
        }
    }

    /// The later of creation and last write. Unpacked files keep an old write
    /// time, so one of the two alone says nothing.
    pub fn newest(&self) -> Option<SystemTime> {
        let modified = self.modified?;
        match self.created {
            Created::At(created) => Some(created.max(modified)),
            Created::NotKept => Some(modified),
            Created::Unknown => None,
        }
    }

    pub fn is_folder(&self) -> bool {
        self.kind == Kind::Folder
    }

    pub fn is_file(&self) -> bool {
        self.kind == Kind::File
    }

    pub fn text(&self) -> String {
        self.name.to_string_lossy().into_owned()
    }
}

#[cfg(windows)]
fn kind(meta: &Metadata) -> Kind {
    use std::os::windows::fs::MetadataExt;
    kind_of(meta.is_symlink(), meta.is_dir(), meta.file_attributes())
}

#[cfg(target_os = "macos")]
fn kind(meta: &Metadata) -> Kind {
    use std::os::macos::fs::MetadataExt;
    const SF_DATALESS: u32 = 0x4000_0000;
    match plain_kind(meta.is_symlink(), meta.is_dir()) {
        Kind::File | Kind::Folder if meta.st_flags() & SF_DATALESS != 0 => Kind::Cloud,
        kind => kind,
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn kind(meta: &Metadata) -> Kind {
    plain_kind(meta.is_symlink(), meta.is_dir())
}

fn plain_kind(link: bool, folder: bool) -> Kind {
    match (link, folder) {
        (true, _) => Kind::Link,
        (_, true) => Kind::Folder,
        _ => Kind::File,
    }
}

#[cfg(windows)]
fn kind_of(link: bool, folder: bool, attributes: u32) -> Kind {
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x0004_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
    const REPARSE_POINT: u32 = 0x400;
    if attributes & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0 {
        Kind::Cloud
    } else {
        plain_kind(link || attributes & REPARSE_POINT != 0, folder)
    }
}

/// What is at this path itself, not what a link there leads to.
fn kind_at(path: &Path) -> Option<Kind> {
    fs::symlink_metadata(path).ok().map(|meta| kind(&meta))
}

pub fn is_folder(path: &Path) -> bool {
    kind_at(path) == Some(Kind::Folder)
}

pub fn is_file(path: &Path) -> bool {
    kind_at(path) == Some(Kind::File)
}

/// Really gone, not merely out of reach.
pub fn is_missing(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

pub struct Reading {
    pub entries: Vec<Entry>,
    /// Nothing was refused and nothing cut it short.
    pub whole: bool,
}

/// The contents of one folder. `None` if there is no such folder or it cannot
/// be opened; the latter is counted as skipped.
pub fn read(scan: &Scan, folder: &Path) -> Option<Reading> {
    let listing = match fs::read_dir(folder) {
        Ok(listing) => listing,
        Err(error) => {
            note(scan, &error);
            return None;
        }
    };
    Some(gather(
        scan,
        listing.map(|item| item.and_then(|item| Ok(Entry::new(item.file_name(), &item.metadata()?)))),
    ))
}

/// Keeps what could be read. One thing that could not, and the folder does not
/// count as whole.
fn gather(scan: &Scan, listing: impl Iterator<Item = io::Result<Entry>>) -> Reading {
    let mut entries = Vec::new();
    let mut whole = true;
    let mut bytes = 0_u64;
    let mut files = 0;
    for (index, item) in listing.enumerate() {
        if index % STOP_EVERY == 0 && scan.stopped() {
            whole = false;
            break;
        }
        match item {
            Ok(entry) => {
                files += u64::from(entry.is_file());
                bytes = bytes.saturating_add(entry.bytes);
                entries.push(entry);
            }
            Err(_) => whole = false,
        }
    }
    scan.looked_at(files, bytes);
    Reading { entries, whole }
}

fn note(scan: &Scan, error: &io::Error) {
    if !matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) {
        scan.skip();
    }
}

/// The folders directly inside, or none if it cannot be read.
pub fn folders(scan: &Scan, folder: &Path) -> Vec<PathBuf> {
    children(scan, folder, Entry::is_folder)
}

/// The things directly inside that `keep` accepts.
pub fn children(scan: &Scan, folder: &Path, keep: impl Fn(&Entry) -> bool) -> Vec<PathBuf> {
    read(scan, folder).map_or_else(Vec::new, |reading| {
        reading.entries.iter().filter(|entry| keep(entry)).map(|entry| folder.join(&entry.name)).collect()
    })
}

/// A folder without what a link leads to, added up.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    pub bytes: u64,
    pub files: u64,
    pub links: u32,
    pub cloud: u32,
    /// Holds something from the list of things that are never touched.
    pub protected: bool,
    /// Holds a document, drawing or similar that a person may have made.
    pub personal: bool,
    /// Holds a file that is neither throwaway nor part of a program.
    pub unknown: bool,
    /// The largest things directly inside.
    pub parts: Vec<Part>,
    /// Per-file snapshot relative to the target, sorted.
    pub entries: Vec<FileEntry>,
    whole: bool,
    newest: Option<SystemTime>,
    undated: bool,
}

impl Tree {
    pub fn of_file(entry: &Entry) -> Self {
        let mut tree = Self { whole: true, ..Self::default() };
        tree.add(entry);
        if entry.is_file()
            && let Some(modified) = entry.modified
        {
            tree.entries.push(FileEntry {
                path: PathBuf::new(),
                bytes: entry.bytes,
                created: entry.created.at(),
                modified,
            });
        }
        tree
    }

    /// Something that is not measured here but whose size is known.
    pub fn known(bytes: u64) -> Self {
        Self { bytes, whole: true, ..Self::default() }
    }

    /// Counts another tree as part of this one.
    pub fn include(&mut self, other: &Self) {
        self.merge(other);
        self.parts.clear();
        self.entries.clear();
    }

    /// Every folder inside was read to the end.
    pub fn whole(&self) -> bool {
        self.whole
    }

    /// Read completely, with neither links nor cloud files in it.
    pub fn plain(&self) -> bool {
        self.whole && self.links == 0 && self.cloud == 0
    }

    /// The newest creation or write time anywhere inside, folders included.
    /// `None` if any of them is unknown.
    pub fn newest(&self) -> Option<SystemTime> {
        self.newest.filter(|_| !self.undated)
    }

    fn date(&mut self, entry: &Entry) {
        match entry.newest() {
            Some(newest) => self.newest = self.newest.max(Some(newest)),
            None => self.undated = true,
        }
    }

    fn add(&mut self, entry: &Entry) {
        match entry.kind {
            Kind::Link => {
                self.links += 1;
                return;
            }
            Kind::Cloud => {
                self.cloud += 1;
                return;
            }
            Kind::Folder => {}
            Kind::File => {
                self.files += 1;
                self.bytes = self.bytes.saturating_add(entry.bytes);
                self.personal |= protect::personal(Path::new(&entry.name));
                self.unknown |= !kinds::scratch(Path::new(&entry.name));
            }
        }
        self.protected |= protect::forbidden_name(&entry.name);
        self.date(entry);
    }

    fn merge(&mut self, other: &Self) {
        self.bytes = self.bytes.saturating_add(other.bytes);
        self.files += other.files;
        self.links += other.links;
        self.cloud += other.cloud;
        self.protected |= other.protected;
        self.personal |= other.personal;
        self.unknown |= other.unknown;
        self.whole &= other.whole;
        self.undated |= other.undated;
        self.newest = self.newest.max(other.newest);
        self.entries.extend_from_slice(&other.entries);
    }
}

struct Sum {
    tree: Tree,
    children: Vec<Part>,
}

struct Job {
    root: usize,
    /// Which thing directly inside the root this folder belongs to.
    child: Option<usize>,
    folder: PathBuf,
}

/// Adds up several folders or files in one go.
pub fn measure(scan: &Scan, roots: &[PathBuf]) -> Vec<Tree> {
    let mut jobs = Vec::new();
    let sums: Vec<Mutex<Sum>> = roots
        .iter()
        .enumerate()
        .map(|(root, path)| {
            let mut tree = Tree::default();
            match fs::symlink_metadata(path) {
                Ok(meta) => {
                    let entry = Entry::new(path.file_name().unwrap_or_default().to_owned(), &meta);
                    tree.whole = true;
                    tree.add(&entry);
                    if entry.is_folder() {
                        jobs.push(Job { root, child: None, folder: path.clone() });
                    } else if entry.is_file()
                        && let Some(modified) = entry.modified
                    {
                        tree.entries.push(FileEntry {
                            path: PathBuf::new(),
                            bytes: entry.bytes,
                            created: entry.created.at(),
                            modified,
                        });
                    }
                }
                Err(error) => note(scan, &error),
            }
            Mutex::new(Sum { tree, children: Vec::new() })
        })
        .collect();

    crawl(scan.stop, jobs, &|job| match (sums.get(job.root), roots.get(job.root)) {
        (Some(sum), Some(top)) => add_folder(scan, &job, top, sum),
        _ => Vec::new(),
    });

    sums.into_iter()
        .map(|sum| {
            let sum = sum.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut tree = sum.tree;
            tree.whole &= !scan.stopped();
            tree.entries.sort_unstable();
            tree.parts = largest(sum.children);
            tree
        })
        .collect()
}

fn add_folder(scan: &Scan, job: &Job, top: &Path, sum: &Mutex<Sum>) -> Vec<Job> {
    let Some(reading) = read(scan, &job.folder) else {
        lock(sum).tree.whole = false;
        return Vec::new();
    };
    let mut here = Tree { whole: reading.whole, ..Tree::default() };
    for entry in &reading.entries {
        here.add(entry);
        if entry.is_file()
            && let Some(modified) = entry.modified
            && let Ok(relative) = job.folder.join(&entry.name).strip_prefix(top)
        {
            here.entries.push(FileEntry {
                path: relative.to_path_buf(),
                bytes: entry.bytes,
                created: entry.created.at(),
                modified,
            });
        }
    }

    let mut sum = lock(sum);
    sum.tree.merge(&here);
    if let Some(part) = job.child.and_then(|child| sum.children.get_mut(child)) {
        part.bytes = part.bytes.saturating_add(here.bytes);
    }
    let mut more = Vec::new();
    for entry in &reading.entries {
        let child = if job.child.is_some() {
            job.child
        } else {
            sum.children.push(Part { name: entry.text(), bytes: entry.bytes });
            Some(sum.children.len() - 1)
        };
        if entry.is_folder() {
            more.push(Job { root: job.root, child, folder: job.folder.join(&entry.name) });
        }
    }
    more
}

/// Every file inside, links left aside. `None` if a part cannot be read.
pub fn files(scan: &Scan, folder: &Path) -> Option<Vec<PathBuf>> {
    let found = Mutex::new(Some(Vec::new()));
    crawl(scan.stop, vec![folder.to_owned()], &|folder: PathBuf| {
        let Some(reading) = read(scan, &folder).filter(|reading| reading.whole) else {
            *lock(&found) = None;
            return Vec::new();
        };
        let path = |entry: &Entry| folder.join(&entry.name);
        let files = reading.entries.iter().filter(|entry| entry.is_file());
        if let Some(found) = lock(&found).as_mut() {
            found.extend(files.map(path));
        }
        let folders = reading.entries.iter().filter(|entry| entry.is_folder());
        folders.map(path).collect()
    });
    found.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn largest(mut parts: Vec<Part>) -> Vec<Part> {
    parts.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    parts.retain(|part| part.bytes > 0);
    parts.truncate(LARGEST);
    parts
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::answers::Answers;
    use crate::testing::Pc;
    use crate::when::days;

    #[test]
    fn an_unpacked_file_is_as_new_as_its_creation() {
        let early = Some(SystemTime::UNIX_EPOCH + days(10));
        let late = Some(SystemTime::UNIX_EPOCH + days(20));
        let newest = |created: Option<SystemTime>, modified| {
            let created = created.map_or(Created::Unknown, Created::At);
            Entry { name: "a".into(), kind: Kind::File, bytes: 1, created, modified }.newest()
        };
        assert_eq!(newest(late, early), late);
        assert_eq!(newest(early, late), late);
        assert_eq!(newest(None, early), None);
        assert_eq!(newest(early, None), None);
    }

    #[cfg(windows)]
    #[test]
    fn cloud_files_and_unknown_reparse_points_are_not_plain_files() {
        assert_eq!(kind_of(false, false, 0x20), Kind::File);
        assert_eq!(kind_of(false, true, 0x10), Kind::Folder);
        assert_eq!(kind_of(false, false, 0x0040_0020), Kind::Cloud);
        assert_eq!(kind_of(false, false, 0x1000), Kind::Cloud);
        assert_eq!(kind_of(false, true, 0x410), Kind::Link);
        assert_eq!(kind_of(true, true, 0x410), Kind::Link);
    }

    fn plain_file(bytes: u64) -> Entry {
        let early = Some(SystemTime::UNIX_EPOCH + days(10));
        let created = early.map_or(Created::Unknown, Created::At);
        Entry { name: "a".into(), kind: Kind::File, bytes, created, modified: early }
    }

    #[test]
    fn a_disk_that_keeps_no_creation_time_still_has_a_write_time() {
        let modified = Some(SystemTime::UNIX_EPOCH + days(10));
        let newest = |answer: io::Result<SystemTime>| {
            Entry { name: "a".into(), kind: Kind::File, bytes: 1, created: answer.into(), modified }.newest()
        };
        assert_eq!(newest(Err(ErrorKind::Unsupported.into())), modified);
        assert_eq!(newest(Err(ErrorKind::PermissionDenied.into())), None);
    }

    #[test]
    fn sizes_that_do_not_fit_stay_at_the_most() {
        let mut tree = Tree::of_file(&plain_file(u64::MAX));
        tree.add(&plain_file(1));
        tree.merge(&Tree::of_file(&plain_file(1)));
        assert_eq!((tree.bytes, tree.files), (u64::MAX, 3));
    }

    #[test]
    fn one_part_that_is_unread_or_undated_counts_for_the_whole() {
        let good = Tree::of_file(&plain_file(1));
        let mut tree = Tree::of_file(&plain_file(1));
        tree.merge(&good);
        assert!(tree.whole() && tree.newest().is_some());
        let undated = Tree::of_file(&Entry { modified: None, ..plain_file(1) });
        tree.merge(&undated);
        assert!(tree.whole() && tree.newest().is_none());
        let unread = Tree { whole: false, ..Tree::default() };
        tree.merge(&unread);
        tree.merge(&good);
        assert!(!tree.whole() && tree.newest().is_none());
    }

    #[test]
    fn a_sum_that_a_stop_cut_short_is_not_whole() {
        let pc = Pc::new();
        pc.file("Temp/a/b", 1, 9);
        let stop = AtomicBool::new(false);
        let answers = Answers::default();
        let scan = Scan::new(&pc.host, pc.now, &stop, &|_| {}, &answers);
        assert!(measure(&scan, &[pc.path("Temp/a")])[0].whole());
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(!measure(&scan, &[pc.path("Temp/a")])[0].whole());
    }

    #[test]
    fn a_listing_that_breaks_off_halfway_is_not_whole() {
        let pc = Pc::new();
        let stop = AtomicBool::new(false);
        let answers = Answers::default();
        let scan = Scan::new(&pc.host, pc.now, &stop, &|_| {}, &answers);
        let read = |halfway| gather(&scan, [Ok(plain_file(1)), halfway, Ok(plain_file(2))].into_iter());
        let complete = read(Ok(plain_file(4)));
        assert!(complete.whole);
        assert_eq!(complete.entries.len(), 3);
        for kind in [ErrorKind::NotFound, ErrorKind::PermissionDenied, ErrorKind::Other] {
            let broken = read(Err(kind.into()));
            assert!(!broken.whole, "{kind:?}");
            assert_eq!(broken.entries.len(), 2);
        }
    }

    #[test]
    fn what_cannot_be_asked_about_counts_as_skipped() {
        let pc = Pc::new();
        let stop = AtomicBool::new(false);
        let answers = Answers::default();
        let scan = Scan::new(&pc.host, pc.now, &stop, &|_| {}, &answers);
        assert!(!measure(&scan, &[pc.path("gone")])[0].whole());
        assert_eq!(scan.summary(0).skipped, 0);
        assert!(!measure(&scan, &[pc.path("a\0b")])[0].whole());
        assert_eq!(scan.summary(0).skipped, 1);
    }
}
