//! The one way to move something to the Recycle Bin.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tete_core::{Companion, Finding, Host, Target, Trash, TrashError, TrashRef};

use crate::gate::{Cleared, Gates};
use crate::journal::{Event, Journal};
use crate::place::Place;
use crate::recent;
use crate::report::{Kept, KeptReason, Outcome, Progress, Report};

/// Cleans, undoes and purges, one job at a time.
pub struct Cleaner {
    pub(crate) host: Arc<dyn Host>,
    pub(crate) trash: Arc<dyn Trash>,
    pub(crate) journal: Arc<Journal>,
    one_at_a_time: Mutex<()>,
    /// How old an answer about the whole system may be.
    limit: Duration,
}

impl Cleaner {
    /// Call `settle` once after this, before the first run.
    pub fn new(host: Arc<dyn Host>, trash: Arc<dyn Trash>, journal: Arc<Journal>) -> Self {
        Self { host, trash, journal, one_at_a_time: Mutex::new(()), limit: recent::LIMIT }
    }

    /// Asks the system anew for every single target.
    #[cfg(all(test, windows))]
    pub(crate) fn without_memory(mut self) -> Self {
        self.limit = Duration::ZERO;
        self
    }

    /// Moves the targets of these findings to the Recycle Bin, as far as every
    /// gate agrees. `stop` is honoured between targets.
    ///
    /// Call it only with what the user has confirmed.
    pub fn recycle(&self, findings: &[Finding], stop: &AtomicBool, emit: &mut dyn FnMut(Progress)) -> Report {
        let _busy = self.busy();
        let mut run = Run::new(self, findings, stop);
        let outcomes: Vec<Outcome> =
            findings.iter().enumerate().map(|(at, finding)| run.finding(at, finding, emit)).collect();
        let moved = outcomes.iter().any(|outcome| outcome.items > 0);
        Report { record: run.record.filter(|_| moved), outcomes }
    }

    pub(crate) fn busy(&self) -> MutexGuard<'_, ()> {
        // The lock guards no data, so a panic in another job spoils nothing.
        self.one_at_a_time.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Run<'a> {
    cleaner: &'a Cleaner,
    gates: Gates<'a>,
    stop: &'a AtomicBool,
    /// Per finding, whether the names of its targets are acceptable.
    admitted: Vec<Result<(), KeptReason>>,
    /// Bytes still to be moved, for each drive.
    needed: HashMap<u64, u64>,
    /// Drives whose bin cannot take their share of the run, and why.
    closed: HashMap<u64, KeptReason>,
    /// Companions that already-moved targets rely on; nothing overlapping may go.
    companions: Vec<Place>,
    record: Option<u64>,
    /// Set once nothing more may be done.
    over: Option<KeptReason>,
}

impl<'a> Run<'a> {
    fn new(cleaner: &'a Cleaner, findings: &[Finding], stop: &'a AtomicBool) -> Self {
        let gates = Gates::new(&*cleaner.host, &*cleaner.trash, cleaner.limit);
        let admitted: Vec<_> = findings.iter().map(|finding| gates.admit(finding)).collect();
        let mut run = Self {
            cleaner,
            gates,
            stop,
            admitted,
            needed: HashMap::new(),
            closed: HashMap::new(),
            companions: Vec::new(),
            record: None,
            over: cleaner.journal.is_read_only().then_some(KeptReason::AnotherInstance),
        };
        run.plan_room(findings);
        run
    }

    /// The bin has to take the whole run, not just the next target. A half
    /// that fits is not what the user agreed to.
    fn plan_room(&mut self, findings: &[Finding]) {
        let mut on_drive = HashMap::new();
        let admitted = findings.iter().zip(&self.admitted);
        for (finding, _) in admitted.filter(|(_, admitted)| admitted.is_ok()) {
            for target in &finding.targets {
                let needed = self.needed.entry(target.identity.volume).or_default();
                *needed = needed.saturating_add(target.bytes);
                on_drive.entry(target.identity.volume).or_insert(&target.path);
            }
        }
        for (volume, path) in on_drive {
            let needed = self.needed.get(&volume).copied().unwrap_or(u64::MAX);
            if let Err(reason) = self.gates.fits(path, needed) {
                self.closed.insert(volume, reason);
            }
        }
    }

    fn finding(&mut self, at: usize, finding: &Finding, emit: &mut dyn FnMut(Progress)) -> Outcome {
        emit(Progress::Started { finding: at });
        let mut outcome = Outcome { id: finding.id.clone(), ..Outcome::default() };
        let admitted = self.admitted[at];
        for target in &finding.targets {
            match admitted.and_then(|()| self.target(finding, target)) {
                Ok(bytes) => {
                    outcome.items += 1;
                    outcome.bytes += bytes;
                    emit(Progress::Moved { finding: at, bytes: outcome.bytes });
                }
                Err(reason) => outcome.kept.push(Kept { path: target.path.clone(), reason }),
            }
        }
        // A finding without targets has nobody to carry its reason.
        let reason = admitted.err().or(outcome.kept.first().map(|kept| kept.reason));
        emit(match reason {
            Some(reason) => Progress::Kept { finding: at, reason },
            None => Progress::Done { finding: at },
        });
        outcome
    }

