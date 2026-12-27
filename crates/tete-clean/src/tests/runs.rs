//! Whole runs: order, progress, room, stopping, and bins that misbehave.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tete_core::{
    Companion, ExpectedItem, Host, Identity, RecordKind, RecordState, Trash, TrashError, TrashRef,
};
use tete_platform::host::SystemHost;

use super::world::{FakeTrash, Mood, OWNER, World, process};
use crate::testing::LAST_NUMBER;
use crate::{Cleaner, KeptReason, Progress};

#[test]
fn a_run_tells_what_it_does_and_writes_it_down() {
    let world = World::new("progress");
    let (a, b, c) = (world.file("a.tmp"), world.file("b.tmp"), world.file("c.tmp"));
    let first = world.finding(&[&a, &b]);
    let mut second = world.finding(&[&c]);
    second.guard.owners = vec!["other.exe"];
    world.host.set().processes = Some(vec![process("other.exe", None)]);

    let (report, news) = world.run_watched(&[first, second]);
    let reason = KeptReason::OwnerOpen("other.exe");
    assert_eq!(
        news,
        [
            Progress::Started { finding: 0 },
            Progress::Moved { finding: 0, bytes: 10 },
            Progress::Moved { finding: 0, bytes: 20 },
            Progress::Done { finding: 0 },
            Progress::Started { finding: 1 },
            Progress::Kept { finding: 1, reason },
        ]
    );
    assert_eq!((report.items(), report.bytes()), (2, 20));

    let records = world.journal().records();
    assert_eq!(records.len(), 1);
    assert_eq!(Some(records[0].id), report.record);
    assert_eq!(records[0].state, RecordState::Open);
    let RecordKind::Recycled { items, bytes, moved } = &records[0].kind else {
        panic!("{records:?}");
    };
    assert_eq!((*items, *bytes), (2, 20));
    let paths: Vec<_> = moved.iter().map(|item| item.original.clone()).collect();
    assert_eq!(paths, [a, b]);
}

#[test]
fn the_bin_has_to_take_the_whole_run() {
    let world = World::new("room");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let findings = [world.finding(&[&a]), world.finding(&[&b])];
    // Enough for either, not for both.
    *world.trash.room.lock().unwrap() = Some(15);
    let report = world.run(&findings);
    for outcome in &report.outcomes {
        assert_eq!(outcome.kept[0].reason, KeptReason::TrashFull);
    }
    assert!(a.exists() && b.exists());
    // What is refused anyway needs no room.
    let mut findings = findings;
    findings[1].group = tete_core::Group::Hold;
    let report = world.run(&findings);
    assert_eq!(report.items(), 1);
}

/// Something else filled the bin, or it was switched off, during the run.
#[test]
fn the_bin_is_asked_again_right_before_the_move() {
    const LAST_LOOK: u32 = 3;
    for (room, reason) in
        [(Some(9), KeptReason::TrashFull), (Some(0), KeptReason::TrashFull), (None, KeptReason::Unknown)]
    {
        let world = World::new("room-again");
        let finding = world.finding(&[&world.file("a.tmp")]);
        let trash = world.trash.clone();
        let hook = Box::new(move || *trash.room.lock().unwrap() = room);
        world.host.set().at_question.insert(LAST_LOOK, hook);
        world.refuses(&finding, reason);
    }
}

/// What has moved already lies in the bin and takes its room there.
#[test]
fn each_target_needs_room_only_once() {
    let world = World::new("room-shrinks");
    let finding = world.finding(&[&world.file("a.tmp"), &world.file("b.tmp")]);
    *world.trash.room.lock().unwrap() = Some(20);
    let trash = world.trash.clone();
    // The first question about the second target.
    let hook = Box::new(move || *trash.room.lock().unwrap() = Some(10));
    world.host.set().at_question.insert(5, hook);
    world.accepts(&finding);
}

#[test]
fn a_stop_while_a_target_is_checked_comes_in_time() {
    let world = World::new("stop-early");
    let file = world.file("a.tmp");
    let stop = Arc::new(AtomicBool::new(false));
    let told = stop.clone();
    let hook = Box::new(move || told.store(true, Ordering::Relaxed));
    world.host.set().at_question.insert(2, hook);
    let report = world.cleaner().recycle(&[world.finding(&[&file])], &stop, &mut |_| {});
    assert_eq!(report.outcomes[0].kept[0].reason, KeptReason::Stopped);
    assert!(file.exists());
    // Nothing was announced that would have to be looked into later.
    assert!(world.journal().unsettled().is_empty());
    let log = fs::read_to_string(world.scratch.path().join(r"journal\journal.jsonl")).unwrap();
    assert_eq!(log, "");
}

