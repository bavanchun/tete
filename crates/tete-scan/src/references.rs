//! Comparing paths, and finding out whether the system still needs one.

use std::path::{MAIN_SEPARATOR, Path};

use tete_core::host::{Need, Reference};
use unicode_normalization::UnicodeNormalization;

/// A path in a form that can be compared. Doubled separators, `.` and `..` are
/// resolved, and composed and decomposed accents are the same. On Windows, case
/// and the direction of the slashes do not matter either.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key(String);

impl Key {
    pub fn new(path: &Path) -> Self {
        let text = path.to_string_lossy();
        if !cfg!(windows) {
            return Self(tidy(&text.nfc().collect::<String>()));
        }
        let folded: String = text.nfc().flat_map(char::to_lowercase).nfc().collect();
        let folded = folded.replace('/', "\\");
        Self(tidy(folded.strip_prefix(r"\\?\").unwrap_or(&folded)))
    }

    /// A drive or the top of everything, not something on it.
    fn is_a_whole_drive(&self) -> bool {
        self.0.is_empty() || is_drive(&self.0)
    }

    /// Is this `other`, or something inside it?
    pub fn within(&self, other: &Self) -> bool {
        self.0.strip_prefix(&other.0).is_some_and(|rest| rest.is_empty() || rest.starts_with(MAIN_SEPARATOR))
    }

    /// Components below `base`, if this path lies strictly inside it.
    pub fn parts_below(&self, base: &Self) -> Option<impl Iterator<Item = &str>> {
        let rest = self.0.strip_prefix(&base.0)?.strip_prefix(MAIN_SEPARATOR)?;
        Some(rest.split(MAIN_SEPARATOR))
    }
}

/// Leaves one separator between two names and none at the end.
fn tidy(text: &str) -> String {
    let start = if cfg!(windows) && text.starts_with(r"\\") {
        // The name of a server follows.
        r"\\"
    } else if text.starts_with(MAIN_SEPARATOR) {
        std::path::MAIN_SEPARATOR_STR
    } else {
        ""
    };
    let mut names: Vec<&str> = Vec::new();
    for name in text.split(MAIN_SEPARATOR) {
        match name {
            "" | "." => {}
            // Above the top there is nothing.
            ".." => drop(names.pop_if(|last| !is_drive(last))),
            name => names.push(name),
        }
    }
    if names.is_empty() {
        return String::new();
    }
    format!("{start}{}", names.join(std::path::MAIN_SEPARATOR_STR))
}

fn is_drive(name: &str) -> bool {
    cfg!(windows) && matches!(name.as_bytes(), [_, b':'])
}

/// Is `path` the same as `folder`, or inside it?
pub fn within(path: &Path, folder: &Path) -> bool {
    Key::new(path).within(&Key::new(folder))
}

/// Every place that installers, services, tasks and shortcuts point at.
pub struct References(Vec<(Key, Need)>);

impl References {
    pub fn new(references: &[Reference]) -> Self {
        let mut keys: Vec<(Key, Need)> = references
            .iter()
            .map(|to| (Key::new(&to.path), to.need))
            .filter(|(key, _)| !key.is_a_whole_drive())
            .collect();
        keys.sort_unstable();
        keys.dedup();
        Self(keys)
    }

    /// Does anything point at `path`, into it, or at a folder around it?
    /// Matches the cleaner's strict check so a finding is never offered as
    /// unreferenced if the cleaner would refuse it.
    pub fn point_at(&self, path: &Path, _root: &Path) -> bool {
        self.need(path).is_some()
    }

    /// The most that anything which points at `path` needs it for.
    pub fn need(&self, path: &Path) -> Option<Need> {
        let path = Key::new(path);
        let to_it = self.0.iter().filter(|(to, _)| to.within(&path) || path.within(to));
        to_it.map(|(_, need)| *need).max()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn path(parts: &[&str]) -> PathBuf {
        let start = if cfg!(windows) { r"C:\" } else { "/" };
        parts.iter().fold(PathBuf::from(start), |path, part| path.join(part))
    }

    fn used(paths: &[PathBuf]) -> References {
        let to = |path: &PathBuf| Reference { path: path.clone(), need: Need::Use };
        References::new(&paths.iter().map(to).collect::<Vec<_>>())
    }

    #[test]
    fn the_strongest_need_counts() {
        let to = |parts: &[&str], need| Reference { path: path(parts), need };
        let references = References::new(&[
            to(&["temp", "a"], Need::Repair),
            to(&["temp", "b"], Need::Use),
            to(&["temp", "b", "x64"], Need::Repair),
            to(&["temp", "c", "tool.exe"], Need::Use),
            to(&["temp", "c", "tool.exe"], Need::Repair),
        ]);
        let need = |name: &str| references.need(&path(&["temp", name]));
        assert_eq!(need("a"), Some(Need::Repair));
        assert_eq!((need("b"), need("c")), (Some(Need::Use), Some(Need::Use)));
        assert_eq!(need("d"), None);
    }

    #[test]
    fn a_pointer_into_or_at_a_folder_counts() {
        let root = path(&["temp"]);
        let references = used(&[path(&["temp", "{GUID}", "x64", "RVT"])]);
        assert!(references.point_at(&path(&["temp", "{GUID}"]), &root));
        assert!(references.point_at(&path(&["temp", "{GUID}", "x64", "RVT", "a.cab"]), &root));
        assert!(!references.point_at(&path(&["temp", "{GUID}2"]), &root));
    }

    #[test]
    fn a_pointer_at_the_root_holds_everything_below_it() {
        let root = path(&["temp"]);
        let references = used(std::slice::from_ref(&root));
        assert!(references.point_at(&path(&["temp", "setup.MSI"]), &root));
        assert!(references.point_at(&path(&["temp", "wct1.tmp"]), &root));
        assert!(!references.point_at(&path(&["other", "wct1.tmp"]), &root));
    }

    #[test]
    fn the_same_place_has_one_key() {
        let key = |text: &str| Key::new(Path::new(text));
        let start = if cfg!(windows) { "C:/" } else { "/" };
        let at = |inner: &str| key(&format!("{start}{inner}"));
        assert_eq!(at("temp/sub/../pkg/setup.msi"), at("temp/pkg/setup.msi"));
        assert_eq!(at("../../temp"), at("temp"));
        assert_eq!(at("temp//pkg/./a/"), at("temp/pkg/a"));
        assert_eq!(at("B\u{1ea3}n v\u{1ebd}"), at("Ba\u{309}n ve\u{303}"));
        assert_ne!(at("temp"), at("temp2"));
        assert!(at("temp//pkg").within(&at("")));
    }

    #[test]
    fn a_pointer_spelled_differently_still_counts() {
        let root = path(&["temp"]);
        let odd = path(&["temp", "sub", "..", "Ba\u{309}n ve\u{303}", "setup.msi"]);
        let references = used(&[odd]);
        assert!(references.point_at(&path(&["temp", "B\u{1ea3}n v\u{1ebd}"]), &root));
        assert!(!references.point_at(&path(&["temp", "sub"]), &root));
    }

    /// A shortcut to a drive says nothing about the files on it.
    #[test]
    fn a_pointer_at_a_whole_drive_holds_nothing() {
        let root = path(&["temp"]);
        let references = used(&[path(&[]), path(&["temp", "..", ""])]);
        assert!(!references.point_at(&path(&["temp", "a.tmp"]), &root));
    }

    #[cfg(windows)]
    #[test]
    fn a_network_place_is_not_a_drive() {
        let share = Path::new(r"\\server\share\a");
        assert!(within(share, Path::new(r"\\SERVER\share")));
        assert!(!within(share, Path::new(r"server\share")));
    }

    #[cfg(windows)]
    #[test]
    fn case_and_slashes_do_not_matter() {
        assert!(within(Path::new(r"c:/USERS/a/Temp/x"), Path::new(r"C:\Users\A\temp\")));
        assert!(!within(Path::new(r"C:\Tempest"), Path::new(r"C:\Temp")));
    }
}
