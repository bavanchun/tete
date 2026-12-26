//! The value in which Windows remembers that a startup entry was switched off.
//!
//! Twelve bytes: a state, three zeros, and the time of switching off. The state
//! is even when the entry is on and odd when it is off.

use std::time::{Duration, UNIX_EPOCH};

const LENGTH: usize = 12;

/// A value in one of the forms that are known. Nothing else is rewritten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Approval([u8; LENGTH]);

impl Approval {
    pub fn read(data: &[u8]) -> Option<Self> {
        let bytes: [u8; LENGTH] = data.try_into().ok()?;
        (matches!(bytes[0], 1 | 2 | 3 | 6 | 7) && bytes[1..4] == [0; 3]).then_some(Self(bytes))
    }

    pub fn enabled(self) -> bool {
        self.0[0].is_multiple_of(2)
    }

    /// The value that puts an entry into the wanted state, staying in the
    /// family (2 and 3, or 6 and 7) that `previous` was in.
    pub fn switched(previous: Option<Self>, enabled: bool, now: Duration) -> [u8; LENGTH] {
        let on: u8 = match previous {
            Some(Self([6 | 7, ..])) => 6,
            _ => 2,
        };
        let mut value = [0; LENGTH];
        if enabled {
            value[0] = on;
        } else {
            value[0] = on + 1;
            value[4..].copy_from_slice(&file_time(now).to_le_bytes());
        }
        value
    }
}

/// The time since 1970 as Windows counts it: 100 ns steps since 1601.
fn file_time(since_unix_epoch: Duration) -> u64 {
    const UNIX_EPOCH_IN_FILE_TIME: u64 = 116_444_736_000_000_000;
    let steps = u64::try_from(since_unix_epoch.as_nanos() / 100).unwrap_or(0);
    UNIX_EPOCH_IN_FILE_TIME.saturating_add(steps)
}

/// The time now, for the value that records it.
pub fn now() -> Duration {
    UNIX_EPOCH.elapsed().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFF: [u8; 12] = [3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
    const ON: [u8; 12] = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

    #[test]
    fn an_even_state_is_on() {
        assert!(Approval::read(&ON).is_some_and(Approval::enabled));
        assert!(Approval::read(&OFF).is_some_and(|value| !value.enabled()));
    }

    #[test]
    fn other_forms_are_not_read() {
        assert_eq!(Approval::read(&ON[..8]), None);
        assert_eq!(Approval::read(&[9; 12]), None);
        assert_eq!(Approval::read(&[2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None);
        assert_eq!(Approval::read(&[]), None);
    }

    #[test]
    fn switching_off_records_when() {
        let value = Approval::switched(None, false, Duration::from_secs(1));
        assert_eq!(value[..4], [3, 0, 0, 0]);
        let time = u64::from_le_bytes([
            value[4], value[5], value[6], value[7], value[8], value[9], value[10], value[11],
        ]);
        assert_eq!(time, 116_444_736_010_000_000);
    }

    #[test]
    fn switching_on_clears_the_time() {
        let now = Duration::from_secs(1);
        assert_eq!(Approval::switched(Approval::read(&OFF), true, now), ON);
        let other = Approval::read(&[7, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1]);
        assert_eq!(Approval::switched(other, true, now)[0], 6);
        assert_eq!(Approval::switched(other, false, now)[0], 7);
    }
}