#[test]
fn a_bin_that_does_not_answer_is_asked_once() {
    let world = World::new("silent-bin");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    *world.trash.room.lock().unwrap() = None;
    world.refuses(&world.finding(&[&a, &b]), KeptReason::Unknown);
    let journal = world.scratch.path().join(r"journal\journal.jsonl");
    assert_eq!(fs::read_to_string(journal).unwrap(), "");
}

#[test]
fn stop_is_honoured_between_targets() {
    let world = World::new("stop");
    let files = [world.file("a.tmp"), world.file("b.tmp"), world.file("c.tmp")];
    let findings = [world.finding(&[&files[0], &files[1]]), world.finding(&[&files[2]])];
    let stop = AtomicBool::new(false);
    let report = world.cleaner().recycle(&findings, &stop, &mut |news| {
        if matches!(news, Progress::Moved { .. }) {
            stop.store(true, Ordering::Relaxed);
        }
    });
    assert_eq!(report.items(), 1);
    assert_eq!(report.outcomes[0].kept[0].reason, KeptReason::Stopped);
    assert_eq!(report.outcomes[1].kept[0].reason, KeptReason::Stopped);
    assert!(files[1].exists() && files[2].exists());
}

#[test]
fn a_run_that_is_stopped_before_it_begins_looks_at_nothing() {
    let world = World::new("stop-first");
    let finding = world.finding(&[&world.file("a.tmp")]);
    let asked = Arc::new(AtomicBool::new(false));
    let told = asked.clone();
    world.host.set().at_question.insert(1, Box::new(move || told.store(true, Ordering::Relaxed)));
    let report = world.cleaner().recycle(&[finding], &AtomicBool::new(true), &mut |_| {});
    assert_eq!(report.outcomes[0].kept[0].reason, KeptReason::Stopped);
    assert!(!asked.load(Ordering::Relaxed));
}

#[test]
fn an_owner_that_opens_in_the_middle_stops_the_rest() {
    let world = World::new("middle");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let finding = world.finding(&[&a, &b]);
    let host = world.host.clone();
    let hook = Box::new(move || host.set().processes = Some(vec![process(OWNER, None)]));
    // The first question of the second target.
    world.host.set().at_question.insert(5, hook);
    let report = world.run(&[finding]);
    assert_eq!(report.items(), 1);
    let reason = report.outcomes[0].kept[0].reason;
    assert_eq!(reason, KeptReason::OwnerOpen(OWNER));
    assert!(!a.exists() && b.exists());
}

#[test]
fn a_refusal_is_reported_and_the_run_goes_on() {
    let world = World::new("refusal");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let finding = world.finding(&[&a, &b]);
    world.trash.set_mood(Mood::Refuses(TrashError::Denied));
    world.refuses(&finding, KeptReason::Denied);
    world.trash.set_mood(Mood::Refuses(TrashError::Refused));
    world.refuses(&finding, KeptReason::TrashRefused);
    world.trash.set_mood(Mood::Good);
    world.accepts(&finding);
}

/// Whatever the bin claims, the disk decides, and doubt ends the run.
#[test]
fn a_bin_that_does_not_tell_the_truth_ends_the_run() {
    for mood in [Mood::Pretends, Mood::Panics, Mood::Forgets, Mood::Links] {
        let world = World::new("lies");
        let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
        let finding = world.finding(&[&a, &b]);
        world.trash.set_mood(mood.clone());
        let report = world.run(&[finding]);
        let reasons: Vec<_> = report.outcomes[0].kept.iter().map(|k| k.reason).collect();
        assert_eq!(reasons, [KeptReason::Unconfirmed, KeptReason::Halted], "{mood:?}");
        assert_eq!(report.record, None);
        assert!(b.exists());
        // The journal claims nothing, and remembers to look.
        let journal = world.journal();
        assert_eq!((journal.records().len(), journal.unsettled().len()), (0, 1));
    }
}

