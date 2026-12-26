//! Comparing paths, and finding out whether the system still needs one.

use std::path::{MAIN_SEPARATOR, Path, PathBuf};

/// Files that an installer looks for by folder, not by name.
const PACKAGES: [&str; 5] = ["msi", "msp", "mst", "cab", "exe"];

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

    /// Does anything point at `path`, into it, or at a folder around it that
    /// still lies inside `root`?
    ///
    /// A pointer at `root` itself, such as the temporary folder, only says that
    /// some install package is in there. It holds packages back, nothing else.
    pub fn point_at(&self, path: &Path, root: &Path) -> bool {
        let package = path.extension().is_some_and(|e| PACKAGES.iter().any(|p| e.eq_ignore_ascii_case(p)));
        let path = Key::new(path);
        let root = Key::new(root);
        self.0.iter().any(|reference| {
            reference.within(&path)
                || (path.within(reference) && reference.within(&root) && (*reference != root || package))
        })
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
    fn a_pointer_at_the_root_only_holds_packages() {
        let root = path(&["temp"]);
        let references = References::new(&[root.clone(), path(&[])]);
        assert!(references.point_at(&path(&["temp", "setup.MSI"]), &root));
        assert!(!references.point_at(&path(&["temp", "wct1.tmp"]), &root));
    }

    #[cfg(windows)]
    #[test]
    fn case_and_slashes_do_not_matter() {
        assert!(within(Path::new(r"c:/USERS/a/Temp/x"), Path::new(r"C:\Users\A\temp\")));
        assert!(!within(Path::new(r"C:\Tempest"), Path::new(r"C:\Temp")));
    }
}
