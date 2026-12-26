//! The invented PC seen from the interface: commands in, messages out.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use chrono::Local;
use tete_app::{Cmd, Msg};
use tete_core::{Area, DrawingKind, Finding, Phrase, Record, RecordKind, RecordState};

use crate::Demo;
use crate::data::{findings, replies, startup};
use crate::pace::Pace;

/// Long enough for a busy machine. A passing test never waits this long.
const PATIENCE: Duration = Duration::from_secs(10);

struct Trial {
    demo: Demo,
    inbox: Receiver<Msg>,
    /// The journal as it was at the start.
    journal: Vec<Record>,
}

impl Trial {
    fn new() -> Self {
        Self::paced(Pace::INSTANT)
    }

    fn paced(pace: Pace) -> Self {
        let (out, inbox) = mpsc::channel();
        let demo = Demo::paced(out, pace);
        let mut trial = Self { demo, inbox, journal: Vec::new() };
        assert!(matches!(trial.next(), Msg::Machine(_)));
        trial.journal = journal(trial.next());
        trial
    }

    /// The next message that is not about vital signs.
    fn next(&self) -> Msg {
        loop {
            match self.inbox.recv_timeout(PATIENCE).expect("a message") {
                Msg::Vitals(_) => {}
                message => return message,
            }
        }
    }

    fn run(&mut self, cmd: Cmd) {
        self.demo.run(cmd);
    }

    /// Runs a command and takes the next message as its answer.
    fn ask(&mut self, cmd: Cmd) -> Msg {
        self.run(cmd);
        self.next()
    }

    /// Everything up to and including the first message that `last` accepts.
    fn until(&self, last: impl Fn(&Msg) -> bool) -> Vec<Msg> {
        let mut messages = Vec::new();
        loop {
            messages.push(self.next());
            if messages.last().is_some_and(&last) {
                return messages;
            }
        }
    }

    /// A whole scan from the start.
    fn scan(&mut self) -> Vec<Finding> {
        self.run(Cmd::Scan { from: 0 });
        found(&self.until(scan_over))
    }

    /// Free space on both drives together, from a fresh reading.
    fn free(&self) -> u64 {
        // One reading may have been on its way already.
        self.inbox.try_iter().for_each(drop);
        let mut readings = self.inbox.iter().filter_map(|message| match message {
            Msg::Vitals(vitals) => Some(vitals.drives.iter().map(|drive| drive.free).sum()),
            _ => None,
        });
        readings.nth(1).expect("vital signs")
    }
}

fn scan_over(message: &Msg) -> bool {
    matches!(message, Msg::ScanFinished { .. })
}

fn clean_over(message: &Msg) -> bool {
    matches!(message, Msg::CleanFinished { .. })
}

fn found(messages: &[Msg]) -> Vec<Finding> {
    let finding = |message: &Msg| match message {
        Msg::Found(finding) => Some(Finding::clone(finding)),
        _ => None,
    };
    messages.iter().filter_map(finding).collect()
}

fn entered(messages: &[Msg]) -> Vec<Area> {
    let area = |message: &Msg| match message {
        Msg::ScanEntered(area) => Some(*area),
        _ => None,
    };
    messages.iter().filter_map(area).collect()
}

fn ids(findings: &[Finding]) -> Vec<&str> {
    findings.iter().map(|finding| finding.id.as_str()).collect()
}

fn journal(message: Msg) -> Vec<Record> {
    match message {
        Msg::Journal(records) => records,
        other => panic!("expected the journal, got {other:?}"),
    }
}

