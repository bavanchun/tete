//! What was changed, written down before and after it happens.

mod line;
mod state;

use std::fmt;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::{Local, SecondsFormat};
use tete_core::{Record, TrashRef};

pub(crate) use line::Event;
use line::{Line, VERSION};
use state::State;
pub(crate) use state::{Item, Stage};

const FILE: &str = "journal.jsonl";
const LOCK: &str = "journal.lock";

#[derive(Debug)]
pub enum JournalError {
    /// Another Tê Tê is running and does the writing.
    ReadOnly,
    /// There is no such record, or it can no longer be changed.
    NoSuchRecord,
    /// The line would not count, so nothing it announces may happen.
    Refused,
    Io(io::Error),
}

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadOnly => f.write_str("the journal belongs to another instance"),
            Self::NoSuchRecord => f.write_str("no such record"),
            Self::Refused => f.write_str("the line does not fit the journal"),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for JournalError {}

/// An append-only file. Nothing in it is ever changed or removed.
///
/// The first instance holds a lock for as long as this value lives. Any other
/// one can read, but every attempt to write is refused, and without writing
/// nothing can be cleaned.
#[derive(Debug)]
pub struct Journal {
    inner: Mutex<Inner>,
    unreadable: usize,
}

#[derive(Debug)]
struct Inner {
    state: State,
    writer: Option<Writer>,
}

#[derive(Debug)]
struct Writer {
    file: File,
    /// The last line has no end, because the power or the disk failed.
    torn: bool,
    /// Unlocks when it is closed.
    _lock: File,
}

impl Journal {
    /// Opens the journal in `folder` and creates both if needed.
    pub fn open(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        // Lock first, or another instance could still be adding lines.
        let lock = lock(&folder.join(LOCK))?;
        let path = folder.join(FILE);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        let (state, unreadable) = replay(&bytes);
        let writer = match lock {
            Some(lock) => Some(Writer {
                file: OpenOptions::new().append(true).create(true).open(&path)?,
                torn: bytes.last().is_some_and(|last| *last != b'\n'),
                _lock: lock,
            }),
            None => None,
        };
        Ok(Self { inner: Mutex::new(Inner { state, writer }), unreadable })
    }

    pub fn is_read_only(&self) -> bool {
        self.lock().writer.is_none()
    }

    /// Lines that were damaged, or written by a newer version. They are kept
    /// in the file and otherwise ignored.
    pub fn unreadable(&self) -> usize {
        self.unreadable
    }

    /// Newest first.
    pub fn records(&self) -> Vec<Record> {
        self.lock().state.records()
    }

    pub fn startup(&self, id: &str, name: &str, enabled: bool) -> Result<u64, JournalError> {
        self.write(Event::Startup { id: id.to_owned(), name: name.to_owned(), enabled })
    }

    pub fn pinned(&self, name: &str, pinned: bool) -> Result<u64, JournalError> {
        self.write(Event::Pinned { name: name.to_owned(), pinned })
    }

    /// For a startup or pinned record that was switched back. What went to
    /// the bin is undone with `Cleaner::undo`.
    pub fn mark_undone(&self, record: u64) -> Result<(), JournalError> {
        self.close(record, Event::Undone { record })
    }

    /// For a startup or pinned record that can no longer be switched back.
    pub fn mark_final(&self, record: u64) -> Result<(), JournalError> {
        self.close(record, Event::Final { record })
    }

    fn close(&self, record: u64, event: Event) -> Result<(), JournalError> {
        // One lock for both, or two callers could close it at the same time.
        let mut inner = self.lock();
        if !inner.state.is_open_switch(record) {
            return Err(JournalError::NoSuchRecord);
        }
        inner.write(|_| event).map(|_| ())
    }

    pub(crate) fn items_of(&self, record: u64) -> Option<Vec<Item>> {
        self.lock().state.items_of(record)
    }

    pub(crate) fn unsettled(&self) -> Vec<Item> {
        self.lock().state.unsettled()
    }

    pub(crate) fn in_trash(&self) -> Vec<(u64, TrashRef)> {
        self.lock().state.in_trash()
    }

    /// Returns only after the line is on the disk. The result is its number.
    pub(crate) fn write(&self, event: Event) -> Result<u64, JournalError> {
        self.write_numbered(|_| event)
    }

