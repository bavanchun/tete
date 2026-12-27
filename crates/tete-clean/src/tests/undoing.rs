//! The way back, and the way out for good.

use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use tete_core::{ExpectedItem, Host, Identity, RecordKind, RecordState, Trash, TrashError, TrashRef};
use tete_platform::host::SystemHost;

use super::world::{FakeTrash, Mood, World, junction};
use crate::gate::is_missing;
use crate::journal::Event;
use crate::{Cleaner, Journal, KeptReason, UndoError};

#[test]
fn undo_brings_everything_back_once() {
    let world = World::new("undo");
    let (a, b) = (world.file("a.tmp"), world.file(r"x\b.tmp"));
    let record = world.run(&[world.finding(&[&a, &b])]).record.unwrap();
    // The folder it came from is gone by now.
    fs::remove_dir(world.root.join("x")).unwrap();

    let undone = world.cleaner().undo(record).unwrap();
    assert_eq!((undone.restored.len(), undone.bytes), (2, 20));
    assert_eq!(undone.kept, []);
    assert_eq!(fs::read_to_string(&a).unwrap(), "0123456789");
    assert_eq!(fs::read_to_string(&b).unwrap(), "0123456789");
    assert_eq!(world.journal().records()[0].state, RecordState::Undone);

    let again = world.cleaner().undo(record);
    assert!(matches!(again, Err(UndoError::NothingLeft)));
    let unknown = world.cleaner().undo(999);
    assert!(matches!(unknown, Err(UndoError::NoSuchRecord)));
}

#[test]
fn undo_replaces_nothing_and_says_so() {
    let world = World::new("occupied");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let record = world.run(&[world.finding(&[&a, &b])]).record.unwrap();
    fs::write(&a, "new").unwrap();

    let undone = world.cleaner().undo(record).unwrap();
    assert_eq!(undone.restored, [b]);
    assert_eq!(undone.kept[0].reason, KeptReason::Occupied);
    assert_eq!(fs::read_to_string(&a).unwrap(), "new");
    assert_eq!(world.journal().records()[0].state, RecordState::Open);

    // Once the place is free, the rest can follow.
    fs::remove_file(&a).unwrap();
    assert_eq!(world.cleaner().undo(record).unwrap().restored, [a]);
    assert_eq!(world.journal().records()[0].state, RecordState::Undone);
}

