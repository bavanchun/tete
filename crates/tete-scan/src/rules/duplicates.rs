//! Large files of the user that exist more than once.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use tete_core::{Area, Companion, Group, Phrase};

use super::user_files::{LARGE, UserFile};
use super::{backups, downloads};
use crate::case::{Case, Text};
use crate::context::Scan;
use crate::pool;
use crate::references::{Key, within};

/// Reading everything could take minutes. What is left over is said openly.
const MOST_TIME: Duration = Duration::from_secs(20);
const MOST_BYTES: u64 = 6 << 30;
/// Small enough that a stop is noticed within a few milliseconds.
const CHUNK: usize = 1 << 20;
/// Read from both ends to tell files of the same size apart.
const END: u64 = 64 << 10;

type Sum = [u8; 32];

pub fn run(scan: &Scan) {
    let budget = Budget::new(MOST_TIME, MOST_BYTES);
    let copies = find(scan, &budget);
    let mut items = Vec::new();
    for group in copies {
        let Some((kept, extras)) = spare(scan, group) else {
            continue;
        };
        let Some(companion) = kept_copy(scan, kept) else {
            continue;
        };
        for file in extras {
            items.push((file.path.parent(), file.item().with_companion(companion.clone())));
        }
    }
    items.sort_by_key(|(_, item)| std::cmp::Reverse(item.tree.bytes));
    let folder = items.first().and_then(|(folder, _)| folder.to_owned());

    let mut case = Case::new(
        "user.duplicate",
        Area::Duplicates,
        Group::Review,
        Text {
            name: Phrase::new("File trùng nhau", "Duplicate files"),
            about: Phrase::new(
                "Cùng một file nằm ở nhiều nơi.",
                "The same file, saved in more than one place.",
            ),
            reason: Phrase::new("giống hệt nhau", "exact copies"),
            outcome: Phrase::new("Còn đúng một bản.", "Exactly one copy is left."),
        },
    )
    .plus(Phrase::new("Nội dung giống hệt nhau", "The contents are exactly the same"))
    .plus(Phrase::new("Luôn giữ lại một bản", "One copy is always kept"))
    .minus(Phrase::new("Bạn nên xem giữ bản nào", "Check which copy you want to keep"));
    if budget.cut() {
        case = case.caveat(Phrase::new(
            "Nhiều file lớn quá nên mới so được một phần",
            "Too many large files, so only some were compared",
        ));
    }
    if let Some(folder) = folder {
        case = case.reveal(folder);
    }
    case.close(scan, items.into_iter().map(|(_, item)| item).collect());
}

struct Budget {
    end: Instant,
    left: AtomicU64,
    cut: AtomicBool,
}

impl Budget {
    fn new(time: Duration, bytes: u64) -> Self {
        Self { end: Instant::now() + time, left: AtomicU64::new(bytes), cut: AtomicBool::new(false) }
    }

    fn take(&self, bytes: u64) -> bool {
        let enough = Instant::now() < self.end
            && self
                .left
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |left| left.checked_sub(bytes))
                .is_ok();
        if !enough {
            self.cut.store(true, Ordering::Relaxed);
        }
        enough
    }

    fn cut(&self) -> bool {
        self.cut.load(Ordering::Relaxed)
    }
}

/// Groups of files with the same contents, the largest first.
fn find<'a>(scan: &'a Scan, budget: &Budget) -> Vec<Vec<&'a UserFile>> {
    let installers: HashSet<Key> =
        downloads::installed(scan).into_iter().map(|file| Key::new(&file.path)).collect();
    let mut same_size = groups(
        scan.user_files()
            .iter()
            .filter(|file| file.entry.bytes >= LARGE)
            .filter(|file| !backups::is_backup(file))
            .filter(|file| !installers.contains(&Key::new(&file.path)))
            .map(|file| (file.entry.bytes, file)),
    );
    same_size.sort_by_key(|group| std::cmp::Reverse(group[0].entry.bytes));

    let same_ends = refine(scan, same_size, &|file| ends(scan, file));
    let separate = same_ends
        .into_iter()
        .map(|group| without_hard_links(scan, group))
        .filter(|group| group.len() > 1)
        .collect();
    refine(scan, separate, &|file| contents(scan, file, budget))
}

fn groups<'a, K: Hash + Eq>(files: impl Iterator<Item = (K, &'a UserFile)>) -> Vec<Vec<&'a UserFile>> {
    let mut groups: HashMap<K, Vec<&UserFile>> = HashMap::new();
    for (key, file) in files {
        groups.entry(key).or_default().push(file);
    }
    groups.into_values().filter(|group| group.len() > 1).collect()
}

