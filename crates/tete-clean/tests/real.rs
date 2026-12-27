//! The cleaner with the real system and the real Recycle Bin, on files that
//! this test makes itself.
//!
//! Ignored by default because it touches the user's bin:
//! `cargo test -p tete-clean --test real -- --ignored`

#![cfg(windows)]
// Clippy does not count helper functions in here as tests.
#![allow(clippy::unwrap_used)]

use std::fs::{self, FileTimes, OpenOptions};
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant, SystemTime};

use tete_clean::{Cleaner, Journal, KeptReason};
use tete_core::{
    Action, Area, ExpectedFile, FileEntry, Finding, Group, Guard, Host, Phrase, RecordState, Target,
};
use tete_platform::host::SystemHost;
use tete_platform::trash::SystemTrash;

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn make_old(path: &Path) {
    const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let month_ago = SystemTime::now() - Duration::from_secs(30 * 86_400);
    let handle = OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .unwrap();
    handle.set_times(FileTimes::new().set_created(month_ago).set_modified(month_ago)).unwrap();
}

fn finding(root: &Path, path: &Path) -> Finding {
    let file = path.join("bản vẽ.tmp");
    let meta = fs::symlink_metadata(&file).unwrap();
    let entry = FileEntry {
        path: PathBuf::from("bản vẽ.tmp"),
        bytes: meta.len(),
        created: meta.created().ok(),
        modified: meta.modified().unwrap(),
    };
    let entries = vec![ExpectedFile { entry, identity: SystemHost.identity(&file).unwrap() }];
    let target = Target {
        path: path.to_path_buf(),
        root: root.to_path_buf(),
        identity: SystemHost.identity(path).unwrap(),
        bytes: 10,
        files: 1,
        newest: SystemTime::now(),
        entries,
        companion: None,
    };
    Finding {
        id: "test:1".into(),
        rule: "test",
        area: Area::Temp,
        group: Group::Junk,
        name: Phrase::default(),
        reason: Phrase::default(),
        about: Phrase::default(),
        evidence: Vec::new(),
        outcome: Phrase::default(),
        bytes: 10,
        files: 1,
        largest: Vec::new(),
        targets: vec![target],
        guard: Guard {
            owners: vec!["no-such-program.exe"],
            min_age_days: 7,
            // A real installer may be at work while the tests run.
            no_installer: false,
            unreferenced: true,
            only_for_repairs: true,
        },
        action: Action::Recycle,
        reveal: None,
    }
}

#[test]
#[ignore = "touches the real Recycle Bin"]
fn there_and_back_and_gone() {
    let temp = SystemHost.folders().temp.unwrap();
    let root = temp.join(format!("tete-real-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let folder = scratch.0.join("Đồ án cũ");
    let file = folder.join("bản vẽ.tmp");
    fs::create_dir(&folder).unwrap();
    fs::write(&file, "0123456789").unwrap();

    let journal = Arc::new(Journal::open(&scratch.0.join("journal")).unwrap());
    let cleaner = Cleaner::new(Arc::new(SystemHost), Arc::new(SystemTrash), Arc::clone(&journal));
    let find = |path: &Path, identity| SystemTrash.find(path, identity);
    assert_eq!(cleaner.settle(&find), []);
    let clean = || {
        let started = Instant::now();
        let finding = finding(&scratch.0, &folder);
        let report = cleaner.recycle(&[finding], &AtomicBool::new(false), &mut |_| {});
        println!("one target: {:?}", started.elapsed());
        report
    };

    // Made a moment ago, so the age gate holds it.
    assert_eq!(clean().outcomes[0].kept[0].reason, KeptReason::TooNew);

    make_old(&file);
    make_old(&folder);
    let report = clean();
    assert_eq!(report.outcomes[0].kept, []);
    assert!(!folder.exists());

    let undone = cleaner.undo(report.record.unwrap()).unwrap();
    assert_eq!((undone.restored.as_slice(), undone.kept.len()), ([folder.clone()].as_slice(), 0));
    assert_eq!(fs::read_to_string(&file).unwrap(), "0123456789");

    let record = clean().record.unwrap();
    let purged = cleaner.purge(record).unwrap();
    assert_eq!((purged.items, purged.bytes, purged.kept.len()), (1, 10, 0));
    assert!(!folder.exists());
    assert!(journal.records().iter().all(|record| record.state != RecordState::Open));
}
