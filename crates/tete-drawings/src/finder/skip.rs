//! What the search leaves alone. All names here are in lower case.

use std::collections::HashSet;
use std::fs::Metadata;

/// Never hold drawings of the user, wherever they are.
const ANYWHERE: [&str; 4] = ["$recycle.bin", "appdata", "node_modules", ".git"];
/// The system's own, but only at the top of a drive: a project folder may well
/// be called "Windows".
const AT_DRIVE_ROOT: [&str; 4] = ["windows", "program files", "program files (x86)", "programdata"];
/// Files that Revit keeps a `_backup` folder for.
const MODELS: [&str; 3] = [".rvt", ".rfa", ".rte"];

const HIDDEN: u32 = 0x2;
const SYSTEM: u32 = 0x4;
const OFFLINE: u32 = 0x1000;
const RECALL_ON_OPEN: u32 = 0x4_0000;
const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;

pub(super) fn folder(name: &str, metadata: &Metadata, at_drive_root: bool) -> bool {
    ANYWHERE.contains(&name)
        || (at_drive_root && AT_DRIVE_ROOT.contains(&name))
        || hidden_system(attributes(metadata))
}

/// A file whose content is in the cloud rather than on this computer.
pub(super) fn placeholder(metadata: &Metadata) -> bool {
    in_the_cloud(attributes(metadata))
}

pub(super) fn is_model(name: &str) -> bool {
    MODELS.iter().any(|extension| name.ends_with(extension))
}

/// Revit keeps the working parts of a shared model in `<model>_backup`.
pub(super) fn revit_backups(folder: &str, files: &HashSet<&str>) -> bool {
    folder.strip_suffix("_backup").is_some_and(|model| {
        MODELS.iter().any(|extension| files.contains(format!("{model}{extension}").as_str()))
    })
}

/// `name.0001.rvt` is a numbered copy of `name.rvt`.
pub(super) fn main_of_backup(name: &str) -> Option<String> {
    let (main, number) = name.strip_suffix(".rvt")?.rsplit_once('.')?;
    let numbered = number.len() == 4 && number.bytes().all(|b| b.is_ascii_digit());
    (numbered && !main.is_empty()).then(|| format!("{main}.rvt"))
}

fn hidden_system(attributes: u32) -> bool {
    attributes & (HIDDEN | SYSTEM) == HIDDEN | SYSTEM
}

fn in_the_cloud(attributes: u32) -> bool {
    attributes & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}

#[cfg(windows)]
fn attributes(metadata: &Metadata) -> u32 {
    std::os::windows::fs::MetadataExt::file_attributes(metadata)
}

/// Other systems have no such attributes.
#[cfg(not(windows))]
fn attributes(_: &Metadata) -> u32 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_system_folders_need_both_marks() {
        assert!(hidden_system(HIDDEN | SYSTEM | 0x10));
        assert!(!hidden_system(HIDDEN | 0x10));
        // Folders with a custom icon carry the system mark alone.
        assert!(!hidden_system(SYSTEM | 0x10));
    }

    #[test]
    fn cloud_placeholders_are_told_from_local_files() {
        for attributes in [OFFLINE, RECALL_ON_OPEN, RECALL_ON_DATA_ACCESS | 0x20] {
            assert!(in_the_cloud(attributes));
        }
        // An archived file that is pinned to this computer.
        assert!(!in_the_cloud(0x20 | 0x8_0000));
    }

    #[test]
    fn numbered_copies_have_four_digits() {
        assert_eq!(main_of_backup("a.b.0012.rvt").as_deref(), Some("a.b.rvt"));
        for name in ["a.rvt", "a.001.rvt", "a.00012.rvt", "a.000a.rvt", ".0001.rvt", "a.0001.dwg"] {
            assert_eq!(main_of_backup(name), None, "{name}");
        }
    }
}
