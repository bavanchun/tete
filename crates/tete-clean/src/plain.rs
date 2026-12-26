//! Paths that mean exactly what they say.

use std::path::{Component, Path, PathBuf};

/// The longest path that Explorer and its Recycle Bin handle everywhere,
/// without the terminator.
const LONGEST: usize = 259;

/// An absolute path on a local drive, made of ordinary names only.
pub fn is_plain(path: &Path) -> bool {
    path.to_str().is_some_and(is_plain_text)
        && path.is_absolute()
        && path.components().skip(1).all(|part| {
            matches!(part, Component::RootDir)
                || matches!(part, Component::Normal(name)
                    if name.to_str().is_some_and(is_plain_name))
        })
}

/// A name that no part of the system reads as something else.
pub fn is_plain_name(name: &str) -> bool {
    if cfg!(windows) {
        is_plain_windows_name(name)
    } else {
        !name.is_empty() && !name.contains(['/', '\0', '\n'])
    }
}

pub fn is_too_long(path: &Path) -> bool {
    path.to_string_lossy().encode_utf16().count() > LONGEST
}

/// The form of a plain path that Windows takes literally at any length.
pub fn literal(path: &Path) -> PathBuf {
    if cfg!(windows) {
        let mut text = std::ffi::OsString::from(r"\\?\");
        text.push(path);
        PathBuf::from(text)
    } else {
        path.to_path_buf()
    }
}

/// `Path` tidies up what it is given, so the raw text is checked as well.
fn is_plain_text(text: &str) -> bool {
    if cfg!(windows) {
        is_plain_windows_text(text)
    } else {
        !text.split('/').any(|part| part == "." || part == "..")
    }
}

/// Only `X:\…`: no network, no device, no `\\?\`, no other data stream.
fn is_plain_windows_text(text: &str) -> bool {
    let Some((drive, rest)) = text.split_once(":\\") else {
        return false;
    };
    let is_letter = matches!(drive.as_bytes(), [letter] if letter.is_ascii_alphabetic());
    is_letter && (rest.is_empty() || rest.split('\\').all(is_plain_windows_name))
}

fn is_plain_windows_name(name: &str) -> bool {
    !name.is_empty()
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && !is_device(name)
}

/// `CON`, `nul.txt`, `COM1`: names that Windows takes for devices.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_ascii_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|port| {
        stem.strip_prefix(port).is_some_and(|number| {
            let mut digits = number.chars();
            matches!(digits.next(), Some('0'..='9' | '¹' | '²' | '³')) && digits.next().is_none()
        })
    });
    numbered || ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_paths_are_plain() {
        for text in [r"C:\a", r"c:\Đồ án\Bản vẽ 01.txt", r"D:\a.b\.cache\~x", r"C:\a\COM10\console", r"C:\"]
        {
            assert!(is_plain_windows_text(text), "{text}");
        }
    }

    #[test]
    fn paths_with_a_double_meaning_are_not() {
        for text in [
            "",
            "a",
            r"C:a",
            r"\a",
            r"\\server\share\a",
            r"\\?\C:\a",
            r"\\.\C:\a",
            r"\\?\GLOBALROOT\Device\a",
            r"C:\a\..\b",
            r"C:\a\.\b",
            r"C:\a\\b",
            r"C:\a\",
            r"C:\a/b",
            r"C:\a.",
            r"C:\a. \b",
            r"C:\a ",
            r"C:\a:stream",
            r"C:\a\NUL",
            r"C:\a\con.txt",
            r"C:\a\lpt1 .x",
            r"C:\a*",
            "C:\\a\u{1}",
            "C:\\a\nb",
            r"1:\a",
            r"CC:\a",
        ] {
            assert!(!is_plain_windows_text(text), "{text}");
        }
    }

    #[test]
    fn length_is_counted_the_way_windows_does() {
        assert!(!is_too_long(Path::new(&"ế".repeat(259))));
        assert!(is_too_long(Path::new(&"a".repeat(260))));
        // Outside the basic plane a character takes two units.
        assert!(is_too_long(Path::new(&"😀".repeat(130))));
    }

    #[test]
    fn relative_paths_are_never_plain() {
        assert!(!is_plain(Path::new("a")));
        assert!(!is_plain(Path::new("../a")));
        assert!(is_plain(&std::env::temp_dir().join("a")));
        assert!(!is_plain(&std::env::temp_dir().join("a").join("..").join("b")));
    }
}
