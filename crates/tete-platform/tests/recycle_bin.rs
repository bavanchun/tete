//! Tries the real Recycle Bin with files that this test makes itself.
//!
//! Ignored by default because it touches the user's bin:
//! `cargo test -p tete-platform --test recycle_bin -- --ignored`

#![cfg(windows)]
// Clippy does not count helper functions in here as tests.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use tete_core::{ExpectedItem, Host, Identity, Trash, TrashError, TrashRef};
use tete_platform::host::SystemHost;
use tete_platform::trash::SystemTrash;

/// A folder of our own that disappears with everything in it.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let temp = SystemHost.folders().temp.unwrap();
        let path = temp.join(format!("tete-bin-test-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str, content: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every name in the bins of all drives that the current user may list.
fn listing() -> BTreeSet<PathBuf> {
    let mut found = BTreeSet::new();
    for drive in SystemHost.drives() {
        let Ok(users) = drive.root.join("$Recycle.Bin").read_dir() else {
            continue;
        };
        for user in users.flatten() {
            if let Ok(items) = user.path().read_dir() {
                found.extend(items.flatten().map(|item| item.path()));
            }
        }
    }
    found
}

fn expected(path: &Path) -> ExpectedItem {
    let identity = SystemHost.identity(path).unwrap();
    let (bytes, files) = measure(path);
    ExpectedItem { identity, bytes, files }
}

fn measure(top: &Path) -> (u64, u64) {
    let found = fs::symlink_metadata(top).unwrap();
    if found.is_file() {
        return (found.len(), 1);
    }
    let (mut bytes, mut files) = (0u64, 0u64);
    let mut folders = vec![top.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            let found = fs::symlink_metadata(entry.path()).unwrap();
            if found.is_dir() {
                folders.push(entry.path());
            } else if found.is_file() {
                bytes += found.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

fn there_and_back(path: &Path, check: impl Fn()) {
    let room = SystemTrash.room(path).unwrap();
    let wanted = expected(path);
    let identity = wanted.identity;

    let item = SystemTrash.recycle(path, &wanted).unwrap();
    assert!(!path.exists());
    assert_eq!(SystemTrash.holds(&item), Some(true));
    assert_eq!(SystemTrash.find(path, identity), Ok(Some(item.clone())));
    assert!(SystemTrash.room(path).unwrap() <= room);

    SystemTrash.restore(&item, path).unwrap();
    check();
    assert_eq!(SystemHost.identity(path), Some(identity));
    assert_eq!(SystemTrash.holds(&item), Some(false));
    assert_eq!(SystemTrash.find(path, identity), Ok(None));
    assert_eq!(SystemTrash.restore(&item, path), Err(TrashError::Missing));

    let item = SystemTrash.recycle(path, &wanted).unwrap();
    SystemTrash.purge(&item).unwrap();
    assert!(!path.exists());
    assert_eq!(SystemTrash.holds(&item), Some(false));
    assert_eq!(SystemTrash.purge(&item), Err(TrashError::Missing));
}

/// One test, because the listings of two tests at once would disturb each
/// other.
#[test]
#[ignore = "uses the real Recycle Bin"]
fn only_our_own_items_come_and_go() {
    let before = listing();
    let scratch = Scratch::new("main");

    // Composed and decomposed Vietnamese are different names on NTFS.
    for name in ["plain.txt", "B\u{1ea3}n v\u{1ebd}.txt", "Ba\u{309}n ve\u{303}.txt"] {
        let file = scratch.file(name, name);
        there_and_back(&file, || {
            assert_eq!(fs::read_to_string(&file).unwrap(), name);
        });
    }

    let file = scratch.file("read-only.txt", "locked");
    let mut rights = fs::metadata(&file).unwrap().permissions();
    rights.set_readonly(true);
    fs::set_permissions(&file, rights).unwrap();
    there_and_back(&file, || {
        assert_eq!(fs::read_to_string(&file).unwrap(), "locked");
    });

    let inner = scratch.file(r"folder\sub\a.bin", "inside");
    let folder = scratch.0.join("folder");
    there_and_back(&folder, || {
        assert_eq!(fs::read_to_string(&inner).unwrap(), "inside");
    });

    refusals(&scratch);
    restoring_never_overwrites(&scratch);
    a_forged_address_reaches_nothing(&scratch);

    drop(scratch);
    assert_eq!(listing(), before);
}

fn refusals(scratch: &Scratch) {
    let missing = scratch.0.join("missing");
    let dummy = ExpectedItem { identity: Identity { volume: 0, file: 0 }, bytes: 0, files: 0 };
    assert_eq!(SystemTrash.recycle(&missing, &dummy), Err(TrashError::Missing));

    let held = scratch.file("held.txt", "held");
    let handle = fs::OpenOptions::new().read(true).share_mode(1).open(&held).unwrap();
    assert_eq!(SystemTrash.recycle(&held, &expected(&held)), Err(TrashError::InUse));
    drop(handle);
    assert!(held.exists());

    let dotted = PathBuf::from(format!(r"\\?\{}\dot.", scratch.0.display()));
    fs::write(&dotted, "dot").unwrap();
    let dotted_id = SystemHost.identity(&dotted).unwrap();
    let dotted_expected = ExpectedItem { identity: dotted_id, bytes: 3, files: 1 };
    assert!(SystemTrash.recycle(&scratch.0.join("dot."), &dotted_expected).is_err());
    assert_eq!(fs::read_to_string(&dotted).unwrap(), "dot");
    fs::remove_file(&dotted).unwrap();

    // Larger than the whole bin. The space is reserved, never written.
    let room = SystemTrash.room(&scratch.0).unwrap();
    let huge = scratch.file("huge.bin", "");
    let grown = fs::OpenOptions::new().write(true).open(&huge).and_then(|file| file.set_len(room + 1));
    if grown.is_ok() {
        assert_eq!(SystemTrash.recycle(&huge, &expected(&huge)), Err(TrashError::Refused));
        assert!(huge.exists());
    }
    fs::remove_file(&huge).unwrap();
}

fn restoring_never_overwrites(scratch: &Scratch) {
    let file = scratch.file(r"gone\taken.txt", "old");
    let item = SystemTrash.recycle(&file, &expected(&file)).unwrap();

    scratch.file(r"gone\taken.txt", "new");
    let refused = SystemTrash.restore(&item, &file);
    assert_eq!(refused, Err(TrashError::Occupied));
    assert_eq!(fs::read_to_string(&file).unwrap(), "new");
    assert_eq!(SystemTrash.holds(&item), Some(true));

    let elsewhere = scratch.0.join("elsewhere.txt");
    assert!(SystemTrash.restore(&item, &elsewhere).is_err());
    assert!(!elsewhere.exists());

    // The folder it came from is made again.
    fs::remove_dir_all(scratch.0.join("gone")).unwrap();
    SystemTrash.restore(&item, &file).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "old");
}

fn a_forged_address_reaches_nothing(scratch: &Scratch) {
    let file = scratch.file("mine.txt", "mine");
    let item = SystemTrash.recycle(&file, &expected(&file)).unwrap();
    let parts: Vec<&str> = item.0.split('|').collect();
    let [volume, id, place, original] = parts[..] else {
        panic!("{item:?}");
    };
    let bystander = scratch.file("bystander.txt", "safe");
    let bystander = bystander.display();
    for forged in [
        format!("{volume}|{id}|{bystander}|{original}"),
        format!("{volume}|{id}|{place}|{bystander}"),
        format!("{volume}|1|{place}|{original}"),
        format!("1|{id}|{place}|{original}"),
    ] {
        let forged = TrashRef(forged);
        assert!(SystemTrash.purge(&forged).is_err(), "{forged:?}");
        assert!(SystemTrash.restore(&forged, &file).is_err(), "{forged:?}");
    }
    assert!(scratch.0.join("bystander.txt").exists());
    assert_eq!(SystemTrash.holds(&item), Some(true));
    SystemTrash.purge(&item).unwrap();
}