fn failure(message: Msg) -> Phrase {
    match message {
        Msg::Failed(why) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// How a run of cleaning ended.
struct Cleaned {
    moved: Vec<String>,
    kept: Vec<(String, Phrase)>,
    bytes: u64,
    record: Option<u64>,
    progress: Vec<u64>,
}

fn cleaned(messages: Vec<Msg>) -> Cleaned {
    let progress = messages.iter().filter_map(|message| match message {
        Msg::CleanProgress(bytes) => Some(*bytes),
        _ => None,
    });
    let progress = progress.collect();
    match messages.into_iter().last() {
        Some(Msg::CleanFinished { moved, kept, bytes, record }) => {
            Cleaned { moved, kept, bytes, record, progress }
        }
        other => panic!("expected the end of a clean, got {other:?}"),
    }
}

/// Scans, cleans everything that can be selected, and returns the outcome with
/// the journal that followed.
fn clean_all(trial: &mut Trial) -> (Vec<Finding>, Cleaned, Vec<Record>) {
    let wanted: Vec<Finding> = trial.scan().into_iter().filter(Finding::selectable).collect();
    trial.run(Cmd::Clean(wanted.clone()));
    let outcome = cleaned(trial.until(clean_over));
    let records = journal(trial.next());
    (wanted, outcome, records)
}

#[test]
fn it_starts_with_a_journal_and_vital_signs() {
    let (out, inbox) = mpsc::channel();
    let _demo = Demo::paced(out, Pace::INSTANT);
    let mut messages = inbox.iter();
    assert!(matches!(messages.next(), Some(Msg::Machine(_))));
    let records = journal(messages.next().expect("the journal"));
    assert_eq!(records.iter().map(|record| record.id).collect::<Vec<_>>(), [5, 4, 3, 2, 1]);
    assert!(records.iter().all(|record| record.at < Local::now()));
    let Some(Msg::Vitals(vitals)) = messages.next() else {
        panic!("expected vital signs");
    };
    assert_eq!((vitals.drives.len(), vitals.top.len()), (2, 5));
}

#[test]
fn every_phrase_has_both_languages() {
    let mut phrases = vec![
        replies::IN_USE,
        replies::NOT_THERE,
        replies::LEFT_ALONE,
        replies::OPENS_NO_FILE,
        replies::SHOWS_NO_FOLDER,
        replies::OPENS_NO_SETTINGS,
        replies::WHOLE_PC,
        replies::NOT_UNDOABLE,
        replies::NOT_IN_BIN,
    ];
    for case in findings::all(Local::now()) {
        let finding = case.finding;
        phrases.extend(finding.evidence.into_iter().map(|evidence| evidence.text));
        phrases.extend([finding.name, finding.reason, finding.about, finding.outcome]);
    }
    for entry in startup::all() {
        phrases.extend(entry.about.into_iter().chain(entry.without));
    }
    // Names of programs are the same in every language.
    let names = ["Red Dead Redemption 2", "SketchUp 2027"];
    for phrase in phrases {
        let Phrase { vi, en } = &phrase;
        assert!(!vi.trim().is_empty() && !en.trim().is_empty(), "{phrase:?}");
        assert!(vi != en || names.contains(&&**en), "not translated: {en}");
        for text in [vi, en] {
            assert!(!text.contains(['!', '\u{2014}']), "{text}");
        }
    }
}

#[test]
fn a_scan_goes_through_every_area_in_order() {
    let mut trial = Trial::new();
    trial.run(Cmd::Scan { from: 0 });
    let messages = trial.until(scan_over);
    assert_eq!(entered(&messages), Area::ALL);
    assert_eq!(found(&messages).len(), findings::all(Local::now()).len());
    let mut current = None;
    for message in &messages {
        match message {
            Msg::ScanEntered(area) => current = Some(*area),
            Msg::Found(finding) => assert_eq!(Some(finding.area), current),
            _ => {}
        }
    }
    assert!(matches!(
        messages.last(),
        Some(Msg::ScanFinished { areas_done: 14, skipped: 2, stopped: false, .. })
    ));
}

#[test]
fn a_stopped_scan_says_how_far_it_came_and_goes_on_from_there() {
    let mut trial = Trial::paced(Pace { scan: Duration::from_secs(3), ..Pace::INSTANT });
    trial.run(Cmd::Scan { from: 0 });
    trial.until(|message| matches!(message, Msg::ScanEntered(Area::Browsers)));
    let end = trial.ask(Cmd::StopScan);
    assert!(matches!(end, Msg::ScanFinished { areas_done: 2, skipped: 1, stopped: true, .. }), "{end:?}");

    trial.demo.pace = Pace::INSTANT;
    trial.run(Cmd::Scan { from: 2 });
    let rest = trial.until(scan_over);
    assert_eq!(entered(&rest), Area::ALL[2..]);
    assert!(matches!(
        rest.last(),
        Some(Msg::ScanFinished { areas_done: 14, skipped: 1, stopped: false, .. })
    ));
}

#[test]
fn cleaning_moves_what_it_may_and_writes_it_down() {
    let mut trial = Trial::new();
    let (wanted, outcome, records) = clean_all(&mut trial);

    assert_eq!(outcome.kept, [("temp".to_owned(), replies::IN_USE)]);
    assert_eq!(outcome.moved.len(), wanted.len() - 1);
    let moved: Vec<&Finding> = wanted.iter().filter(|f| outcome.moved.contains(&f.id)).collect();
    assert_eq!(outcome.bytes, moved.iter().map(|finding| finding.bytes).sum::<u64>());
    assert!(outcome.progress.is_sorted());
    assert_eq!(outcome.progress.last(), Some(&outcome.bytes));

    assert_eq!(outcome.record, Some(6));
    assert_eq!(records.len(), trial.journal.len() + 1);
    let RecordKind::Recycled { items, bytes, moved: entries } = &records[0].kind else {
        panic!("expected what was recycled, got {:?}", records[0].kind);
    };
    assert_eq!((*items as usize, *bytes), (moved.len(), outcome.bytes));
    assert_eq!(entries.len(), moved.iter().map(|finding| finding.targets.len()).sum::<usize>());

    let left = trial.scan();
    assert!(ids(&left).iter().all(|id| !outcome.moved.iter().any(|gone| gone == id)));
    assert!(ids(&left).contains(&"temp"));
}

#[test]
fn undoing_a_clean_brings_everything_back() {
    let mut trial = Trial::new();
    let before = trial.scan();
    let (_, outcome, _) = clean_all(&mut trial);
    let record = outcome.record.expect("a record");

    let answer = trial.ask(Cmd::Undo(record));
    let count = outcome.moved.len() as u32;
    assert!(matches!(answer, Msg::Undone { restored, lost: 0, .. } if restored == count), "{answer:?}");
    assert_eq!(journal(trial.next())[0].state, RecordState::Undone);
    assert_eq!(ids(&trial.scan()), ids(&before));
    assert_eq!(failure(trial.ask(Cmd::Undo(record))), replies::NOT_UNDOABLE);
    assert_eq!(failure(trial.ask(Cmd::Purge(record))), replies::NOT_IN_BIN);
}

#[test]
fn purging_frees_the_space_for_good() {
    let mut trial = Trial::paced(Pace { vitals: Duration::from_millis(2), ..Pace::INSTANT });
    let free = trial.free();
    let (_, outcome, _) = clean_all(&mut trial);
    let record = outcome.record.expect("a record");
    assert_eq!(trial.free(), free, "the Recycle Bin still takes its space");

    let answer = trial.ask(Cmd::Purge(record));
    assert!(matches!(answer, Msg::Purged { bytes, failed: 0, .. } if bytes == outcome.bytes), "{answer:?}");
    let records = journal(trial.next());
    assert!(matches!(records[0].kind, RecordKind::Purged { .. }));
    assert!(records[..2].iter().all(|record| record.state == RecordState::Final));
    assert_eq!(trial.free(), free + outcome.bytes);

    assert_eq!(failure(trial.ask(Cmd::Undo(record))), replies::NOT_UNDOABLE);
    assert_eq!(failure(trial.ask(Cmd::Purge(record))), replies::NOT_IN_BIN);
    assert!(!ids(&trial.scan()).contains(&outcome.moved[0].as_str()));
}

#[test]
fn a_stopped_clean_finishes_the_item_in_hand() {
    let pace =
        Pace { clean: Duration::from_millis(600), clean_step: Duration::from_millis(10), ..Pace::INSTANT };
    let mut trial = Trial::paced(pace);
    let mut wanted: Vec<Finding> = trial.scan().into_iter().filter(Finding::selectable).collect();
    // The largest first, so that there is time to stop while it moves.
    wanted.sort_by_key(|finding| std::cmp::Reverse(finding.bytes));
    wanted.truncate(3);

    trial.run(Cmd::Clean(wanted.clone()));
    trial.until(|message| matches!(message, Msg::CleanProgress(_)));
    trial.run(Cmd::StopClean);
    let outcome = cleaned(trial.until(clean_over));
    assert_eq!(outcome.moved, [wanted[0].id.clone()]);
    assert_eq!((outcome.bytes, outcome.kept.len()), (wanted[0].bytes, 0));
    assert!(outcome.record.is_some());
}

#[test]
fn a_clean_that_moves_nothing_leaves_no_record() {
    let mut trial = Trial::new();
    let temp: Vec<Finding> = trial.scan().into_iter().filter(|finding| finding.id == "temp").collect();
    trial.run(Cmd::Clean(temp));
    let outcome = cleaned(trial.until(clean_over));
    assert_eq!((outcome.moved.len(), outcome.bytes, outcome.record), (0, 0, None));
    // No journal follows: the next answer is the one to the next question.
    assert!(matches!(trial.ask(Cmd::LoadStartup), Msg::Startup(_)));
}

#[test]
fn startup_entries_are_switched_and_switched_back() {
    let mut trial = Trial::new();
    let enabled = |message: Msg| match message {
        Msg::Startup(list) => list.iter().any(|entry| entry.id == "zalo" && entry.enabled),
        other => panic!("expected the startup list, got {other:?}"),
    };
    let switch = |id: &str, enabled| Cmd::SetStartup { id: id.to_owned(), name: id.to_owned(), enabled };

    assert!(enabled(trial.ask(Cmd::LoadStartup)));
    assert!(!enabled(trial.ask(switch("zalo", false))));
    let records = journal(trial.next());
    assert!(matches!(&records[0].kind, RecordKind::Startup { id, enabled: false, .. } if id == "zalo"));

    assert!(enabled(trial.ask(Cmd::Undo(records[0].id))));
    assert!(matches!(trial.next(), Msg::Undone { restored: 1, .. }));
    assert_eq!(journal(trial.next())[0].state, RecordState::Undone);

    assert_eq!(failure(trial.ask(switch("windows-security", true))), replies::WHOLE_PC);
    assert_eq!(failure(trial.ask(switch("nothing", true))), replies::NOT_THERE);
}

#[test]
fn a_pin_is_written_down_and_can_be_undone() {
    let mut trial = Trial::new();
    let records = journal(trial.ask(Cmd::LogPin { name: "Zalo".to_owned(), pinned: true }));
    assert!(matches!(&records[0].kind, RecordKind::Pinned { name, pinned: true } if name == "Zalo"));
    assert!(matches!(trial.ask(Cmd::Undo(records[0].id)), Msg::Undone { restored: 1, .. }));
    assert_eq!(journal(trial.next())[0].state, RecordState::Undone);
}

#[test]
fn drawings_come_in_three_batches_and_each_has_a_preview_of_its_own() {
    let mut trial = Trial::new();
    trial.run(Cmd::FindDrawings);
    let messages = trial.until(|message| matches!(message, Msg::DrawingsFinished));
    assert_eq!(messages.len(), 4);
    let drawings: Vec<_> = messages
        .into_iter()
        .filter_map(|message| match message {
            Msg::Drawings(batch) => Some(batch),
            _ => None,
        })
        .flatten()
        .collect();

    let mut sketches = Vec::new();
    for drawing in &drawings {
        let ask = Cmd::Preview { path: drawing.path.clone(), kind: drawing.kind, width: 160, height: 90 };
        let Msg::Preview { path, sketch: Some(sketch) } = trial.ask(ask) else {
            panic!("expected a preview of {}", drawing.name);
        };
        assert_eq!(path, drawing.path);
        assert_eq!((sketch.width, sketch.height, sketch.ink.len()), (160, 90, 160 * 90));
        assert!(sketch.ink.iter().any(|&ink| ink > 0));
        assert!(!sketches.contains(&sketch), "{} repeats another", drawing.name);
        sketches.push(sketch);
    }

    let stranger = Cmd::Preview { path: "nowhere".into(), kind: DrawingKind::Revit, width: 8, height: 8 };
    assert!(matches!(trial.ask(stranger), Msg::Preview { sketch: None, .. }));
}

#[test]
fn nothing_real_is_opened_saved_or_closed() {
    let mut trial = Trial::new();
    let file = || r"C:\Users\an\Downloads".into();
    assert_eq!(failure(trial.ask(Cmd::Open(file()))), replies::OPENS_NO_FILE);
    assert_eq!(failure(trial.ask(Cmd::Reveal(file()))), replies::SHOWS_NO_FOLDER);
    let settings = Cmd::OpenUri("ms-settings:appsfeatures");
    assert_eq!(failure(trial.ask(settings)), replies::OPENS_NO_SETTINGS);
    trial.run(Cmd::Save(Default::default()));
    trial.run(Cmd::Quit);
    assert!(matches!(trial.ask(Cmd::LoadStartup), Msg::Startup(_)));
}

#[test]
fn it_carries_on_when_nobody_listens() {
    let Trial { mut demo, inbox, .. } = Trial::new();
    drop(inbox);
    demo.run(Cmd::Scan { from: 0 });
    demo.run(Cmd::Clean(Vec::new()));
    demo.run(Cmd::FindDrawings);
    demo.run(Cmd::LoadStartup);
    demo.run(Cmd::StopScan);
    demo.run(Cmd::StopClean);
}
