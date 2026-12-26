//! Moving findings to the Recycle Bin, one after the other, at a pace that can
//! be watched.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use tete_app::Msg;
use tete_core::Finding;

use crate::pace::Pace;
use crate::world::Shared;

/// Even the smallest finding takes this part of the whole time.
const SMALLEST_SHARE: u64 = 25;

/// Sending on the returned channel stops the run after the finding in hand.
pub fn start(out: Sender<Msg>, world: Shared, pace: Pace, wanted: Vec<Finding>) -> Sender<()> {
    let (stop, stopping) = mpsc::channel();
    thread::spawn(move || run(&out, &world, pace, &wanted, &stopping));
    stop
}

fn run(
    out: &Sender<Msg>,
    world: &Shared,
    pace: Pace,
    wanted: &[Finding],
    stopping: &Receiver<()>,
) -> Option<()> {
    let (mut moved, mut kept, mut bytes) = (Vec::new(), Vec::new(), 0);
    for (finding, time) in wanted.iter().zip(times(pace.clean, wanted)) {
        if stopping.try_recv().is_ok() {
            break;
        }
        let taken = world.lock().take(&finding.id);
        match taken {
            Ok(size) => {
                let steps = (time.as_micros() / pace.clean_step.as_micros().max(1)).max(1) as u32;
                for step in 1..=steps {
                    thread::sleep(time / steps);
                    let part = (u128::from(size) * u128::from(step) / u128::from(steps)) as u64;
                    // The run goes on even if nobody listens: the journal must be complete.
                    let _ = out.send(Msg::CleanProgress(bytes + part));
                }
                bytes += size;
                moved.push(finding.id.clone());
            }
            Err(why) => {
                thread::sleep(time);
                kept.push((finding.id.clone(), why));
            }
        }
    }
    let record = world.lock().log_recycled(&moved);
    out.send(Msg::CleanFinished { moved, kept, bytes, record }).ok()?;
    if record.is_some() {
        let journal = world.lock().journal();
        out.send(journal).ok()?;
    }
    Some(())
}

/// Splits the time of a run by size.
fn times(whole: Duration, wanted: &[Finding]) -> Vec<Duration> {
    let total: u64 = wanted.iter().map(|finding| finding.bytes).sum();
    let least = (total / SMALLEST_SHARE).max(1);
    let weights: Vec<u64> = wanted.iter().map(|finding| finding.bytes.max(least)).collect();
    let all: u64 = weights.iter().sum();
    weights.iter().map(|&weight| whole.mul_f64(weight as f64 / all as f64)).collect()
}

#[cfg(test)]
mod tests {
    use chrono::Local;

    use super::*;
    use crate::data::findings;

    #[test]
    fn a_run_takes_the_same_time_however_much_it_moves() {
        let all: Vec<Finding> = findings::all(Local::now()).into_iter().map(|case| case.finding).collect();
        for wanted in [&all[..1], &all[..]] {
            let times = times(Pace::REAL.clean, wanted);
            let sum: Duration = times.iter().sum();
            assert!(sum.abs_diff(Pace::REAL.clean) < Duration::from_millis(1));
            assert!(times.iter().all(|time| *time > Duration::from_millis(20)));
        }
    }
}