/// Splits each group by a sum over its files. Files without a sum drop out.
fn refine<'a>(
    scan: &Scan,
    coarse: Vec<Vec<&'a UserFile>>,
    sum: &(dyn Fn(&UserFile) -> Option<Sum> + Sync),
) -> Vec<Vec<&'a UserFile>> {
    let files: Vec<(usize, &UserFile)> = coarse
        .into_iter()
        .enumerate()
        .flat_map(|(index, group)| group.into_iter().map(move |file| (index, file)))
        .collect();
    let sums = pool::each(scan.stop, &files, &|(_, file): &(usize, &UserFile)| sum(file));
    let mut fine =
        groups(files.into_iter().zip(sums).filter_map(|((index, file), sum)| Some(((index, sum??), file))));
    fine.sort_by_key(|group| std::cmp::Reverse(group[0].entry.bytes));
    fine
}

/// Two names of one file take the space of one. Keeps the first of each, and
/// none whose identity is unknown.
fn without_hard_links<'a>(scan: &Scan, group: Vec<&'a UserFile>) -> Vec<&'a UserFile> {
    let mut seen = HashSet::new();
    group
        .into_iter()
        .filter(|file| scan.identity(&file.path).is_some_and(|identity| seen.insert(identity)))
        .collect()
}

fn ends(scan: &Scan, file: &UserFile) -> Option<Sum> {
    let mut open = scan.open(&file.path)?;
    let mut hash = Sha256::new();
    let mut part = Vec::new();
    open.by_ref().take(END).read_to_end(&mut part).ok()?;
    hash.update(&part);
    part.clear();
    open.seek(SeekFrom::End(-i64::try_from(END).ok()?)).ok()?;
    open.take(END).read_to_end(&mut part).ok()?;
    hash.update(&part);
    Some(hash.finalize().into())
}

fn contents(scan: &Scan, file: &UserFile, budget: &Budget) -> Option<Sum> {
    if !budget.take(file.entry.bytes) {
        return None;
    }
    let mut open = scan.open(&file.path)?;
    let mut hash = Sha256::new();
    let mut chunk = vec![0; CHUNK];
    loop {
        if scan.stopped() || !budget.take(0) {
            return None;
        }
        match open.read(&mut chunk).ok()? {
            0 => break,
            read => hash.update(&chunk[..read]),
        }
    }
    let now = open.metadata().ok()?;
    let unchanged = now.len() == file.entry.bytes && now.modified().ok() == file.entry.modified;
    unchanged.then(|| hash.finalize().into())
}

fn kept_copy(scan: &Scan, file: &UserFile) -> Option<Companion> {
    Some(Companion::Unchanged {
        path: file.path.clone(),
        identity: scan.identity(&file.path)?,
        bytes: file.entry.bytes,
        modified: file.entry.modified?,
    })
}