    /// For events that need to know the number they will get.
    pub(crate) fn write_numbered(&self, event: impl FnOnce(u64) -> Event) -> Result<u64, JournalError> {
        self.lock().write(event)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // The state only changes after a line is safely written, so a panic
        // elsewhere cannot leave it half done.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Inner {
    fn write(&mut self, event: impl FnOnce(u64) -> Event) -> Result<u64, JournalError> {
        let Self { state, writer } = self;
        let writer = writer.as_mut().ok_or(JournalError::ReadOnly)?;
        let seq = state.next;
        let after = seq.checked_add(1).ok_or(JournalError::Refused)?;
        let line = Line {
            v: VERSION,
            seq,
            at: Local::now().to_rfc3339_opts(SecondsFormat::Millis, false),
            event: event(seq),
        };
        // A line that is refused later, when the log is read again, could not
        // bring anything back.
        if !state.accepts(&line) {
            return Err(JournalError::Refused);
        }
        // Even if writing fails, part of the line may have reached the disk.
        state.next = after;
        writer.append(&line).map_err(JournalError::Io)?;
        state.apply(&line).ok_or(JournalError::Refused)?;
        Ok(seq)
    }
}

impl Writer {
    fn append(&mut self, line: &Line) -> io::Result<()> {
        let mut bytes = Vec::new();
        if self.torn {
            bytes.push(b'\n');
        }
        serde_json::to_writer(&mut bytes, line)?;
        bytes.push(b'\n');
        self.torn = true;
        self.file.write_all(&bytes)?;
        self.file.sync_data()?;
        self.torn = false;
        Ok(())
    }
}

/// `None` if another instance has it.
fn lock(path: &Path) -> io::Result<Option<File>> {
    let file = OpenOptions::new().write(true).create(true).truncate(false).open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Reads every line that can be read and counts the others.
fn replay(bytes: &[u8]) -> (State, usize) {
    let mut state = State::default();
    let mut unreadable = 0;
    for line in bytes.split(|byte| *byte == b'\n') {
        if line.trim_ascii().is_empty() {
            continue;
        }
        let value: Option<serde_json::Value> = serde_json::from_slice(line).ok();
        // Numbers from lines of a newer version are taken as well.
        let seq = value.as_ref().and_then(|value| value.get("seq")?.as_u64()).unwrap_or(state.next);
        state.next = state.next.max(seq.saturating_add(1));
        let known = value
            .and_then(|value| serde_json::from_value::<Line>(value).ok())
            .filter(|line| line.v == VERSION)
            .and_then(|line| state.apply(&line));
        if known.is_none() {
            unreadable += 1;
        }
    }
    (state, unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{LAST_NUMBER, Scratch};
    use tete_core::{Identity, RecordKind, RecordState};

    fn intent(record: u64) -> Event {
        Event::Intent {
            record,
            rule: "test".into(),
            finding: "f".into(),
            path: "C:\\Đồ án\\a".into(),
            identity: Identity { volume: 7, file: u128::MAX }.into(),
            bytes: 10,
            files: 1,
            is_dir: Some(false),
        }
    }

    fn text(scratch: &Scratch) -> String {
        fs::read_to_string(scratch.path().join(FILE)).unwrap()
    }

    #[test]
    fn records_survive_a_restart_newest_first() {
        let scratch = Scratch::new("journal-restart");
        let (first, second);
        {
            let journal = Journal::open(scratch.path()).unwrap();
            first = journal.startup("id", "Tên", false).unwrap();
            second = journal.pinned("App", true).unwrap();
            journal.mark_undone(first).unwrap();
            assert!(journal.mark_undone(first).is_err());
            assert!(journal.mark_final(99).is_err());
        }
        let journal = Journal::open(scratch.path()).unwrap();
        let records = journal.records();
        assert_eq!(records.len(), 2);
        assert_eq!((records[0].id, records[1].id), (second, first));
        assert_eq!(records[0].state, RecordState::Open);
        assert_eq!(records[1].state, RecordState::Undone);
        assert_eq!(
            records[1].kind,
            RecordKind::Startup { id: "id".into(), name: "Tên".into(), enabled: false }
        );
        assert_eq!(journal.unreadable(), 0);
    }

    #[test]
    fn a_torn_last_line_costs_only_that_line() {
        let scratch = Scratch::new("journal-torn");
        Journal::open(scratch.path()).unwrap().pinned("one", true).unwrap();
        let whole = text(&scratch);
        let path = scratch.path().join(FILE);
        // Cut in the middle of a character as well.
        let torn = [whole.as_bytes(), &"{\"v\":1,\"seq\":1,\"at\":\"ế".as_bytes()[..20]].concat();
        fs::write(&path, &torn).unwrap();

        let journal = Journal::open(scratch.path()).unwrap();
        assert_eq!((journal.records().len(), journal.unreadable()), (1, 1));
        journal.pinned("two", true).unwrap();
        drop(journal);

        assert!(fs::read(&path).unwrap().starts_with(&torn));
        let journal = Journal::open(scratch.path()).unwrap();
        assert_eq!((journal.records().len(), journal.unreadable()), (2, 1));
    }

    #[test]
    fn unknown_lines_are_kept_and_their_numbers_are_not_reused() {
        let scratch = Scratch::new("journal-unknown");
        let newer = "{\"v\":2,\"seq\":41,\"at\":\"x\",\"event\":\"dance\"}\nnot json\n\n";
        fs::write(scratch.path().join(FILE), newer).unwrap();
        let journal = Journal::open(scratch.path()).unwrap();
        assert_eq!(journal.unreadable(), 2);
        assert!(journal.pinned("a", true).unwrap() > 41);
        assert!(text(&scratch).starts_with(newer));
    }

    #[test]
    fn a_line_that_would_count_for_nothing_is_not_written() {
        let scratch = Scratch::new("journal-refused");
        let journal = Journal::open(scratch.path()).unwrap();
        let switch = journal.pinned("a", true).unwrap();
        let before = text(&scratch);
        // Nothing was announced that could have arrived.
        assert!(journal.write(trashed(switch)).is_err());
        assert!(journal.write(Event::Restored { item: 7 }).is_err());
        assert_eq!(text(&scratch), before);
        assert!(journal.pinned("b", true).is_ok());
        drop(journal);

        fs::write(scratch.path().join(FILE), LAST_NUMBER).unwrap();
        let journal = Journal::open(scratch.path()).unwrap();
        assert_eq!((journal.records().len(), journal.unreadable()), (1, 0));
        assert!(journal.write_numbered(intent).is_err());
        assert!(journal.unsettled().is_empty());
        assert_eq!(text(&scratch), LAST_NUMBER);
    }

    #[test]
    fn a_second_instance_can_only_read() {
        let scratch = Scratch::new("journal-second");
        let first = Journal::open(scratch.path()).unwrap();
        first.pinned("a", true).unwrap();
        let second = Journal::open(scratch.path()).unwrap();
        assert!(!first.is_read_only());
        assert!(second.is_read_only());
        assert_eq!(second.records().len(), 1);
        assert!(matches!(second.pinned("b", true), Err(JournalError::ReadOnly)));
        drop((first, second));
        assert!(!Journal::open(scratch.path()).unwrap().is_read_only());
    }

    #[test]
    fn an_item_goes_through_its_stages() {
        let scratch = Scratch::new("journal-stages");
        let journal = Journal::open(scratch.path()).unwrap();
        let record = journal.write_numbered(intent).unwrap();
        assert_eq!(journal.unsettled().len(), 1);
        // Announced is not moved.
        assert!(journal.records().is_empty());

        let state = || journal.records()[0].state;
        let trash_ref = "ref".to_owned();
        let item = record;
        journal.write(Event::Trashed { item, trash_ref }).unwrap();
        assert!(journal.unsettled().is_empty());
        assert_eq!(state(), RecordState::Open);
        journal.write(Event::UndoIntent { item }).unwrap();
        assert_eq!((journal.unsettled().len(), state()), (1, RecordState::Open));
        journal.write(Event::Restored { item }).unwrap();
        assert_eq!(state(), RecordState::Undone);
        journal.write(Event::Gone { item }).unwrap();
        assert_eq!(state(), RecordState::Final);
    }

    /// What the lines add up to, each with its number.
    fn replayed(events: Vec<(u64, Event)>) -> (State, usize) {
        let at = "2026-12-26T10:00:00+07:00";
        let lines = events.into_iter().map(|(seq, event)| {
            let line = Line { v: VERSION, seq, at: at.into(), event };
            serde_json::to_string(&line).unwrap() + "\n"
        });
        replay(lines.collect::<String>().as_bytes())
    }

    fn trashed(item: u64) -> Event {
        Event::Trashed { item, trash_ref: "ref".into() }
    }

    #[test]
    fn what_is_finished_does_not_come_back() {
        let item = 0;
        let finished: [Vec<Event>; 5] = [
            vec![Event::Kept { item, reason: "in_use".into() }],
            vec![Event::Gone { item }],
            vec![trashed(item), Event::UndoIntent { item }, Event::Restored { item }],
            vec![trashed(item), Event::PurgeIntent { record: 2, item }, Event::Purged { item }],
            vec![trashed(item), Event::Gone { item }],
        ];
        let too_late: [fn() -> Event; 6] = [
            || trashed(0),
            || Event::UndoIntent { item: 0 },
            || Event::Restored { item: 0 },
            || Event::PurgeIntent { record: 9, item: 0 },
            || Event::Purged { item: 0 },
            || Event::StillTrashed { item: 0 },
        ];
        for steps in finished {
            let mut lines = vec![intent(0)];
            lines.extend(steps);
            let lines: Vec<_> = (0..).zip(lines).collect();
            let (before, unreadable) = replayed(lines.clone());
            assert_eq!(unreadable, 0, "{lines:?}");
            for late in too_late {
                let mut lines = lines.clone();
                lines.push((9, late()));
                let (after, unreadable) = replayed(lines.clone());
                assert_eq!(unreadable, 1, "{lines:?}");
                assert_eq!(after.records(), before.records(), "{lines:?}");
                assert!(after.in_trash().is_empty() && after.unsettled().is_empty(), "{lines:?}");
            }
        }
    }

    #[test]
    fn a_step_without_its_announcement_still_counts() {
        // The line in between was damaged.
        let (state, unreadable) =
            replayed(vec![(0, intent(0)), (1, trashed(0)), (3, Event::Restored { item: 0 })]);
        assert_eq!((state.records()[0].state, unreadable), (RecordState::Undone, 0));
        // So was the line that opened the record.
        let (state, unreadable) = replayed(vec![(5, intent(4)), (6, trashed(5))]);
        assert_eq!((state.records()[0].id, unreadable), (4, 0));
        assert_eq!(state.in_trash().len(), 1);
    }

    #[test]
    fn a_number_is_used_once_and_for_one_kind() {
        let pinned = || Event::Pinned { name: "App".into(), pinned: true };
        let start = vec![(0, intent(0)), (1, trashed(0)), (2, pinned())];
        let (before, _) = replayed(start.clone());
        for extra in [
            // Numbers that are taken.
            (0, intent(0)),
            (0, pinned()),
            (2, intent(0)),
            // An item for a record that is not a run, or that comes later.
            (3, intent(2)),
            (3, intent(4)),
            // A purge that calls itself by the number of something else.
            (3, Event::PurgeIntent { record: 0, item: 0 }),
            (3, Event::PurgeIntent { record: 2, item: 0 }),
        ] {
            let mut lines = start.clone();
            lines.push(extra);
            let (after, unreadable) = replayed(lines.clone());
            assert_eq!(unreadable, 1, "{lines:?}");
            assert_eq!(after.records(), before.records(), "{lines:?}");
            assert_eq!(after.in_trash(), before.in_trash(), "{lines:?}");
            assert!(after.unsettled().is_empty(), "{lines:?}");
        }
    }

    #[test]
    fn a_switch_is_closed_once() {
        let scratch = Scratch::new("journal-close");
        let journal = Journal::open(scratch.path()).unwrap();
        for _ in 0..10 {
            let record = journal.pinned("App", true).unwrap();
            let start = std::sync::Barrier::new(8);
            let closed = std::thread::scope(|scope| {
                let close = || {
                    start.wait();
                    journal.mark_undone(record).is_ok()
                };
                let threads: Vec<_> = (0..8).map(|_| scope.spawn(close)).collect();
                threads.into_iter().filter_map(|thread| thread.join().ok()).filter(|closed| *closed).count()
            });
            assert_eq!(closed, 1);
        }
        let undone = replayed(vec![
            (0, Event::Pinned { name: "App".into(), pinned: true }),
            (1, Event::Undone { record: 0 }),
            (2, Event::Final { record: 0 }),
        ]);
        assert_eq!((undone.0.records()[0].state, undone.1), (RecordState::Undone, 1));
    }

    #[test]
    fn a_result_for_an_unknown_item_changes_nothing() {
        let (state, unreadable) = replay(
            br#"{"v":1,"seq":0,"at":"2026-12-26T10:00:00+07:00","event":"trashed","item":5,"trash_ref":"x"}"#,
        );
        assert_eq!((state.records().len(), unreadable), (0, 1));
    }
}
