//! Looking through the areas, one after the other.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;

use chrono::Local;
use tete_app::Msg;
use tete_core::Area;

use crate::data::machine;
use crate::pace::Pace;
use crate::world::Shared;

/// Starts at area `from`. Sending on the returned channel stops the scan;
/// dropping it abandons the scan without a word.
pub fn start(out: Sender<Msg>, world: Shared, pace: Pace, from: usize) -> Sender<()> {
    let (stop, stopping) = mpsc::channel();
    // `None` only says that nobody waits for the rest.
    thread::spawn(move || run(&out, &world, pace, from, &stopping));
    stop
}

fn run(out: &Sender<Msg>, world: &Shared, pace: Pace, from: usize, stopping: &Receiver<()>) -> Option<()> {
    let mut done = from.min(Area::ALL.len());
    let mut skipped = 0;
    let mut stopped = false;
    for area in Area::ALL.into_iter().skip(done) {
        out.send(Msg::ScanEntered(area)).ok()?;
        match stopping.recv_timeout(pace.area(area)) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) => {
                stopped = true;
                break;
            }
            Err(RecvTimeoutError::Disconnected) => return None,
        }
        let found = world.lock().found_in(area);
        for finding in found {
            out.send(Msg::Found(Box::new(finding))).ok()?;
        }
        skipped += u32::from(machine::UNREADABLE.contains(&area));
        done += 1;
    }
    out.send(Msg::ScanFinished { at: Local::now(), areas_done: done, skipped, stopped }).ok()
}
