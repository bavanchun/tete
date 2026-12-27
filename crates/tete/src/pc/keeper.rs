//! Everything that changes the PC, one job after the other.

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};

use tete_app::{Msg, Settings};
use tete_clean::{Cleaner, Fate, Journal, JournalError, KeptReason, Progress, Purged, Report, UndoError};
use tete_core::{Finding, Host, Identity, Phrase, RecordKind, RecordState, StartupApp, TrashError, TrashRef};
use tete_platform::startup::{self, StartupError, Switched};
use tete_platform::trash::SystemTrash;

use super::{Outbox, words};
use crate::config::Config;

pub enum Job {
    Clean(Vec<Finding>),
    Undo(u64),
    Purge(u64),
    LoadStartup,
    SetStartup { id: String, name: String, enabled: bool },
    LogPin { name: String, pinned: bool },
    Save(Settings),
}

/// The programs that start with the PC. A test stands in its own.
trait Startups: Send {
    fn list(&self) -> Vec<StartupApp>;
    fn set(&self, id: &str, enabled: bool) -> Result<Switched, StartupError>;
}

struct SystemStartups;

impl Startups for SystemStartups {
    fn list(&self) -> Vec<StartupApp> {
        startup::list()
    }

    fn set(&self, id: &str, enabled: bool) -> Result<Switched, StartupError> {
        startup::set(id, enabled)
    }
}