/// Keeps the copy that looks most like the original (in a place where people
/// file things, not deep down, and the oldest) and returns the rest.
fn spare<'a>(scan: &Scan, mut group: Vec<&'a UserFile>) -> Option<(&'a UserFile, Vec<&'a UserFile>)> {
    let folders = &scan.folders;
    let rank = |file: &UserFile| {
        let is_in = |folder: &Option<std::path::PathBuf>| {
            folder.as_deref().is_some_and(|folder| within(&file.path, folder))
        };
        if is_in(&folders.documents) {
            0
        } else if is_in(&folders.desktop) {
            1
        } else if is_in(&folders.downloads) {
            3
        } else {
            2
        }
    };
    group.sort_by_cached_key(|file| {
        (
            rank(file),
            file.path.components().count(),
            file.entry.newest(),
            file.path.as_os_str().len(),
            file.path.clone(),
        )
    });
    let mut copies = group.into_iter();
    let kept = copies.next()?;
    Some((kept, copies.collect()))
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use super::*;
    use crate::answers::Answers;
    use crate::testing::{MB, Pc};

    const RULE: &str = "user.duplicate";

    fn bytes(seed: u8, length: u64) -> Vec<u8> {
        (0..length).map(|i| (i / 251) as u8 ^ (i as u8) ^ seed).collect()
    }

    #[test]
    fn one_copy_always_stays() {
        let pc = Pc::new();
        let film = bytes(1, 9 * MB);
        pc.data("home/Downloads/Bài giảng.mp4", &film, 5);
        pc.data("home/Downloads/Bài giảng (1).mp4", &film, 4);
        pc.data("home/Documents/Môn học/Bài giảng.mp4", &film, 3);
        let found = pc.scan(Area::Duplicates).rule(RULE);
        assert_eq!(found.group, Group::Review);
        assert_eq!(found.targets.len(), 2);
        assert_eq!(found.bytes, 18 * MB);
        let documents = pc.path("home/Documents");
        assert!(!found.targets.iter().any(|t| t.path.starts_with(&documents)));
        // The cleaner looks at the copy that stays before it moves another.
        let kept = pc.path("home/Documents/Môn học/Bài giảng.mp4");
        for target in &found.targets {
            let Some(Companion::Unchanged { path, bytes, .. }) = &target.companion else {
                panic!("nothing to look at for {}", target.path.display());
            };
            assert_eq!((path, *bytes), (&kept, 9 * MB));
        }
    }

    #[test]
    fn a_file_that_changed_since_it_was_listed_is_not_compared() {
        let pc = Pc::new();
        pc.data("home/Documents/a.mp4", &bytes(1, 9 * MB), 5);
        let stop = AtomicBool::new(false);
        let answers = Answers::default();
        let scan = Scan::new(&pc.host, pc.now, &stop, &|_| {}, &answers);
        std::thread::scope(|threads| {
            answers.ask(&pc.host, threads);
            let file = &scan.user_files()[0];
            let sum = || contents(&scan, file, &Budget::new(MOST_TIME, MOST_BYTES));
            assert!(sum().is_some());
            pc.data("home/Documents/a.mp4", &bytes(2, 9 * MB), 4);
            assert!(sum().is_none());
        });
    }

    #[test]
    fn the_same_size_or_the_same_ends_are_not_enough() {
        let pc = Pc::new();
        let one = bytes(1, 9 * MB);
        let mut other = one.clone();
        other[4 * MB as usize] ^= 1;
        pc.data("home/Documents/a.mp4", &one, 5);
        pc.data("home/Documents/b.mp4", &other, 5);
        pc.data("home/Documents/c.mp4", &bytes(2, 9 * MB), 5);
        assert!(pc.scan(Area::Duplicates).none(RULE));
    }

    #[test]
    fn two_names_of_one_file_free_nothing() {
        let mut pc = Pc::new();
        pc.data("home/Documents/a.mp4", &bytes(1, 9 * MB), 5);
        pc.data("home/Downloads/a.mp4", &bytes(1, 9 * MB), 5);
        pc.same_file("home/Documents/a.mp4", "home/Downloads/a.mp4");
        assert!(pc.scan(Area::Duplicates).none(RULE));
    }

    #[test]
    fn games_repositories_synced_folders_and_models_beside_backups_are_left_out() {
        let mut pc = Pc::new();
        let data = bytes(1, 9 * MB);
        for path in [
            "home/Documents/bản gốc.bin",
            "Other/SteamLibrary/game.bin",
            "Other/code/.git/pack.bin",
            "Other/code/asset.bin",
            "Other/App/library.dll",
            "Other/App/data.bin",
            "home/OneDrive/Documents/x.bin",
            "home/Documents/Nhà.0001.rvt",
            "home/Documents/.ẩn/x.bin",
        ] {
            pc.data(path, &data, 5);
        }
        pc.add_drive("Other");
        assert!(pc.scan(Area::Duplicates).none(RULE));
        pc.data("Other/Phim/bản sao.bin", &data, 5);
        assert_eq!(pc.scan(Area::Duplicates).rule(RULE).targets.len(), 1);
    }

    #[test]
    fn an_empty_budget_is_admitted() {
        let budget = Budget::new(MOST_TIME, 10);
        assert!(budget.take(6));
        assert!(!budget.cut());
        assert!(!budget.take(6));
        assert!(budget.cut());
        assert!(!Budget::new(Duration::ZERO, 10).take(1));
    }

    #[test]
    fn a_copy_in_the_cloud_is_not_opened() {
        let mut pc = Pc::new();
        pc.data("home/Documents/a.mp4", &bytes(1, 9 * MB), 5);
        pc.data("home/Downloads/a.mp4", &bytes(1, 9 * MB), 5);
        assert_eq!(pc.scan(Area::Duplicates).rule(RULE).targets.len(), 1);
        pc.keep_in_the_cloud("home/Documents/a.mp4");
        assert!(pc.scan(Area::Duplicates).none(RULE));
    }
}