    fn target(&mut self, finding: &Finding, target: &Target) -> Result<u64, KeptReason> {
        let volume = target.identity.volume;
        let result = self.attempt(finding, target);
        // Moved or not, the run no longer has to make room for it.
        if let Some(needed) = self.needed.get_mut(&volume) {
            *needed = needed.saturating_sub(target.bytes);
        }
        result
    }

    fn attempt(&mut self, finding: &Finding, target: &Target) -> Result<u64, KeptReason> {
        self.may_go_on()?;
        if let Some(reason) = self.closed.get(&target.identity.volume) {
            return Err(*reason);
        }
        if self.relies_on(&target.path) {
            return Err(KeptReason::Protected);
        }
        let checked = self.gates.check(&finding.guard, target)?;
        // Reading a large folder takes a while.
        self.may_go_on()?;
        let item = self.announce(finding, target, checked.bytes(), checked.files(), checked.is_dir())?;
        let needed = self.needed.get(&target.identity.volume).copied();
        let cleared = match self.gates.clear(&checked, needed.unwrap_or(u64::MAX)) {
            Ok(cleared) => cleared,
            Err(reason) => return Err(self.stays(item, reason)),
        };
        match move_to_trash(&*self.cleaner.trash, cleared) {
            Ok(place) if self.has_arrived(target, &place) => {
                if let Some(companion) = &target.companion {
                    self.companions.push(Place::of(companion_path(companion)));
                }
                self.note(Event::Trashed { item, trash_ref: place.0 })?;
                Ok(checked.bytes())
            }
            // Refused before calling the shell, so nothing was moved even if
            // the original identity is no longer at `target.path`.
            Err(TrashError::Changed) => Err(self.stays(item, KeptReason::Changed)),
            Err(error) if self.is_still_there(target) => Err(self.stays(item, refusal(&error))),
            // Neither here nor there. The item stays without a result in the
            // journal, so that the next start looks into it.
            _ => {
                self.over = Some(KeptReason::Halted);
                Err(KeptReason::Unconfirmed)
            }
        }
    }

    fn may_go_on(&self) -> Result<(), KeptReason> {
        if let Some(reason) = self.over {
            return Err(reason);
        }
        if self.stop.load(Ordering::Relaxed) {
            return Err(KeptReason::Stopped);
        }
        Ok(())
    }

    /// Writes down what is about to happen. Without that, nothing happens.
    fn announce(
        &mut self,
        finding: &Finding,
        target: &Target,
        bytes: u64,
        files: u64,
        is_dir: bool,
    ) -> Result<u64, KeptReason> {
        let path = target.path.to_str().ok_or(KeptReason::OddPath)?;
        let written = self.cleaner.journal.write_numbered(|seq| Event::Intent {
            record: self.record.unwrap_or(seq),
            rule: finding.rule.to_owned(),
            finding: finding.id.clone(),
            path: path.to_owned(),
            identity: target.identity.into(),
            bytes,
            files,
            is_dir: Some(is_dir),
        });
        match written {
            Ok(seq) => {
                self.record.get_or_insert(seq);
                Ok(seq)
            }
            Err(_) => {
                self.over = Some(KeptReason::JournalFailed);
                Err(KeptReason::JournalFailed)
            }
        }
    }

    fn stays(&mut self, item: u64, reason: KeptReason) -> KeptReason {
        let _ = self.note(Event::Kept { item, reason: reason.code().to_owned() });
        reason
    }

    /// If a result cannot be written, the run ends. The next start finds the
    /// announcement and looks at the disk.
    fn note(&mut self, event: Event) -> Result<(), KeptReason> {
        if self.cleaner.journal.write(event).is_err() {
            self.over = Some(KeptReason::JournalFailed);
            return Err(KeptReason::JournalFailed);
        }
        Ok(())
    }

    fn has_arrived(&self, target: &Target, place: &TrashRef) -> bool {
        self.cleaner.trash.holds_identity(place, target.identity) == Some(true)
            && !self.is_still_there(target)
    }

    fn is_still_there(&self, target: &Target) -> bool {
        self.cleaner.host.identity(&target.path) == Some(target.identity)
    }

    fn relies_on(&self, path: &std::path::Path) -> bool {
        let place = Place::of(path);
        self.companions.iter().any(|companion| companion.overlaps(&place))
    }
}

fn companion_path(companion: &Companion) -> &std::path::Path {
    match companion {
        Companion::Unchanged { path, .. } | Companion::NewerMain { path, .. } => path,
    }
}

/// The only call of `Trash::recycle`. It cannot be reached around the gates.
fn move_to_trash(trash: &dyn Trash, target: Cleared<'_>) -> Result<TrashRef, TrashError> {
    trash.recycle(target.path(), target.expected())
}

pub(crate) fn refusal(error: &TrashError) -> KeptReason {
    match error {
        TrashError::InUse => KeptReason::InUse,
        TrashError::Denied => KeptReason::Denied,
        TrashError::Refused | TrashError::Unsupported => KeptReason::TrashRefused,
        TrashError::Missing => KeptReason::Missing,
        TrashError::Occupied => KeptReason::Occupied,
        TrashError::Changed => KeptReason::Changed,
        TrashError::Other(_) => KeptReason::Unknown,
    }
}
