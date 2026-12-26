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
            Some(Launch {
                path: PathBuf::from(path),
                at: time(at.trim())?,
            })
        })
        .collect()
}

fn time(text: &str) -> Option<SystemTime> {
    let (date, clock) = text.split_once(' ')?;
    let [year, month, day] = numbers(date, '-')?;
    let (clock, millis) = clock.split_once('.').unwrap_or((clock, "0"));
    let [hour, minute, second] = numbers(clock, ':')?;
    let millis: u64 = millis.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    let days = days_since_1970(year, month, day)?;
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_millis(seconds * 1_000 + millis))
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
    fn one_odd_line_makes_everything_unknown() {
        let good = "C:\\a.exe|2026-12-25 06:06:45.585\n";
        assert!(parse(good.as_bytes()).is_some());
        for bad in ["C:\\b.exe", "C:\\b.exe|yesterday", "C:\\b.exe|2026-13-01 00:00:00.0"] {
            assert!(parse(format!("{good}{bad}\n").as_bytes()).is_none(), "{bad}");
        }
        assert!(parse(&[0xff, 0xfe, 0x41]).is_none());
    }
}
