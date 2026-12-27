//! What the name of a file says about whether anybody could miss it.
//!
//! These lists name what is known. Whatever is not on them counts as something
//! that may be the only copy left.

use std::ffi::OsStr;
use std::path::Path;

/// Scratch files, logs, event traces and memory dumps of crashed programs.
/// Programs write them for themselves, and nobody opens them to work on.
const THROWAWAY: [&str; 6] = [TMP, "log", "etl", "dmp", "mdmp", "hdmp"];

const TMP: &str = "tmp";

/// Programs and the packages they are installed from. In a folder that a setup
/// unpacked, they came out of that setup.
const PROGRAM_PARTS: [&str; 10] = ["exe", "dll", "pyd", "ocx", "sys", "msi", "msp", "cab", "crx", "crx3"];

fn is_one_of(extension: &OsStr, list: &[&str]) -> bool {
    list.iter().any(|item| extension.eq_ignore_ascii_case(item))
}

/// Is this surely of no use to a person?
///
/// `plan.dwg.tmp` is not: programs write such a file beside the real one while
/// they save, and after a crash it may be all that is left.
pub fn throwaway(file: &Path) -> bool {
    file.extension().is_some_and(|extension| {
        let copy = is_one_of(extension, &[TMP]) && has_inner_extension(file);
        is_one_of(extension, &THROWAWAY) && !copy
    })
}

fn has_inner_extension(file: &Path) -> bool {
    file.file_stem().is_some_and(|stem| Path::new(stem).extension().is_some())
}

/// Is this something that a setup unpacks for itself, or throwaway?
pub fn scratch(file: &Path) -> bool {
    throwaway(file) || file.extension().is_some_and(|extension| is_one_of(extension, &PROGRAM_PARTS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_kinds_are_throwaway() {
        for name in ["wct1.tmp", "a.TMP", "setup.log", "app-1.2.log", "x.etl", "app.exe.42.dmp", "đ.mdmp"] {
            assert!(throwaway(Path::new(name)), "{name}");
        }
        for name in ["a", ".tmp", "tmp", "a.csv", "a.tmp.kdbx", "a.kdbx.tmp", "a.logs", "a.exe", "a."] {
            assert!(!throwaway(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn program_parts_are_scratch_and_data_is_not() {
        for name in ["Setup.EXE", "a.dll", "a.cab", "a.tmp"] {
            assert!(scratch(Path::new(name)), "{name}");
        }
        for name in ["a", "a.pem", "a.json", "a.db", "a.dll.txt"] {
            assert!(!scratch(Path::new(name)), "{name}");
        }
    }
}