/// Another handle locks the file, so that writing to it fails.
#[test]
fn without_a_journal_nothing_moves() {
    let world = World::new("no-journal");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let finding = world.finding(&[&a, &b]);
    let cleaner = world.cleaner();
    let path = world.scratch.path().join(r"journal\journal.jsonl");
    let other = OpenOptions::new().read(true).write(true).open(path).unwrap();
    other.lock().unwrap();
    let report = cleaner.recycle(&[finding], &AtomicBool::new(false), &mut |_| {});
    let reasons: Vec<_> = report.outcomes[0].kept.iter().map(|k| k.reason).collect();
    assert_eq!(reasons, [KeptReason::JournalFailed; 2]);
    assert!(a.exists() && b.exists());
}

/// What the journal does not take in could not be found again later.
#[test]
fn an_announcement_that_counts_for_nothing_stops_the_run() {
    let world = World::new("refused-line");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let finding = world.finding(&[&a, &b]);
    let folder = world.scratch.path().join("journal");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("journal.jsonl"), LAST_NUMBER).unwrap();
    let report = world.run(&[finding]);
    let reasons: Vec<_> = report.outcomes[0].kept.iter().map(|k| k.reason).collect();
    assert_eq!(reasons, [KeptReason::JournalFailed; 2]);
    assert!(a.exists() && b.exists());
}

#[test]
fn a_second_instance_cleans_nothing() {
    let world = World::new("second");
    let file = world.file("a.tmp");
    let first = world.journal();
    world.refuses(&world.finding(&[&file]), KeptReason::AnotherInstance);
    drop(first);
    world.accepts(&world.finding(&[&file]));
}

#[test]
fn the_same_target_twice_is_moved_once() {
    let world = World::new("twice");
    let file = world.file("a.tmp");
    let finding = world.finding(&[&file, &file]);
    let report = world.run(&[finding]);
    assert_eq!(report.items(), 1);
    assert_eq!(report.outcomes[0].kept[0].reason, KeptReason::Missing);
}

#[test]
fn what_the_gates_refuse_never_reaches_the_journal() {
    let world = World::new("quiet");
    let file = world.file("a.tmp");
    let mut finding = world.finding(&[&file]);
    finding.targets[0].root = PathBuf::from(r"X:\elsewhere");
    world.refuses(&finding, KeptReason::OutsideRoot);
    let journal = world.scratch.path().join(r"journal\journal.jsonl");
    assert_eq!(fs::read_to_string(journal).unwrap(), "");
}

#[test]
fn an_owner_that_opens_in_the_middle_stops_the_rest_with_default_memory() {
    let world = World::new("middle-mem");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let finding = world.finding(&[&a, &b]);
    let cleaner = Cleaner::new(world.host.clone(), world.trash.clone(), world.journal());
    let report = cleaner.recycle(&[finding], &AtomicBool::new(false), &mut |news| {
        if matches!(news, Progress::Moved { .. }) {
            world.host.set().processes = Some(vec![process(OWNER, None)]);
        }
    });
    assert_eq!(report.items(), 1);
    assert_eq!(report.outcomes[0].kept.first().map(|k| k.reason), Some(KeptReason::OwnerOpen(OWNER)));
    assert!(!a.exists() && b.exists());
}

/// Swaps the target right before recycling and records the replacement's
/// identity in its `TrashRef`. When `bypass_expected` is set, it mimics a
/// trash that lost a race after its pre-recycle check and still moved the swap.
struct SwappingTrash {
    inner: Arc<FakeTrash>,
    bin: PathBuf,
    saved: PathBuf,
    identities: Mutex<HashMap<String, Identity>>,
    only: Option<PathBuf>,
    bypass_expected: bool,
}

