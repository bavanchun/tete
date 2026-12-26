//! How old something is, and how to say it.

use std::time::{Duration, SystemTime};

use chrono::{DateTime, Datelike, Local};
use tete_core::{Lang, Phrase};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// A clock that is a little ahead is normal. More than this is odd.
const CLOCK_SLACK: Duration = DAY;

pub fn days(count: u32) -> Duration {
    DAY * count
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Age {
    Enough,
    /// Old enough from this moment on.
    Soon(SystemTime),
    /// Dated in the future.
    Odd,
    Unknown,
}

impl Age {
    pub fn of(newest: Option<SystemTime>, now: SystemTime, min_days: u32) -> Self {
        let Some(newest) = newest else {
            return Self::Unknown;
        };
        if newest > now + CLOCK_SLACK {
            return Self::Odd;
        }
        let ready = newest + days(min_days);
        if ready <= now { Self::Enough } else { Self::Soon(ready) }
    }

    pub fn enough(self) -> bool {
        self == Self::Enough
    }

    /// The one that keeps a whole group waiting.
    pub fn worst(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            (Self::Odd, _) | (_, Self::Odd) => Self::Odd,
            (Self::Soon(a), Self::Soon(b)) => Self::Soon(a.max(b)),
            (Self::Soon(a), _) | (_, Self::Soon(a)) => Self::Soon(a),
            _ => Self::Enough,
        }
    }
}

/// `02/02` or `2 Feb`.
pub fn day(at: SystemTime) -> Phrase {
    let at: DateTime<Local> = at.into();
    Phrase::with(|lang| {
        let full = lang.date(at);
        match lang {
            Lang::Vi => format!("{:02}/{:02}", at.day(), at.month()),
            Lang::En => full.rsplit_once(' ').map_or(full.clone(), |(day, _)| day.to_owned()),
        }
    })
}

/// `02/02/2027` or `2 Feb 2027`.
pub fn date(at: SystemTime) -> Phrase {
    let at: DateTime<Local> = at.into();
    Phrase::with(|lang| lang.date(at))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: SystemTime = SystemTime::UNIX_EPOCH;

    fn now() -> SystemTime {
        NOW + days(20_000)
    }

    #[test]
    fn a_day_short_is_not_enough() {
        assert_eq!(Age::of(Some(now() - days(7)), now(), 7), Age::Enough);
        assert_eq!(Age::of(Some(now() - days(6)), now(), 7), Age::Soon(now() + days(1)));
    }

    #[test]
    fn the_future_and_the_unknown_are_never_old() {
        assert_eq!(Age::of(Some(now() + days(400)), now(), 0), Age::Odd);
        assert_eq!(Age::of(None, now(), 0), Age::Unknown);
        assert_eq!(Age::Enough.worst(Age::Odd), Age::Odd);
        assert_eq!(Age::Unknown.worst(Age::Enough), Age::Unknown);
    }

    #[test]
    fn days_are_written_the_local_way() {
        let day = day(now());
        assert_eq!(day.vi.len(), 5);
        assert!(day.en.contains(' '));
    }
}
