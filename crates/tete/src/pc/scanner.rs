use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::SystemTime;

use chrono::Local;
use tete_app::Msg;
use tete_core::Host;
use tete_scan::{Event, scan};

use super::Outbox;

/// Runs one scan at a time.
pub struct Scanner {
    host: Arc<dyn Host>,
    out: Outbox,
    stop: Arc<AtomicBool>,
    running: Option<JoinHandle<()>>,
}

impl Scanner {
    pub fn new(host: Arc<dyn Host>, out: Outbox) -> Self {
        Self { host, out, stop: Arc::default(), running: None }
    }

    pub fn start(&mut self, from: usize) {
        self.stop();
        self.stop = Arc::default();
        let (host, out, stop) = (self.host.clone(), self.out.clone(), self.stop.clone());
        let previous = self.running.take();
        self.running = Some(thread::spawn(move || {
            // Reports of two scans must not mix.
            if let Some(previous) = previous {
                let _ = previous.join();
            }
            scan(&*host, SystemTime::now(), from, &stop, &|event| {
                out.send(message(event));
            });
        }));
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn message(event: Event) -> Msg {
    match event {
        Event::Entered(area) => Msg::ScanEntered(area),
        Event::Found(finding) => Msg::Found(finding),
        Event::Finished(summary) => Msg::ScanFinished {
            at: Local::now(),
            areas_done: summary.areas_done,
            skipped: summary.skipped,
            stopped: summary.stopped,
        },
    }
}
