//! Finds what could be cleared, and says why.
//!
//! Every finding starts as something the user has to look at. Only a rule that
//! can show all the evidence it asks for may call it a cache or junk. What
//! could not be read or answered counts against removal.

mod answers;
mod case;
mod context;
mod kinds;
mod pool;
mod product;
mod protect;
mod references;
mod rules;
#[cfg(test)]
mod testing;
mod vdf;
mod versions;
mod walk;
mod when;
mod words;

use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use tete_core::{Area, Finding, Host};

use crate::answers::Answers;
use crate::context::Scan;

#[derive(Debug, Clone)]
pub enum Event {
    Entered(Area),
    Found(Box<Finding>),
    Finished(Summary),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    /// Areas finished, counted from the start of `Area::ALL`. After a stop,
    /// this is the `from` that continues the scan.
    pub areas_done: usize,
    pub files: u64,
    pub bytes: u64,
    /// Folders that could not be read.
    pub skipped: u32,
    pub stopped: bool,
}

/// Walks through the areas in the order of `Area::ALL`, starting at index
/// `from`. Setting `stop` ends it early; an area that was cut short reports
/// nothing half-measured and counts as not done.
///
/// `Finished` comes right after a stop. The return may take longer: questions
/// to `host` run beside the scan, and one that is still being answered has to
/// end first, because it borrows `host`.
pub fn scan(host: &dyn Host, now: SystemTime, from: usize, stop: &AtomicBool, emit: &(dyn Fn(Event) + Sync)) {
    let answers = Answers::default();
    let scan = Scan::new(host, now, stop, emit, &answers);
    let mut done = from.min(Area::ALL.len());

    std::thread::scope(|threads| {
        answers.ask(host, threads);
        for &area in &Area::ALL[done..] {
            if scan.stopped() {
                break;
            }
            emit(Event::Entered(area));
            rules::run(&scan, area);
            if scan.stopped() {
                break;
            }
            done += 1;
        }
        emit(Event::Finished(scan.summary(done)));
    });
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::testing::{MB, Pc};

    /// All events of a scan that is stopped as soon as `last` says so.
    fn events(pc: &Pc, from: usize, last: impl Fn(&Event) -> bool + Sync) -> Vec<Event> {
        let events = Mutex::new(Vec::new());
        let stop = AtomicBool::new(false);
        scan(&pc.host, pc.now, from, &stop, &|event| {
            if last(&event) {
                stop.store(true, Ordering::Relaxed);
            }
            events.lock().unwrap().push(event);
        });
        events.into_inner().unwrap()
    }

    fn entered(events: &[Event]) -> Vec<Area> {
        events
            .iter()
            .filter_map(|event| match event {
                Event::Entered(area) => Some(*area),
                _ => None,
            })
            .collect()
    }

    fn summary(events: &[Event]) -> Summary {
        match events.last() {
            Some(Event::Finished(summary)) => *summary,
            other => panic!("ended with {other:?}"),
        }
    }

    #[test]
    fn areas_come_in_order_and_the_summary_last() {
        let pc = Pc::new();
        pc.file("Temp/a.tmp", 2 * MB, 30);
        let events = events(&pc, 0, |_| false);
        assert_eq!(entered(&events), Area::ALL);
        let summary = summary(&events);
        assert_eq!(summary.areas_done, Area::ALL.len());
        assert!(!summary.stopped && summary.files >= 1 && summary.bytes >= 2 * MB);
    }

    #[test]
    fn a_stopped_scan_goes_on_where_it_was() {
        let pc = Pc::new();
        let half = events(&pc, 0, |event| matches!(event, Event::Entered(Area::Steam)));
        let first = summary(&half);
        assert!(first.stopped);
        assert_eq!(Area::ALL.get(first.areas_done), Some(&Area::Steam));
        let rest = events(&pc, first.areas_done, |_| false);
        assert_eq!(entered(&rest), Area::ALL[first.areas_done..]);
        assert_eq!(summary(&rest).areas_done, Area::ALL.len());
    }

    #[test]
    fn starting_past_the_end_only_reports_the_end() {
        let events = events(&Pc::new(), 99, |_| false);
        assert_eq!(events.len(), 1);
        assert_eq!(summary(&events).areas_done, Area::ALL.len());
    }

    #[test]
    fn nothing_is_found_after_a_stop() {
        let pc = Pc::new();
        pc.file("Temp/a.tmp", 2 * MB, 30);
        let events = events(&pc, 0, |event| matches!(event, Event::Entered(_)));
        assert!(!events.iter().any(|event| matches!(event, Event::Found(_))));
        assert_eq!(summary(&events).areas_done, 0);
    }

    #[test]
    fn a_stop_interrupts_the_reading_of_large_files() {
        let pc = Pc::new();
        for name in ["a.mp4", "b.mp4", "c.mp4", "d.mp4"] {
            pc.file(&format!("home/Documents/{name}"), 300 * MB, 30);
        }
        let stop = AtomicBool::new(false);
        let from = Area::ALL.iter().position(|area| *area == Area::Duplicates).unwrap();
        std::thread::scope(|threads| {
            let running = threads.spawn(|| {
                scan(&pc.host, pc.now, from, &stop, &|_| {});
                Instant::now()
            });
            std::thread::sleep(Duration::from_millis(40));
            assert!(!running.is_finished(), "too fast to say anything");
            let asked = Instant::now();
            stop.store(true, Ordering::Relaxed);
            let took = running.join().unwrap().duration_since(asked);
            assert!(took < Duration::from_millis(100), "{took:?}");
        });
    }
}
