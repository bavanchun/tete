//! Answers about the whole system, which are too slow to ask per file.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How old such an answer may be. Reading all references takes a quarter of a
/// second, and a run may have hundreds of targets. An answer from the scan is
/// never used, and what concerns the target itself is always asked anew.
/// The final look before a move asks all of them anew.
pub const LIMIT: Duration = Duration::from_secs(1);

/// The last answer, asked again once it is older than the limit.
pub struct Recent<T> {
    limit: Duration,
    last: RefCell<Option<(Instant, Rc<T>)>>,
}

impl<T> Recent<T> {
    pub fn new(limit: Duration) -> Self {
        Self { limit, last: RefCell::new(None) }
    }

    pub fn get(&self, ask: impl FnOnce() -> T) -> Rc<T> {
        let mut last = self.last.borrow_mut();
        if let Some((at, answer)) = last.as_ref()
            && at.elapsed() < self.limit
        {
            return Rc::clone(answer);
        }
        // The age counts from before the question.
        let at = Instant::now();
        let answer = Rc::new(ask());
        *last = Some((at, Rc::clone(&answer)));
        answer
    }

    /// Forgets the last answer so the next call asks the system anew.
    pub fn clear(&self) {
        *self.last.borrow_mut() = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_answer_is_asked_again() {
        let recent = Recent::new(Duration::from_millis(20));
        assert_eq!(*recent.get(|| 1), 1);
        assert_eq!(*recent.get(|| 2), 1);
        std::thread::sleep(Duration::from_millis(25));
        assert_eq!(*recent.get(|| 3), 3);
        recent.clear();
        assert_eq!(*recent.get(|| 4), 4);
        let never = Recent::new(Duration::ZERO);
        assert_eq!((*never.get(|| 1), *never.get(|| 2)), (1, 2));
    }
}
