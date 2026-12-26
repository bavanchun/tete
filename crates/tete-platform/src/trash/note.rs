//! The `$I…` file that Windows keeps beside every recycled item.

use std::path::{Path, PathBuf};

/// Reads where the item came from. `None` for anything but the two known
/// versions of the format.
pub fn original(bytes: &[u8]) -> Option<PathBuf> {
    // Version, size and time of deletion, eight bytes each.
    const HEADER: usize = 24;
    let version = u64::from_le_bytes(*bytes.first_chunk()?);
    let name = match version {
        // Windows Vista to 8.1: a fixed field.
        1 => bytes.get(HEADER..)?,
        // Since Windows 10: a length that counts the terminator, then the name.
        2 => {
            let rest = bytes.get(HEADER..)?;
            let length = u32::from_le_bytes(*rest.first_chunk()?) as usize;
            rest.get(4..)?.get(..length.checked_mul(2)?)?
        }
        _ => return None,
    };
    let units: Vec<u16> = name
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    let name = String::from_utf16(&units).ok()?;
    // Long paths are noted in their literal form.
    let name = name.strip_prefix(r"\\?\").unwrap_or(&name);
    (!name.is_empty()).then(|| PathBuf::from(name))
}

/// The shell may write a path with other capitals than it was asked with.
pub fn names(bytes: &[u8], path: &Path) -> bool {
    let lower = |path: &Path| path.to_str().map(str::to_lowercase);
    original(bytes).is_some_and(|noted| lower(&noted).is_some() && lower(&noted) == lower(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = "D:\\Đồ án\\a.txt";

    fn note(version: u64, path: &str) -> Vec<u8> {
        let mut bytes = [version.to_le_bytes(), [0; 8], [0; 8]].concat();
        let units: Vec<u16> = path.encode_utf16().chain([0]).collect();
        if version == 2 {
            bytes.extend((units.len() as u32).to_le_bytes());
        }
        bytes.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
        bytes
    }

    #[test]
    fn reads_both_versions() {
        for version in [1, 2] {
            assert_eq!(original(&note(version, PATH)), Some(PathBuf::from(PATH)));
        }
        let long = format!(r"\\?\{PATH}");
        assert_eq!(original(&note(2, &long)), Some(PathBuf::from(PATH)));
    }

    #[test]
    fn capitals_do_not_matter_but_names_do() {
        assert!(names(&note(2, PATH), Path::new("d:\\đồ ÁN\\A.TXT")));
        assert!(!names(&note(2, PATH), Path::new("D:\\Đồ án\\b.txt")));
    }

    #[test]
    fn damaged_notes_are_not_guessed() {
        let good = note(2, PATH);
        assert_eq!(original(&good[..good.len() - 4]), None);
        assert_eq!(original(&good[..10]), None);
        assert_eq!(original(&[]), None);
        assert_eq!(original(&note(3, PATH)), None);
        assert_eq!(original(&note(2, "")), None);
    }
}
