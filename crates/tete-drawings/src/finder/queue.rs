//! A few threads working through a list that grows while they work.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;

/// Disks gain little from more.
const MAX_THREADS: usize = 4;

/// Runs `work` on every job, and on the jobs it gives back, until none are left
/// or `stop` is set. Results reach `deliver` on the calling thread, joined into
/// one batch when several are ready.
pub(super) fn run<J: Send, T: Send>(
    jobs: Vec<J>,
    stop: &AtomicBool,
    work: impl Fn(J) -> (Vec<J>, Vec<T>) + Sync,
    mut deliver: impl FnMut(Vec<T>),
) {
    let queue = Queue { state: Mutex::new(State { waiting: jobs, busy: 0 }), changed: Condvar::new() };
    let threads = thread::available_parallelism().map_or(1, NonZeroUsize::get).min(MAX_THREADS);
    let (results, ready) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..threads {
            let results = results.clone();
            let (queue, work) = (&queue, &work);
            scope.spawn(move || {
                while let Some((job, turn)) = queue.next(stop) {
                    let (more, found) = work(job);
                    turn.add(more);
                    if !found.is_empty() && results.send(found).is_err() {
                        break;
                    }
                }
            });
        }
        drop(results);
        while let Ok(mut batch) = ready.recv() {
            batch.extend(ready.try_iter().flatten());
            if stop.load(Ordering::Relaxed) {
                break;
            }
            deliver(batch);
        }
    });
}

struct Queue<J> {
    state: Mutex<State<J>>,
    changed: Condvar,
}

struct State<J> {
    waiting: Vec<J>,
    /// Jobs being worked on, any of which may add more.
    busy: usize,
}

/// Held while a job is worked on. Dropping it, even while panicking, lets the
/// other threads carry on.
struct Turn<'a, J> {
    queue: &'a Queue<J>,
}

impl<J> Queue<J> {
    fn lock(&self) -> MutexGuard<'_, State<J>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for a job. `None` when there will be no more.
    fn next(&self, stop: &AtomicBool) -> Option<(J, Turn<'_, J>)> {
        let mut state = self.lock();
        loop {
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            if let Some(job) = state.waiting.pop() {
                state.busy += 1;
                return Some((job, Turn { queue: self }));
            }
            if state.busy == 0 {
                return None;
            }
            state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl<J> Turn<'_, J> {
    fn add(&self, jobs: Vec<J>) {
        self.queue.lock().waiting.extend(jobs);
    }
}

impl<J> Drop for Turn<'_, J> {
    fn drop(&mut self) {
        self.queue.lock().busy -= 1;
        self.queue.changed.notify_all();
    }
}
