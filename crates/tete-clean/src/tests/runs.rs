//! Whole runs: order, progress, room, stopping, and bins that misbehave.

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use tete_core::{RecordKind, RecordState, TrashError};

use super::world::{Mood, OWNER, World, process};
use crate::{KeptReason, Progress};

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
    for mood in [Mood::Pretends, Mood::Panics, Mood::Forgets] {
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
