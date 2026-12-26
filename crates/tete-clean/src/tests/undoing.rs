//! The way back, and the way out for good.

use std::fs;

use tete_core::{RecordKind, RecordState, TrashError};

use super::world::{Mood, World, junction};
use crate::{KeptReason, UndoError};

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
