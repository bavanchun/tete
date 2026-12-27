//! The power fails between an announcement and its result.

use std::fs;
use std::path::PathBuf;

use tete_core::{Host, Identity, RecordState, TrashError};
use tete_platform::host::SystemHost;

use super::world::{Mood, World};
use crate::{Fate, Settled};

/// Cuts the journal after its last line of this kind, as a power cut would.
fn cut_after(world: &World, event: &str) {
    let path = world.scratch.path().join(r"journal\journal.jsonl");
    let text = fs::read_to_string(&path).unwrap();
    let at = text.rfind(&format!("\"event\":\"{event}\"")).unwrap();
    let end = at + text[at..].find('\n').unwrap() + 1;
    fs::write(&path, &text[..end]).unwrap();
}

fn settle(world: &World) -> Vec<Settled> {
    let trash = world.trash.clone();
    world.cleaner().settle(&|path, id| trash.find(path, id))
}

fn one(path: PathBuf, fate: Fate) -> Vec<Settled> {
    vec![Settled { path, fate }]
}

#[test]
fn interrupted_before_the_move() {
    let world = World::new("cut-before");
    let file = world.file("a.tmp");
    world.trash.set_mood(Mood::Refuses(TrashError::Denied));
    world.run(&[world.finding(&[&file])]);
    cut_after(&world, "intent");
    world.trash.set_mood(Mood::Good);

    assert_eq!(settle(&world), one(file.clone(), Fate::InPlace));
    // Reported once, and never carried on.
    assert_eq!(settle(&world), []);
    assert!(file.exists());
    assert!(world.journal().records().is_empty());
}

#[test]
fn interrupted_after_the_move() {
    let world = World::new("cut-after");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    cut_after(&world, "intent");
    assert!(world.journal().records().is_empty());

    assert_eq!(settle(&world), one(file.clone(), Fate::InTrash));
    assert_eq!(world.journal().records()[0].state, RecordState::Open);
    assert_eq!(world.cleaner().undo(record).unwrap().restored, [file]);
}

#[test]
fn interrupted_and_gone_since() {
    let world = World::new("cut-gone");
    let file = world.file("a.tmp");
    world.run(&[world.finding(&[&file])]);
    cut_after(&world, "intent");
    fs::remove_file(world.scratch.path().join(r"bin\0")).unwrap();
    // Something new at the old place is not our file.
    fs::write(&file, "new").unwrap();
    assert_eq!(settle(&world), one(file, Fate::Gone));
    assert_eq!(settle(&world), []);
}

/// Another drive may answer to the same letter until ours is unlocked.
#[test]
fn a_drive_that_is_not_there_leaves_the_question_open() {
    let world = World::new("cut-drive");
    let file = world.file("a.tmp");
    world.run(&[world.finding(&[&file])]);
    cut_after(&world, "intent");
    fs::rename(world.scratch.path().join(r"bin\0"), world.scratch.path().join("aside")).unwrap();
    let Identity { volume, file: number } = SystemHost.identity(&world.root).unwrap();
    let other = Identity { volume: volume.wrapping_add(1), file: number };
    world.host.set().identity.insert(world.root.clone(), Some(other));
    assert_eq!(settle(&world), one(file.clone(), Fate::Unknown));
    world.host.set().identity.insert(world.root.clone(), None);
    assert_eq!(settle(&world), one(file.clone(), Fate::Unknown));

    world.host.set().identity.clear();
    fs::rename(world.scratch.path().join("aside"), world.scratch.path().join(r"bin\0")).unwrap();
    assert_eq!(settle(&world), one(file, Fate::InTrash));
}

#[test]
fn a_bin_that_cannot_be_read_leaves_the_question_open() {
    let world = World::new("cut-unknown");
    let file = world.file("a.tmp");
    world.run(&[world.finding(&[&file])]);
    cut_after(&world, "intent");
    for _ in 0..2 {
        let settled = world.cleaner().settle(&|_, _| Err(TrashError::Denied));
        assert_eq!(settled, one(file.clone(), Fate::Unknown));
    }
    assert_eq!(settle(&world), one(file, Fate::InTrash));
}

#[test]
fn interrupted_while_undoing() {
    let world = World::new("cut-undo");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    world.cleaner().undo(record).unwrap();
    cut_after(&world, "undo_intent");
    assert_eq!(settle(&world), one(file.clone(), Fate::InPlace));
    assert_eq!(world.journal().records()[0].state, RecordState::Undone);

    // The same, but the item never left the bin.
    world.settle_down();
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    world.trash.set_mood(Mood::Refuses(TrashError::InUse));
    world.cleaner().undo(record).unwrap();
    cut_after(&world, "undo_intent");
    world.trash.set_mood(Mood::Good);
    assert_eq!(settle(&world), one(file.clone(), Fate::InTrash));
    assert_eq!(world.cleaner().undo(record).unwrap().restored, [file]);
}

#[test]
fn interrupted_while_undoing_and_gone_since() {
    let world = World::new("cut-undo-gone");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    world.cleaner().undo(record).unwrap();
    cut_after(&world, "undo_intent");
    fs::remove_file(&file).unwrap();
    // As long as the drive does not answer, it may still be there.
    world.host.set().identity.insert(world.root.clone(), None);
    assert_eq!(settle(&world), one(file.clone(), Fate::Unknown));
    assert_eq!(world.journal().records()[0].state, RecordState::Open);
    world.host.set().identity.clear();
    assert_eq!(settle(&world), one(file, Fate::Gone));
    assert_eq!(world.journal().records()[0].state, RecordState::Final);
}

/// The purge was announced and never began.
#[test]
fn interrupted_before_the_purge() {
    let world = World::new("cut-before-purge");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    world.trash.set_mood(Mood::Refuses(TrashError::InUse));
    world.cleaner().purge(record).unwrap();
    cut_after(&world, "purge_intent");
    world.trash.set_mood(Mood::Good);
    assert_eq!(settle(&world), one(file.clone(), Fate::InTrash));
    assert_eq!(world.cleaner().undo(record).unwrap().restored, [file]);
}

#[test]
fn interrupted_while_purging() {
    let world = World::new("cut-purge");
    let file = world.file("a.tmp");
    let record = world.run(&[world.finding(&[&file])]).record.unwrap();
    world.cleaner().purge(record).unwrap();
    cut_after(&world, "purge_intent");
    assert_eq!(settle(&world), one(file, Fate::Purged));
    let records = world.journal().records();
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(|r| r.state == RecordState::Final));
}

#[test]
fn a_bin_emptied_by_somebody_else_closes_the_record() {
    let world = World::new("emptied-since");
    let file = world.file("a.tmp");
    world.run(&[world.finding(&[&file])]);
    assert_eq!(settle(&world), []);
    assert_eq!(world.journal().records()[0].state, RecordState::Open);
    fs::remove_file(world.scratch.path().join(r"bin\0")).unwrap();
    settle(&world);
    assert_eq!(world.journal().records()[0].state, RecordState::Final);
}

#[test]
fn the_live_steps_of_another_instance_are_left_alone() {
    let world = World::new("cut-second");
    let file = world.file("a.tmp");
    world.run(&[world.finding(&[&file])]);
    cut_after(&world, "intent");
    let first = world.journal();
    assert_eq!(settle(&world), []);
    assert_eq!(first.unsettled().len(), 1);
}