impl Trash for SwappingTrash {
    fn recycle(&self, path: &Path, expected: &ExpectedItem) -> Result<TrashRef, TrashError> {
        if self.only.as_deref().is_some_and(|only| only != path) {
            return self.inner.recycle(path, expected);
        }
        fs::rename(path, &self.saved).map_err(|error| TrashError::Other(error.to_string()))?;
        fs::write(path, "new user file").map_err(|error| TrashError::Other(error.to_string()))?;
        let replaced = SystemHost.identity(path).ok_or_else(|| TrashError::Other("no id".into()))?;
        let place = if self.bypass_expected {
            let place = TrashRef("0".to_owned());
            let dest = self.bin.join(&place.0);
            fs::rename(path, dest).map_err(|error| TrashError::Other(error.to_string()))?;
            place
        } else {
            self.inner.recycle(path, expected)?
        };
        self.identities.lock().unwrap().insert(place.0.clone(), replaced);
        Ok(place)
    }
    fn restore(&self, item: &TrashRef, original: &Path) -> Result<(), TrashError> {
        self.inner.restore(item, original)
    }
    fn purge(&self, item: &TrashRef) -> Result<(), TrashError> {
        self.inner.purge(item)
    }
    fn holds(&self, item: &TrashRef) -> Option<bool> {
        if self.inner.holds(item) != Some(true) {
            return Some(false);
        }
        let Some(expected) = self.identities.lock().unwrap().get(&item.0).copied() else {
            return self.inner.holds(item);
        };
        Some(SystemHost.identity(&self.bin.join(&item.0)) == Some(expected))
    }
    fn holds_identity(&self, item: &TrashRef, expected: Identity) -> Option<bool> {
        if !self.holds(item)? {
            return Some(false);
        }
        let Some(recorded) = self.identities.lock().unwrap().get(&item.0).copied() else {
            return self.inner.holds_identity(item, expected);
        };
        Some(recorded == expected && SystemHost.identity(&self.bin.join(&item.0))? == recorded)
    }
    fn room(&self, path: &Path) -> Option<u64> {
        self.inner.room(path)
    }
}

#[test]
fn a_replaced_target_is_not_accepted_as_trashed() {
    let world = World::new("swapped-recycle");
    let file = world.file("a.tmp");
    let finding = world.finding(&[&file]);
    let trash = Arc::new(SwappingTrash {
        inner: world.trash.clone(),
        bin: world.scratch.path().join("bin"),
        saved: world.scratch.path().join("saved-original"),
        identities: Mutex::new(HashMap::new()),
        only: None,
        bypass_expected: false,
    });
    let journal = world.journal();
    let cleaner = Cleaner::new(world.host.clone(), trash, journal.clone());
    let report = cleaner.recycle(&[finding], &AtomicBool::new(false), &mut |_| {});
    assert_eq!(report.items(), 0);
    assert_eq!(report.record, None);
    assert_eq!(report.outcomes[0].kept[0].reason, KeptReason::Changed);
    assert!(journal.unsettled().is_empty());
    assert_eq!(fs::read_to_string(&file).ok().as_deref(), Some("new user file"));
}

#[test]
fn a_replaced_target_does_not_halt_the_next_target() {
    let world = World::new("swapped-continues");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let finding = world.finding(&[&a, &b]);
    let trash = Arc::new(SwappingTrash {
        inner: world.trash.clone(),
        bin: world.scratch.path().join("bin"),
        saved: world.scratch.path().join("saved-original"),
        identities: Mutex::new(HashMap::new()),
        only: Some(a.clone()),
        bypass_expected: false,
    });
    let journal = world.journal();
    let cleaner = Cleaner::new(world.host.clone(), trash, journal.clone());
    let report = cleaner.recycle(&[finding], &AtomicBool::new(false), &mut |_| {});
    assert_eq!(report.items(), 1);
    assert!(report.record.is_some());
    assert_eq!(report.outcomes[0].kept.len(), 1);
    assert_eq!(report.outcomes[0].kept[0].reason, KeptReason::Changed);
    assert!(journal.unsettled().is_empty());
    assert_eq!(fs::read_to_string(&a).ok().as_deref(), Some("new user file"));
    assert!(!b.exists());
}

#[test]
fn a_trash_returning_another_identity_is_unconfirmed() {
    let world = World::new("wrong-id-recycle");
    let (a, b) = (world.file("a.tmp"), world.file("b.tmp"));
    let finding = world.finding(&[&a, &b]);
    let trash = Arc::new(SwappingTrash {
        inner: world.trash.clone(),
        bin: world.scratch.path().join("bin"),
        saved: world.scratch.path().join("saved-original"),
        identities: Mutex::new(HashMap::new()),
        only: None,
        bypass_expected: true,
    });
    let journal = world.journal();
    let cleaner = Cleaner::new(world.host.clone(), trash, journal.clone());
    let report = cleaner.recycle(&[finding], &AtomicBool::new(false), &mut |_| {});
    let reasons: Vec<_> = report.outcomes[0].kept.iter().map(|k| k.reason).collect();
    assert_eq!(report.items(), 0);
    assert_eq!(report.record, None);
    assert_eq!(reasons, [KeptReason::Unconfirmed, KeptReason::Halted]);
    assert_eq!(journal.unsettled().len(), 1);
    assert!(b.exists());
}

