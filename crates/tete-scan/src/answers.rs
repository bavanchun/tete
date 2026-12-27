//! What the host says about the system, asked once per scan.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::thread::Scope;
use std::time::Duration;

use tete_core::Drive;
use tete_core::Host;
use tete_core::host::{InstalledApp, Launch, Process};

use crate::pool::lock;
use crate::references::References;

/// How often someone who waits for an answer looks at the stop flag.
const PATIENCE: Duration = Duration::from_millis(20);

/// An answer that may still be on its way.
pub struct Answer<T> {
    value: OnceLock<T>,
    gate: Mutex<()>,
    ready: Condvar,
}

impl<T> Default for Answer<T> {
    fn default() -> Self {
        Self { value: OnceLock::new(), gate: Mutex::new(()), ready: Condvar::new() }
    }
}

impl<T> Answer<T> {
    fn give(&self, value: T) {
        let gate = lock(&self.gate);
        // A second answer to the same question would be ignored.
        let _ = self.value.set(value);
        drop(gate);
        self.ready.notify_all();
    }

    /// Waits for the answer, and gives up when `stop` is set.
    pub fn wait(&self, stop: &AtomicBool) -> Option<&T> {
        let mut gate = lock(&self.gate);
        loop {
            if let Some(value) = self.value.get() {
                return Some(value);
            }
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            gate = match self.ready.wait_timeout(gate, PATIENCE) {
                Ok((gate, _)) => gate,
                Err(poisoned) => poisoned.into_inner().0,
            };
        }
    }
}

#[derive(Default)]
pub struct Answers {
    pub drives: Answer<Vec<Drive>>,
    pub processes: Answer<Option<Vec<Process>>>,
    pub installed: Answer<Option<Vec<InstalledApp>>>,
    pub references: Answer<Option<References>>,
    pub launches: Answer<Option<Vec<Launch>>>,
    pub installer_busy: Answer<Option<bool>>,
}

impl Answers {
    /// Asks everything at once, so that no rule waits for a question that has
    /// nothing to do with it.
    pub fn ask<'s, 'e>(&'e self, host: &'e dyn Host, threads: &'s Scope<'s, 'e>) {
        threads.spawn(|| self.drives.give(host.drives()));
        threads.spawn(|| self.processes.give(host.processes()));
        threads.spawn(|| self.installed.give(host.installed()));
        threads.spawn(|| {
            self.references.give(host.references().map(|found| References::new(&found)));
        });
        threads.spawn(|| self.launches.give(host.launches()));
        threads.spawn(|| self.installer_busy.give(host.installer_busy()));
    }
}
