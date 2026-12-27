//! The list of programs that Windows saw starting.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use tete_core::host::Launch;

/// One line per program: `C:\folder\app.exe|2026-12-25 06:06:45.585`, in UTC.
///
/// The format is undocumented. A single line that reads differently makes the
/// whole list unknown, because it could be the use that nobody would see.
pub fn parse(bytes: &[u8]) -> Option<Vec<Launch>> {
    let text = std::str::from_utf8(bytes).ok()?;
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let (path, at) = line.rsplit_once('|')?;
            Some(Launch { path: PathBuf::from(path), at: time(at.trim())? })
        })
        .collect()
}

fn time(text: &str) -> Option<SystemTime> {
    let (date, clock) = text.split_once(' ')?;
    let [year, month, day] = numbers(date, '-')?;
    let (clock, fraction) = clock.split_once('.').unwrap_or((clock, "0"));
    let [hour, minute, second] = numbers(clock, ':')?;
    let millis = millis(fraction)?;
    // Within these bounds, no sum below can overflow.
    let is_date = (1970..=9999).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day);
    if !is_date || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let days = days_since_1970(year, month, day)?;
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_millis(seconds * 1_000 + millis))
}

/// What follows the point: `5` is half a second. Finer digits are dropped.
fn millis(fraction: &str) -> Option<u64> {
    if fraction.is_empty() || !fraction.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    fraction.bytes().chain(*b"00").take(3).try_fold(0, |sum, digit| Some(sum * 10 + u64::from(digit - b'0')))
}

fn numbers(text: &str, separator: char) -> Option<[u64; 3]> {
    let mut parts = text.split(separator).map(|part| part.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

/// Counts in years that start in March, so that a leap day comes last.
fn days_since_1970(year: u64, month: u64, day: u64) -> Option<u64> {
    const DAYS_FROM_MARCH_OF_YEAR_0: u64 = 719_468;
    let year = if month <= 2 { year.checked_sub(1)? } else { year };
    let month = (month + 9) % 12;
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1;
    days.checked_sub(DAYS_FROM_MARCH_OF_YEAR_0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(text: &str) -> Option<u64> {
        let at = parse(format!("C:\\a.exe|{text}").as_bytes())?.pop()?.at;
        Some(at.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs())
    }

    #[test]
    fn reads_paths_and_times() {
        let list = parse("C:\\Đồ án\\a.exe|2026-12-25 06:06:45.585\r\n\r\n".as_bytes()).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].path, PathBuf::from("C:\\Đồ án\\a.exe"));
        assert_eq!(seconds("1970-01-01 00:00:00.000"), Some(0));
        assert_eq!(seconds("2000-02-29 00:00:01.000"), Some(951_782_401));
        assert_eq!(seconds("2026-12-25 06:06:45.585"), Some(1_798_178_805));
    }

    #[test]
    fn a_fraction_of_a_second_is_read_by_its_place() {
        let millis = |text: &str| {
            let at = parse(format!("C:\\a.exe|1970-01-01 00:00:00{text}").as_bytes())?.pop()?.at;
            Some(at.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_millis())
        };
        assert_eq!(millis(""), Some(0));
        assert_eq!(millis(".5"), Some(500));
        assert_eq!(millis(".05"), Some(50));
        assert_eq!(millis(".585"), Some(585));
        assert_eq!(millis(".5859999"), Some(585));
        for bad in [".", ".+5", ".5x", ".-1"] {
            assert_eq!(millis(bad), None, "{bad}");
        }
    }

    #[test]
    fn impossible_numbers_are_unknown() {
        for bad in [
            "2026-12-25 06:06:60",
            "2026-12-25 06:06:18446744073709551615",
            "18446744073709551615-12-25 06:06:45",
            "100000000000000-12-25 06:06:45",
            "2026-00-01 00:00:00",
            "0000-01-01 00:00:00",
        ] {
            assert_eq!(seconds(bad), None, "{bad}");
        }
    }

    #[test]
    fn one_odd_line_makes_everything_unknown() {
        let good = "C:\\a.exe|2026-12-25 06:06:45.585\n";
        assert!(parse(good.as_bytes()).is_some());
        for bad in ["C:\\b.exe", "C:\\b.exe|yesterday", "C:\\b.exe|2026-13-01 00:00:00.0"] {
            assert!(parse(format!("{good}{bad}\n").as_bytes()).is_none(), "{bad}");
        }
        assert!(parse(&[0xff, 0xfe, 0x41]).is_none());
    }
}