/// Simulates another process adding a user file inside a directory target
/// between `Gates::clear` and `RecycleItem`.
struct MutatingTrash {
    inner: Arc<FakeTrash>,
    add: PathBuf,
}

impl Trash for MutatingTrash {
    fn recycle(&self, path: &Path, expected: &ExpectedItem) -> Result<TrashRef, TrashError> {
        fs::write(&self.add, "late user file").map_err(|error| TrashError::Other(error.to_string()))?;
        self.inner.recycle(path, expected)
    }
    fn restore(&self, item: &TrashRef, original: &Path) -> Result<(), TrashError> {
        self.inner.restore(item, original)
    }
    fn purge(&self, item: &TrashRef) -> Result<(), TrashError> {
        self.inner.purge(item)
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
fn a_file_added_inside_a_folder_before_recycle_is_not_taken() {
    let world = World::new("late-child");
    world.file(r"junk\a.tmp");
    let folder = world.root.join("junk");
    let finding = world.finding(&[&folder]);
    let late = folder.join("late.txt");
    let trash = Arc::new(MutatingTrash { inner: world.trash.clone(), add: late.clone() });
    let cleaner = Cleaner::new(world.host.clone(), trash, world.journal());
    let report = cleaner.recycle(&[finding], &AtomicBool::new(false), &mut |_| {});
    assert_eq!(report.items(), 0);
    assert_eq!(report.record, None);
    assert!(late.exists());
}

#[test]
fn a_companion_or_its_folder_is_not_moved_in_the_same_run() {
    for (name, take_folder) in [("direct", false), ("parent", true)] {
        let world = World::new(name);
        let a = world.file(r"dup\copy.tmp");
        let b = world.file(r"keep\original.tmp");
        let b_id = SystemHost.identity(&b).unwrap();
        let b_mod = fs::symlink_metadata(&b).unwrap().modified().unwrap();
        let mut first = world.finding(&[&a]);
        first.targets[0].companion =
            Some(Companion::Unchanged { path: b.clone(), identity: b_id, bytes: 10, modified: b_mod });
        let second_path = if take_folder { world.root.join("keep") } else { b.clone() };
        let second = world.finding(&[&second_path]);
        let report = world.run(&[first, second]);
        assert_eq!(report.items(), 1, "{name}");
        assert_eq!(report.outcomes[1].kept.len(), 1, "{name}");
        assert!(b.exists(), "{name}");
    }
}

struct LockingTrash {
    inner: Arc<FakeTrash>,
    journal_path: PathBuf,
    lock: Mutex<Option<fs::File>>,
}

impl Trash for LockingTrash {
    fn recycle(&self, path: &Path, expected: &ExpectedItem) -> Result<TrashRef, TrashError> {
        let place = self.inner.recycle(path, expected)?;
        let file = OpenOptions::new().read(true).write(true).open(&self.journal_path).unwrap();
        file.lock().unwrap();
        *self.lock.lock().unwrap() = Some(file);
        Ok(place)
    }
    fn restore(&self, item: &TrashRef, original: &Path) -> Result<(), TrashError> {
        self.inner.restore(item, original)
    }
    fn purge(&self, item: &TrashRef) -> Result<(), TrashError> {
        self.inner.purge(item)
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
fn a_journal_failure_after_the_move_is_reported() {
    let world = World::new("trashed-journal-fail");
    let file = world.file("a.tmp");
    let finding = world.finding(&[&file]);
    let journal_path = world.scratch.path().join(r"journal\journal.jsonl");
    let trash = Arc::new(LockingTrash { inner: world.trash.clone(), journal_path, lock: Mutex::new(None) });
    let journal = world.journal();
    let cleaner = Cleaner::new(world.host.clone(), trash.clone(), journal.clone());
    let mut news = Vec::new();
    let report = cleaner.recycle(&[finding], &AtomicBool::new(false), &mut |event| news.push(event));
    drop(trash.lock.lock().unwrap().take());
    assert!(!news.iter().any(|event| matches!(event, Progress::Done { .. })));
    assert_eq!(report.record, None);
    assert_eq!(report.outcomes[0].kept.first().map(|k| k.reason), Some(KeptReason::JournalFailed));
    assert_eq!(journal.unsettled().len(), 1);
}
