//! Spreading work over a few threads, with a way to stop it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

const MOST_WORKERS: usize = 8;
/// Below this many jobs, starting threads costs more than it saves.
const NOT_WORTH_SHARING: usize = 24;

/// A lock that stays usable if another thread died while holding it. Everything
/// guarded this way is a plain sum or list, so there is no broken state.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn workers() -> usize {
    thread::available_parallelism().map_or(1, |n| n.get().min(MOST_WORKERS))
}

struct Queue<J> {
    jobs: Vec<J>,
    busy: usize,
}

/// Runs `work` on every job and on every job those lead to.
pub fn crawl<J: Send>(stop: &AtomicBool, first: Vec<J>, work: &(dyn Fn(J) -> Vec<J> + Sync)) {
    let mut jobs = first;
    for _ in 0..NOT_WORTH_SHARING {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let Some(job) = jobs.pop() else { return };
        jobs.extend(work(job));
    }

    let queue = Mutex::new(Queue { jobs, busy: 0 });
    let changed = Condvar::new();
    let run = || {
        while let Some(job) = take(&queue, &changed, stop) {
            let more = work(job);
            let mut queue = lock(&queue);
            queue.jobs.extend(more);
            queue.busy -= 1;
            drop(queue);
            changed.notify_all();
        }
        changed.notify_all();
    };
    thread::scope(|threads| {
        for _ in 1..workers() {
            threads.spawn(run);
        }
        run();
    });
}

/// The next job, or `None` once nobody can produce another one.
fn take<J>(queue: &Mutex<Queue<J>>, changed: &Condvar, stop: &AtomicBool) -> Option<J> {
    let mut queue = lock(queue);
    loop {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        if let Some(job) = queue.jobs.pop() {
            queue.busy += 1;
            return Some(job);
        }
        if queue.busy == 0 {
            return None;
        }
        queue = changed.wait(queue).unwrap_or_else(PoisonError::into_inner);
    }
}

/// Applies `work` to each item, in no particular order. What was not reached
/// before a stop is `None`.
pub fn each<T: Sync, R: Send>(
    stop: &AtomicBool,
    items: &[T],
    work: &(dyn Fn(&T) -> R + Sync),
) -> Vec<Option<R>> {
    let results: Vec<Mutex<Option<R>>> = items.iter().map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let run = || {
        while !stop.load(Ordering::Relaxed) {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let (Some(item), Some(slot)) = (items.get(index), results.get(index)) else {
                return;
            };
            *lock(slot) = Some(work(item));
        }
    };
    thread::scope(|threads| {
        for _ in 1..workers().min(items.len()) {
            threads.spawn(run);
        }
        run();
    });
    results.into_iter().map(|slot| slot.into_inner().unwrap_or_else(PoisonError::into_inner)).collect()
}