#[test]
fn undo_does_not_write_through_a_link() {
    let world = World::new("undo-link");
    let file = world.file(r"x\a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    let elsewhere = world.scratch.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::remove_dir(world.root.join("x")).unwrap();
    junction(&world.root.join("x"), &elsewhere);

    let undone = world.cleaner().undo(record).unwrap();
    assert_eq!(undone.kept[0].reason, KeptReason::Detour);
    assert!(!elsewhere.join("a.tmp").exists());
}

#[test]
fn undo_reports_what_the_bin_has_lost() {
    let world = World::new("emptied");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let record = world.run(&[world.finding(&[&a, &b])]).record.unwrap();
    // Somebody emptied a part of the bin.
    fs::remove_file(world.scratch.path().join(r"bin\0")).unwrap();
    let undone = world.cleaner().undo(record).unwrap();
    assert_eq!(undone.restored, [b]);
    assert_eq!(undone.kept[0].reason, KeptReason::NotInTrash);
    assert_eq!(world.journal().records()[0].state, RecordState::Final);
}

#[test]
fn purge_reports_what_the_bin_has_lost() {
    let world = World::new("purge-emptied");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let record = world.run(&[world.finding(&[&a, &b])]).record.unwrap();
    fs::remove_file(world.scratch.path().join(r"bin\0")).unwrap();
    let purged = world.cleaner().purge(record).unwrap();
    assert_eq!((purged.items, purged.bytes, purged.kept.len()), (1, 10, 1));
    assert_eq!((&purged.kept[0].path, purged.kept[0].reason), (&a, KeptReason::NotInTrash));
}

#[test]
fn a_bin_that_does_not_say_what_it_holds_is_left_alone() {
    let world = World::new("silent-undo");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    world.trash.silent.store(true, Ordering::Relaxed);
    assert_eq!(world.cleaner().undo(record).unwrap().kept[0].reason, KeptReason::Unknown);
    assert_eq!(world.cleaner().purge(record).unwrap().kept[0].reason, KeptReason::Unknown);
    assert!(!file.exists() && world.journal().unsettled().is_empty());
    world.trash.silent.store(false, Ordering::Relaxed);
    assert_eq!(world.cleaner().undo(record).unwrap().restored, [file]);
}

/// Success is what the disk shows, not what the bin claims.
#[test]
fn an_undo_or_purge_that_only_claims_success_has_not_happened() {
    let world = World::new("claims");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    world.trash.set_mood(Mood::Pretends);
    let undone = world.cleaner().undo(record).unwrap();
    assert_eq!((undone.restored.len(), undone.kept[0].reason), (0, KeptReason::Unconfirmed));
    let purged = world.cleaner().purge(record).unwrap();
    assert_eq!((purged.items, purged.kept[0].reason), (0, KeptReason::Unconfirmed));
    assert_eq!(world.journal().records()[0].state, RecordState::Open);
    world.trash.set_mood(Mood::Good);
    assert_eq!(world.cleaner().undo(record).unwrap().restored, [file]);
}

/// The bin reports a failure, and the item is gone all the same.
#[test]
fn a_purge_that_fails_with_nothing_left_is_looked_into_later() {
    let world = World::new("purge-panics");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    world.trash.set_mood(Mood::Panics);
    let purged = world.cleaner().purge(record).unwrap();
    assert_eq!((purged.items, purged.kept[0].reason), (0, KeptReason::Unconfirmed));
    assert_eq!(world.journal().unsettled().len(), 1);
}

#[test]
fn a_failed_undo_can_be_tried_again() {
    let world = World::new("undo-fails");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    world.trash.set_mood(Mood::Refuses(TrashError::InUse));
    let undone = world.cleaner().undo(record).unwrap();
    assert_eq!(undone.kept[0].reason, KeptReason::InUse);
    assert!(world.journal().unsettled().is_empty());
    world.trash.set_mood(Mood::Good);
    assert_eq!(world.cleaner().undo(record).unwrap().restored, [file]);
}

#[test]
fn purge_takes_one_record_and_leaves_the_others() {
    let world = World::new("purge");
    let (a, b) = (world.file("a.tmp"), world.file(r"x\b.tmp"));
    let first = world.run(&[world.finding(&[&a])]).record.unwrap();
    let folder = world.root.join("x");
    world.settle_down();
    let second = world.run(&[world.finding(&[&folder])]).record.unwrap();

    let purged = world.cleaner().purge(second).unwrap();
    assert_eq!((purged.items, purged.bytes, purged.kept.len()), (1, 10, 0));
    let bin = world.scratch.path().join("bin");
    assert!(bin.join("0").exists() && !bin.join("1").exists());

    let records = world.journal().records();
    let states: Vec<_> = records.iter().map(|r| r.state).collect();
    assert_eq!(states, [RecordState::Final, RecordState::Final, RecordState::Open]);
    let gone = RecordKind::Purged { items: 1, bytes: 10 };
    assert_eq!(records[0].kind, gone);
    assert!(world.cleaner().undo(second).is_err());
    assert_eq!(world.cleaner().undo(first).unwrap().restored, [a]);
    assert!(!b.exists());
}

#[test]
fn a_failed_purge_leaves_the_item_open() {
    let world = World::new("purge-fails");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    world.trash.set_mood(Mood::Refuses(TrashError::Denied));
    let purged = world.cleaner().purge(record).unwrap();
    assert_eq!((purged.items, purged.bytes), (0, 0));
    assert_eq!(purged.kept[0].reason, KeptReason::Denied);
    let records = world.journal().records();
    assert_eq!((records.len(), records[0].state), (1, RecordState::Open));
}

#[test]
fn a_second_instance_undoes_and_purges_nothing() {
    let world = World::new("undo-second");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    let _first = world.journal();
    let second = world.cleaner();
    assert!(matches!(second.undo(record), Err(UndoError::Journal(_))));
    assert!(matches!(second.purge(record), Err(UndoError::Journal(_))));
    assert!(!file.exists());
}

#[test]
fn undo_refuses_a_dangling_junction_on_the_way_back() {
    let world = World::new("undo-dangling");
    let file = world.file(r"x\a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    let gone = world.scratch.path().join("gone");
    fs::create_dir(&gone).unwrap();
    fs::remove_dir(world.root.join("x")).unwrap();
    junction(&world.root.join("x"), &gone);
    fs::remove_dir(&gone).unwrap();

    let undone = world.cleaner().undo(record).unwrap();
    assert!(undone.restored.is_empty());
    assert_eq!(undone.kept.first().map(|k| k.reason), Some(KeptReason::Detour));
}

/// An item in the bin, and a journal that says it came from this path.
fn came_from(world: &World, path: &Path) -> (Arc<Journal>, u64, PathBuf) {
    let item = world.scratch.path().join(r"bin\0");
    fs::write(&item, "0123456789").unwrap();
    let journal = world.journal();
    let record = journal
        .write_numbered(|record| Event::Intent {
            record,
            rule: "test".into(),
            finding: "f".into(),
            path: path.to_str().unwrap().into(),
            identity: SystemHost.identity(&item).unwrap().into(),
            bytes: 10,
            files: 1,
            is_dir: Some(false),
        })
        .unwrap();
    journal.write(Event::Trashed { item: record, trash_ref: "0".into() }).unwrap();
    (journal, record, item)
}

/// Anyone may have edited the journal.
#[test]
fn undo_goes_to_no_odd_path() {
    for odd in [r"x\..\a.tmp", "a.tmp.", "a.tmp:stream", "NUL"] {
        let world = World::new("undo-odd");
        let path = format!(r"{}\{odd}", world.root.display());
        let (journal, record, item) = came_from(&world, Path::new(&path));
        let undone = world.cleaner_with(journal).undo(record).unwrap();
        assert_eq!(undone.kept.first().map(|k| k.reason), Some(KeptReason::OddPath), "{odd}");
        assert!(undone.restored.is_empty() && item.exists(), "{odd}");
    }
    let world = World::new("undo-plain");
    let path = world.root.join("a.tmp");
    let (journal, record, item) = came_from(&world, &path);
    assert_eq!(world.cleaner_with(journal).undo(record).unwrap().restored, [path]);
    assert!(!item.exists());
}

/// Making the folders again would need the drive to be there.
#[test]
fn undo_waits_for_a_drive_that_is_missing() {
    let world = World::new("undo-no-drive");
    let missing = |drive: &PathBuf| is_missing(drive) == Some(true);
    let drives = ('D'..='Z').rev().map(|letter| PathBuf::from(format!(r"{letter}:\")));
    let Some(drive) = drives.into_iter().find(missing) else { return };
    let (journal, record, item) = came_from(&world, &drive.join(r"folder\a.tmp"));

    let undone = world.cleaner_with(journal.clone()).undo(record).unwrap();
    assert_eq!(undone.kept.first().map(|k| k.reason), Some(KeptReason::Unknown));
    assert!(item.exists() && journal.unsettled().is_empty());
}

struct LockOnOp {
    inner: Arc<FakeTrash>,
    journal_path: PathBuf,
    lock: Mutex<Option<File>>,
}

impl LockOnOp {
    fn lock_journal(&self) {
        let mut slot = self.lock.lock().unwrap();
        if slot.is_none() {
            let file = OpenOptions::new().read(true).write(true).open(&self.journal_path).unwrap();
            file.lock().unwrap();
            *slot = Some(file);
        }
    }
}

impl Trash for LockOnOp {
    fn recycle(&self, path: &Path, expected: &ExpectedItem) -> Result<TrashRef, TrashError> {
        self.inner.recycle(path, expected)
    }
    fn restore(&self, item: &TrashRef, original: &Path) -> Result<(), TrashError> {
        self.inner.restore(item, original)?;
        self.lock_journal();
        Ok(())
    }
    fn purge(&self, item: &TrashRef) -> Result<(), TrashError> {
        self.inner.purge(item)?;
        self.lock_journal();
        Ok(())
    }
    fn holds(&self, item: &TrashRef) -> Option<bool> {
        self.inner.holds(item)
    }
    fn holds_identity(&self, item: &TrashRef, expected: Identity) -> Option<bool> {
        self.inner.holds_identity(item, expected)
    }
    fn room(&self, path: &Path) -> Option<u64> {
        self.inner.room(path)
    }
}

#[test]
fn undo_and_purge_stop_on_journal_failure() {
    let world = World::new("undo-journal-stop");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let record = world.run(&[world.finding(&[&a, &b])]).record.unwrap();
    let journal_path = world.scratch.path().join(r"journal\journal.jsonl");
    let trash = Arc::new(LockOnOp { inner: world.trash.clone(), journal_path, lock: Mutex::new(None) });
    let cleaner = Cleaner::new(world.host.clone(), trash.clone(), world.journal());
    let undone = cleaner.undo(record).unwrap();
    let reasons: Vec<_> = undone.kept.iter().map(|k| k.reason).collect();
    assert_eq!(reasons, [KeptReason::JournalFailed, KeptReason::Halted]);
    assert!(!a.exists());
    drop(trash.lock.lock().unwrap().take());

    let world = World::new("purge-journal-stop");
    let (c, d) = (world.file("c.tmp"), world.file("d.tmp"));
    let record = world.run(&[world.finding(&[&c, &d])]).record.unwrap();
    let journal_path = world.scratch.path().join(r"journal\journal.jsonl");
    let trash = Arc::new(LockOnOp { inner: world.trash.clone(), journal_path, lock: Mutex::new(None) });
    let cleaner = Cleaner::new(world.host.clone(), trash.clone(), world.journal());
    let purged = cleaner.purge(record).unwrap();
    let reasons: Vec<_> = purged.kept.iter().map(|k| k.reason).collect();
    assert_eq!(reasons, [KeptReason::JournalFailed, KeptReason::Halted]);
    assert!(world.scratch.path().join(r"bin\1").exists());
    drop(trash.lock.lock().unwrap().take());
}

struct PartialPurgeTrash {
    inner: Arc<FakeTrash>,
    bin: PathBuf,
}

impl Trash for PartialPurgeTrash {
    fn recycle(&self, path: &Path, expected: &ExpectedItem) -> Result<TrashRef, TrashError> {
        self.inner.recycle(path, expected)
    }
    fn restore(&self, item: &TrashRef, original: &Path) -> Result<(), TrashError> {
        self.inner.restore(item, original)
    }
    fn purge(&self, item: &TrashRef) -> Result<(), TrashError> {
        fs::remove_file(self.bin.join(&item.0).join("a.tmp")).unwrap();
        Err(TrashError::Denied)
    }
    fn holds(&self, item: &TrashRef) -> Option<bool> {
        self.inner.holds(item)
    }
    fn holds_identity(&self, item: &TrashRef, expected: Identity) -> Option<bool> {
        self.inner.holds_identity(item, expected)
    }
    fn room(&self, path: &Path) -> Option<u64> {
        self.inner.room(path)
    }
}

#[test]
fn a_failed_directory_purge_is_not_marked_still_trashed() {
    let world = World::new("partial-purge");
    world.file(r"junk\a.tmp");
    world.file(r"junk\b.tmp");
    let folder = world.root.join("junk");
    let record = world.run(&[world.finding(&[&folder])]).record.unwrap();
    let trash =
        Arc::new(PartialPurgeTrash { inner: world.trash.clone(), bin: world.scratch.path().join("bin") });
    let journal = world.journal();
    let cleaner = Cleaner::new(world.host.clone(), trash, journal.clone());
    let purged = cleaner.purge(record).unwrap();
    assert_eq!(purged.kept.first().map(|k| k.reason), Some(KeptReason::Unconfirmed));
    assert_eq!(journal.unsettled().len(), 1);
}

#[test]
fn a_failed_one_file_folder_purge_is_not_marked_still_trashed() {
    let world = World::new("partial-purge-one");
    world.file(r"junk\a.tmp");
    let folder = world.root.join("junk");
    let record = world.run(&[world.finding(&[&folder])]).record.unwrap();
    let trash =
        Arc::new(PartialPurgeTrash { inner: world.trash.clone(), bin: world.scratch.path().join("bin") });
    let journal = world.journal();
    let cleaner = Cleaner::new(world.host.clone(), trash, journal.clone());
    let purged = cleaner.purge(record).unwrap();
    assert_eq!(purged.kept.first().map(|k| k.reason), Some(KeptReason::Unconfirmed));
    assert_eq!(journal.unsettled().len(), 1);
}
