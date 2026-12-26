//! Comparing paths, and finding out whether the system still needs one.

use std::path::{MAIN_SEPARATOR, Path, PathBuf};

/// A path in a form that can be compared: on Windows, case and the direction
/// of the slashes do not matter.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key(String);

impl Key {
    pub fn new(path: &Path) -> Self {
        let text = path.to_string_lossy();
        let text = if cfg!(windows) {
            let text = text.replace('/', "\\").to_lowercase();
            text.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(text)
        } else {
            text.into_owned()
        };
        Self(text.trim_end_matches(MAIN_SEPARATOR).to_owned())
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

/// Is `path` the same as `folder`, or inside it?
pub fn within(path: &Path, folder: &Path) -> bool {
    Key::new(path).within(&Key::new(folder))
}

/// Every place that installers, services, tasks and shortcuts point at.
pub struct References(Vec<Key>);

impl References {
    pub fn new(paths: &[PathBuf]) -> Self {
        let mut keys: Vec<Key> =
            paths.iter().map(|path| Key::new(path)).filter(|key| !key.0.is_empty()).collect();
        keys.sort_unstable();
        keys.dedup();
        Self(keys)
    }

    /// Does anything point at `path`, into it, or at a folder around it?
    /// Matches the cleaner's strict check so a finding is never offered as
    /// unreferenced if the cleaner would refuse it.
    pub fn point_at(&self, path: &Path, _root: &Path) -> bool {
        let path = Key::new(path);
        self.0.iter().any(|reference| reference.within(&path) || path.within(reference))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(parts: &[&str]) -> PathBuf {
        let start = if cfg!(windows) { r"C:\" } else { "/" };
        parts.iter().fold(PathBuf::from(start), |path, part| path.join(part))
    }

    #[test]
    fn a_pointer_into_or_at_a_folder_counts() {
        let root = path(&["temp"]);
        let references = References::new(&[path(&["temp", "{GUID}", "x64", "RVT"])]);
        assert!(references.point_at(&path(&["temp", "{GUID}"]), &root));
        assert!(references.point_at(&path(&["temp", "{GUID}", "x64", "RVT", "a.cab"]), &root));
        assert!(!references.point_at(&path(&["temp", "{GUID}2"]), &root));
    }

    #[test]
    fn a_pointer_at_the_root_holds_everything_below_it() {
        let root = path(&["temp"]);
        let references = References::new(std::slice::from_ref(&root));
        assert!(references.point_at(&path(&["temp", "setup.MSI"]), &root));
        assert!(references.point_at(&path(&["temp", "wct1.tmp"]), &root));
        assert!(!references.point_at(&path(&["other", "wct1.tmp"]), &root));
    }

    #[cfg(windows)]
    #[test]
    fn case_and_slashes_do_not_matter() {
        assert!(within(Path::new(r"c:/USERS/a/Temp/x"), Path::new(r"C:\Users\A\temp\")));
        assert!(!within(Path::new(r"C:\Tempest"), Path::new(r"C:\Temp")));
    }
}