/// Takes jobs and does them on a thread of its own.
pub struct Keeper {
    jobs: Option<Sender<(Job, Arc<AtomicBool>)>>,
    /// Stops the cleaning jobs that were asked for so far.
    stop: Arc<AtomicBool>,
    /// Set on exit so queued jobs are skipped instead of running afterwards.
    quit: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Keeper {
    /// Fails if the journal cannot be opened: without it nothing may change.
    pub fn new(host: Arc<dyn Host>, out: Outbox, config: Config) -> io::Result<Self> {
        let journal = Arc::new(Journal::open(config.dir())?);
        let cleaner = Cleaner::new(host, Arc::new(SystemTrash), journal.clone());
        let desk = Desk { cleaner, journal, out, config, startups: Box::new(SystemStartups) };
        let (jobs, queue) = channel::<(Job, Arc<AtomicBool>)>();
        let quit = Arc::new(AtomicBool::new(false));
        let worker_quit = quit.clone();
        let worker = thread::spawn(move || {
            desk.settle(&|original, identity| SystemTrash.find(original, identity));
            run_queue(&desk, queue, &worker_quit);
        });
        Ok(Self { jobs: Some(jobs), stop: Arc::default(), quit, worker: Some(worker) })
    }

    pub fn add(&mut self, job: Job) {
        // A new run is not stopped by what was said about an earlier one.
        if matches!(job, Job::Clean(_)) && self.stop.load(Ordering::Relaxed) {
            self.stop = Arc::default();
        }
        if let Some(jobs) = &self.jobs {
            // Fails only if the worker is gone, and then nothing can change.
            let _ = jobs.send((job, self.stop.clone()));
        }
    }

    pub fn stop_cleaning(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Stops cleaning after the item in hand, skips queued jobs and waits.
    pub fn finish(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
        self.stop_cleaning();
        self.jobs = None;
        if let Some(worker) = self.worker.take() {
            // A worker that has crashed has nothing left to finish.
            let _ = worker.join();
        }
    }
}

fn run_queue(desk: &Desk, queue: Receiver<(Job, Arc<AtomicBool>)>, quit: &AtomicBool) {
    for (job, stop) in queue {
        if quit.load(Ordering::Relaxed) {
            break;
        }
        desk.carry_out(job, &stop);
    }
}

struct Desk {
    cleaner: Cleaner,
    journal: Arc<Journal>,
    out: Outbox,
    config: Config,
    startups: Box<dyn Startups>,
}

type Find<'a> = dyn Fn(&Path, Identity) -> Result<Option<TrashRef>, TrashError> + 'a;

impl Desk {
    /// Looks into what an interrupted run left behind, then shows the journal.
    fn settle(&self, find: &Find<'_>) {
        let settled = self.cleaner.settle(find);
        self.show_journal();
        // Said first, so that the warning about lost files stays on the screen.
        if self.journal.unreadable() > 0 {
            self.out.sorry(
                "Có vài dòng lịch sử không đọc được, nên lịch sử có thể thiếu việc.",
                "Some lines of the log could not be read, so it may be missing things.",
            );
        }
        if settled.iter().any(|one| matches!(one.fate, Fate::Gone | Fate::Unknown)) {
            self.out.sorry(
                "Lần dọn trước bị ngắt giữa chừng và có tệp chưa rõ đang ở đâu. Hãy xem Thùng rác.",
                "The last cleaning was cut short and some files are unaccounted for. Check the Recycle Bin.",
            );
        }
    }

    fn carry_out(&self, job: Job, stop: &AtomicBool) {
        match job {
            Job::Clean(findings) => self.clean(&findings, stop),
            Job::Undo(record) => self.undo(record),
            Job::Purge(record) => self.purge(record),
            Job::LoadStartup => self.show_startup(),
            Job::SetStartup { id, name, enabled } => self.set_startup(&id, &name, enabled),
            Job::LogPin { name, pinned } => self.log_pin(&name, pinned),
            Job::Save(settings) => self.save(&settings),
        }
    }

    fn clean(&self, findings: &[Finding], stop: &AtomicBool) {
        let mut moved = vec![0; findings.len()];
        let report = self.cleaner.recycle(findings, stop, &mut |progress| {
            if let Progress::Moved { finding, bytes } = progress {
                if let Some(of_finding) = moved.get_mut(finding) {
                    *of_finding = bytes;
                }
                self.out.send(Msg::CleanProgress(moved.iter().sum()));
            }
        });
        let recorded = report.record.is_some();
        if recorded {
            self.show_journal();
        }
        self.out.send(finished(report));
    }

    fn undo(&self, record: u64) {
        let open =
            self.journal.records().into_iter().find(|r| r.id == record && r.state == RecordState::Open);
        match open.map(|r| r.kind) {
            Some(RecordKind::Startup { id, enabled, .. }) => self.switch_back(record, &id, enabled),
            Some(RecordKind::Pinned { .. }) => self.close_switch(record),
            Some(RecordKind::Recycled { .. }) => self.restore(record),
            Some(RecordKind::Purged { .. }) | None => {
                self.out.sorry("Việc này không hoàn tác được nữa.", "This can no longer be undone.");
            }
        }
        self.show_journal();
    }

    fn switch_back(&self, record: u64, id: &str, enabled: bool) {
        if !self.may_write() {
            return;
        }
        if let Err(error) = self.startups.set(id, !enabled) {
            self.out.send(Msg::Failed(not_switched(&error)));
            return;
        }
        self.show_startup();
        self.close_switch(record);
    }

    fn close_switch(&self, record: u64) {
        match self.journal.mark_undone(record) {
            Ok(()) => {
                self.out.send(Msg::Undone { record, restored: 1, lost: 0 });
            }
            Err(error) => {
                self.out.send(Msg::Failed(not_written(&error)));
            }
        }
    }

    fn restore(&self, record: u64) {
        let undone = match self.cleaner.undo(record) {
            Ok(undone) => undone,
            Err(error) => {
                self.out.send(Msg::Failed(not_undone(&error)));
                return;
            }
        };
        let gone = |reason: tete_clean::KeptReason| reason == tete_clean::KeptReason::NotInTrash;
        let restored = u32::try_from(undone.restored.len()).unwrap_or(u32::MAX);
        let lost = undone.kept.iter().filter(|kept| gone(kept.reason)).count();
        let lost = u32::try_from(lost).unwrap_or(u32::MAX);
        if restored > 0 || lost > 0 {
            self.out.send(Msg::Undone { record, restored, lost });
        }
        // What is still in the bin needs a word of its own.
        if let Some(kept) = undone.kept.iter().find(|kept| !gone(kept.reason)) {
            self.out.send(Msg::Failed(words::kept(kept.reason)));
        }
    }

    fn purge(&self, record: u64) {
        match self.cleaner.purge(record) {
            Ok(purged) => {
                for message in purged_messages(record, purged) {
                    self.out.send(message);
                }
            }
            Err(error) => {
                self.out.send(Msg::Failed(not_undone(&error)));
            }
        }
        self.show_journal();
    }

    fn set_startup(&self, id: &str, name: &str, enabled: bool) {
        self.switch_and_record(id, enabled, || self.journal.startup(id, name, enabled));
    }

    fn switch_and_record(&self, id: &str, enabled: bool, record: impl FnOnce() -> Result<u64, JournalError>) {
        if !self.may_write() {
            return;
        }
        match self.startups.set(id, enabled) {
            Ok(Switched::Changed) => {}
            // The list was out of date. There is nothing to undo, and undoing
            // it would switch what was not switched here.
            Ok(Switched::AsBefore) => {
                self.show_startup();
                return;
            }
            Err(error) => {
                self.out.send(Msg::Failed(not_switched(&error)));
                return;
            }
        }
        // Without a record nothing could undo the switch later, so it does not
        // stand.
        let lost = record().is_err().then(|| self.take_back(id, enabled));
        self.show_startup();
        if let Some(why) = lost {
            self.out.send(Msg::Failed(why));
        }
        self.show_journal();
    }

    /// Puts an entry back as it was before a switch, and says how that went.
    fn take_back(&self, id: &str, enabled: bool) -> Phrase {
        match self.startups.set(id, !enabled) {
            Ok(_) => Phrase::new(
                "Không ghi được lịch sử, nên mục này được để như cũ.",
                "The log could not be written, so the entry was left as it was.",
            ),
            Err(_) => Phrase::new(
                "Mục này đã đổi nhưng không ghi được lịch sử, và không đổi lại được.",
                "The entry stayed changed, and the log could not be written.",
            ),
        }
    }

    fn log_pin(&self, name: &str, pinned: bool) {
        if let Err(error) = self.journal.pinned(name, pinned) {
            self.out.send(Msg::Failed(not_written(&error)));
        }
        self.show_journal();
    }

    /// A change that cannot be written down is not made.
    fn may_write(&self) -> bool {
        let may = !self.journal.is_read_only();
        if !may {
            self.out.send(Msg::Failed(not_written(&JournalError::ReadOnly)));
        }
        may
    }

    fn save(&self, settings: &Settings) {
        // A second window read the settings before the first one changed them.
        // Writing its copy would undo those changes, such as a new pin.
        if self.journal.is_read_only() {
            self.out.sorry(
                "Đang mở một cửa sổ Tê Tê khác, nên cài đặt ở đây không được lưu.",
                "Another Tê Tê window is open, so settings are not saved here.",
            );
            return;
        }
        if self.config.save(settings).is_err() {
            self.out.sorry("Không lưu được cài đặt.", "The settings could not be saved.");
        }
    }

    fn show_startup(&self) {
        self.out.send(Msg::Startup(self.startups.list()));
    }

    fn show_journal(&self) {
        self.out.send(Msg::Journal(self.journal.records()));
    }
}

fn purged_messages(record: u64, purged: Purged) -> Vec<Msg> {
    let failed = u32::try_from(purged.kept.len()).unwrap_or(u32::MAX);
    let mut messages = vec![Msg::Purged { record, bytes: purged.bytes, failed }];
    if let Some(kept) = purged
        .kept
        .iter()
        .find(|kept| matches!(kept.reason, KeptReason::JournalFailed | KeptReason::Unconfirmed))
    {
        messages.push(Msg::Failed(words::kept(kept.reason)));
    }
    messages
}

/// A finding counts as moved only if all of it went. One that went in part is
/// reported as kept, and its record still brings the part back.
fn finished(report: Report) -> Msg {
    let bytes = report.bytes();
    let (mut moved, mut kept) = (Vec::new(), Vec::new());
    for outcome in report.outcomes {
        match outcome.kept.first() {
            Some(first) => kept.push((outcome.id, words::kept(first.reason))),
            None if outcome.items > 0 => moved.push(outcome.id),
            None => {}
        }
    }
    Msg::CleanFinished { moved, kept, bytes, record: report.record }
}

fn not_switched(error: &StartupError) -> Phrase {
    match error {
        StartupError::NotFound => Phrase::new("Mục này không còn nữa.", "This entry is no longer there."),
        StartupError::NotSwitchable => Phrase::new(
            "Mục này thuộc cả máy, hãy đổi trong Cài đặt của Windows.",
            "This entry belongs to the whole PC. Change it in Windows Settings.",
        ),
        StartupError::UnknownFormat => Phrase::new(
            "Windows ghi mục này theo cách lạ, nên Tê Tê để nguyên.",
            "Windows recorded this entry in an unknown way, so it was left alone.",
        ),
        StartupError::Unsupported => {
            Phrase::new("Hệ điều hành này chưa được hỗ trợ.", "This system is not supported yet.")
        }
        StartupError::Failed(_) => {
            Phrase::new("Windows không cho đổi mục này.", "Windows did not allow this change.")
        }
    }
}

fn not_written(error: &JournalError) -> Phrase {
    match error {
        JournalError::ReadOnly => Phrase::new(
            "Một cửa sổ Tê Tê khác đang mở, hãy làm ở cửa sổ đó.",
            "Another Tê Tê window is open. Do this there.",
        ),
        JournalError::NoSuchRecord => {
            Phrase::new("Việc này không hoàn tác được nữa.", "This can no longer be undone.")
        }
        JournalError::Refused | JournalError::Io(_) => {
            Phrase::new("Không ghi được lịch sử.", "The log could not be written.")
        }
    }
}

fn not_undone(error: &UndoError) -> Phrase {
    match error {
        UndoError::NoSuchRecord | UndoError::NothingLeft => {
            Phrase::new("Không còn gì trong Thùng rác.", "Nothing of it is left in the Recycle Bin.")
        }
        UndoError::Journal(error) => not_written(error),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;
    use std::path::PathBuf;

    use tete_clean::{Kept, Outcome};
    use tete_core::Lang;
    use tete_platform::host::SystemHost;

    use super::*;
    use crate::runtime::Event;

    /// Remembers what it was told to switch, and can refuse. Like the real one,
    /// it leaves an entry alone that is already as it should be.
    #[derive(Default)]
    struct FakeStartups {
        /// Everything else is on.
        off: std::sync::Mutex<Vec<String>>,
        refuses: bool,
        /// Refuses once this many switches went through.
        refuses_after: Option<usize>,
        told: Arc<std::sync::Mutex<Vec<(String, bool)>>>,
    }

    impl Startups for FakeStartups {
        fn list(&self) -> Vec<StartupApp> {
            Vec::new()
        }

        fn set(&self, id: &str, enabled: bool) -> Result<Switched, StartupError> {
            let mut told = self.told.lock().unwrap();
            if self.refuses || self.refuses_after.is_some_and(|most| told.len() >= most) {
                return Err(StartupError::NotFound);
            }
            let mut off = self.off.lock().unwrap();
            if off.iter().any(|known| known == id) != enabled {
                return Ok(Switched::AsBefore);
            }
            off.retain(|known| known != id);
            if !enabled {
                off.push(id.to_owned());
            }
            told.push((id.to_owned(), enabled));
            Ok(Switched::Changed)
        }
    }

    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct Fixture {
        desk: Desk,
        heard: RefCell<Receiver<Event>>,
        _scratch: Scratch,
    }

    fn fixture(name: &str, startups: FakeStartups) -> Fixture {
        fixture_over(name, startups, b"")
    }

    /// Like [`fixture`], with a log that was left on the disk by an earlier run.
    fn fixture_over(name: &str, startups: FakeStartups, log: &[u8]) -> Fixture {
        let dir = std::env::temp_dir().join(format!("tete-keeper-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("journal.jsonl"), log).unwrap();
        let journal = Arc::new(Journal::open(&dir).unwrap());
        let cleaner = Cleaner::new(Arc::new(SystemHost), Arc::new(SystemTrash), journal.clone());
        let (sender, heard) = channel();
        let desk = Desk {
            cleaner,
            journal,
            out: Outbox(sender),
            config: Config::new(dir.clone()),
            startups: Box::new(startups),
        };
        Fixture { desk, heard: RefCell::new(heard), _scratch: Scratch(dir) }
    }

    impl Fixture {
        fn run(&self, job: Job) -> Vec<Msg> {
            self.desk.carry_out(job, &AtomicBool::new(false));
            self.heard()
        }

        /// What was sent to the interface since the last look.
        fn heard(&self) -> Vec<Msg> {
            let heard = self.heard.borrow_mut();
            heard
                .try_iter()
                .filter_map(|event| match event {
                    Event::Message(msg) => Some(msg),
                    Event::Signal(_) => None,
                })
                .collect()
        }
    }

    fn switch_off() -> Job {
        Job::SetStartup { id: "run:a".to_owned(), name: "A".to_owned(), enabled: false }
    }

    #[test]
    fn a_switch_is_written_down_and_can_be_taken_back() {
        let startups = FakeStartups::default();
        let told = startups.told.clone();
        let fixture = fixture("switch", startups);
        fixture.run(switch_off());
        let record = fixture.desk.journal.records()[0].id;
        let heard = fixture.run(Job::Undo(record));
        let undone =
            |msg: &Msg| matches!(msg, Msg::Undone { record: of, restored: 1, lost: 0 } if *of == record);
        assert!(heard.iter().any(undone));
        assert_eq!(*told.lock().unwrap(), [("run:a".to_owned(), false), ("run:a".to_owned(), true)]);
        assert_eq!(fixture.desk.journal.records()[0].state, RecordState::Undone);
    }

    #[test]
    fn a_refused_switch_leaves_no_record() {
        let fixture = fixture("refused", FakeStartups { refuses: true, ..FakeStartups::default() });
        let heard = fixture.run(switch_off());
        assert!(matches!(heard[..], [Msg::Failed(_)]));
        assert!(fixture.desk.journal.records().is_empty());
    }

    #[test]
    fn nothing_is_switched_while_another_window_holds_the_journal() {
        let first = fixture("second", FakeStartups::default());
        let startups = FakeStartups::default();
        let told = startups.told.clone();
        let mut second = fixture("third", startups);
        second.desk.journal = Arc::new(Journal::open(first.desk.config.dir()).unwrap());
        let heard = second.run(switch_off());
        assert!(matches!(heard[..], [Msg::Failed(_)]));
        assert!(told.lock().unwrap().is_empty());
    }

    fn disk_full() -> Result<u64, JournalError> {
        Err(JournalError::Io(io::Error::other("disk full")))
    }

    fn says(msg: &Msg, words: &str) -> bool {
        matches!(msg, Msg::Failed(why) if why.get(Lang::En).contains(words))
    }

    #[test]
    fn a_switch_that_cannot_be_written_down_is_taken_back() {
        let startups = FakeStartups::default();
        let told = startups.told.clone();
        let fixture = fixture("unwritten", startups);
        fixture.desk.switch_and_record("run:a", false, disk_full);
        let heard = fixture.heard();
        assert_eq!(*told.lock().unwrap(), [("run:a".to_owned(), false), ("run:a".to_owned(), true)]);
        assert!(heard.iter().any(|msg| says(msg, "could not be written")), "{heard:?}");
        assert!(fixture.desk.journal.records().is_empty());
    }

    #[test]
    fn a_switch_that_cannot_be_taken_back_either_is_owned_up_to() {
        let startups = FakeStartups { refuses_after: Some(1), ..FakeStartups::default() };
        let told = startups.told.clone();
        let fixture = fixture("stuck", startups);
        fixture.desk.switch_and_record("run:a", false, disk_full);
        let heard = fixture.heard();
        assert_eq!(*told.lock().unwrap(), [("run:a".to_owned(), false)]);
        assert!(heard.iter().any(|msg| says(msg, "stayed changed")), "{heard:?}");
    }

    /// Something else switched it off since the list was read.
    #[test]
    fn an_entry_that_was_off_already_is_not_switched_on() {
        let already_off = || FakeStartups { off: vec!["run:a".to_owned()].into(), ..Default::default() };
        let startups = already_off();
        let told = startups.told.clone();
        let unwritten = fixture("already-unwritten", startups);
        unwritten.desk.switch_and_record("run:a", false, disk_full);
        assert!(told.lock().unwrap().is_empty());
        let heard = unwritten.heard();
        assert!(heard.iter().any(|msg| matches!(msg, Msg::Startup(_))), "{heard:?}");

        // Undoing what was not done here would switch it on.
        let written = fixture("already-written", already_off());
        written.run(switch_off());
        assert!(written.desk.journal.records().is_empty());
    }

    #[test]
    fn a_second_window_leaves_the_settings_alone() {
        let first = fixture("settings-first", FakeStartups::default());
        let pinned = Settings { pins: vec!["run:a".to_owned()], ..Settings::default() };
        first.run(Job::Save(pinned.clone()));
        let mut second = fixture("settings-second", FakeStartups::default());
        second.desk.journal = Arc::new(Journal::open(first.desk.config.dir()).unwrap());
        second.desk.config = Config::new(first.desk.config.dir().to_path_buf());
        let heard = second.run(Job::Save(Settings::default()));
        assert_eq!(first.desk.config.load().pins, pinned.pins);
        assert!(heard.iter().any(|msg| says(msg, "not saved")), "{heard:?}");
    }

    #[test]
    fn damaged_lines_of_the_log_are_reported() {
        let damaged = fixture_over("damaged", FakeStartups::default(), b"{\"v\":1,\"seq\":0,\"at\n");
        damaged.desk.settle(&|_, _| Ok(None));
        let heard = damaged.heard();
        assert!(heard.iter().any(|msg| says(msg, "could not be read")), "{heard:?}");

        let whole = fixture("whole", FakeStartups::default());
        whole.desk.settle(&|_, _| Ok(None));
        let heard = whole.heard();
        assert!(!heard.iter().any(|msg| matches!(msg, Msg::Failed(_))), "{heard:?}");
    }

    #[test]
    fn a_finding_that_went_in_part_is_reported_as_kept() {
        let outcome = |id: &str, items, reason: Option<KeptReason>| Outcome {
            id: id.to_owned(),
            items,
            bytes: u64::from(items) * 10,
            kept: reason.map(|reason| Kept { path: PathBuf::new(), reason }).into_iter().collect(),
        };
        let report = Report {
            record: Some(3),
            outcomes: vec![
                outcome("all", 2, None),
                outcome("part", 1, Some(KeptReason::InUse)),
                outcome("none", 0, Some(KeptReason::Stopped)),
            ],
        };
        let Msg::CleanFinished { moved, kept, bytes, record } = finished(report) else {
            unreachable!("a report always ends a run")
        };
        assert_eq!(moved, ["all"]);
        assert_eq!(kept.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["part", "none"]);
        assert_eq!((bytes, record), (30, Some(3)));
    }

    #[test]
    fn finish_skips_queued_mutating_jobs() {
        let startups = FakeStartups::default();
        let told = startups.told.clone();
        let fixture = fixture("quit-queue", startups);
        let (jobs, queue) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        jobs.send((switch_off(), stop.clone())).unwrap();
        jobs.send((switch_off(), stop)).unwrap();
        drop(jobs);
        let quit = AtomicBool::new(true);
        run_queue(&fixture.desk, queue, &quit);
        assert!(told.lock().unwrap().is_empty());
    }

    #[test]
    fn purge_failure_with_journal_or_unconfirmed_reports_the_reason() {
        for reason in [KeptReason::JournalFailed, KeptReason::Unconfirmed] {
            let purged = Purged { items: 0, bytes: 0, kept: vec![Kept { path: PathBuf::new(), reason }] };
            let messages = purged_messages(7, purged);
            let want = words::kept(reason);
            assert!(
                messages.iter().any(|msg| matches!(msg, Msg::Failed(why) if *why == want)),
                "{reason:?}: {messages:?}"
            );
        }
    }
}
