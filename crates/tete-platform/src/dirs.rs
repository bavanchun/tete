//! Where Tê Tê keeps its own files.

use std::path::PathBuf;

#[cfg(any(windows, target_os = "macos"))]
const FOLDER: &str = "Tete";
#[cfg(not(any(windows, target_os = "macos")))]
const FOLDER: &str = "tete";

/// The folder for the journal and the settings. It is not created here.
pub fn data() -> Option<PathBuf> {
    base().map(|base| base.join(FOLDER))
}

#[cfg(windows)]
fn base() -> Option<PathBuf> {
    absolute("LOCALAPPDATA")
}

#[cfg(target_os = "macos")]
fn base() -> Option<PathBuf> {
    absolute("HOME").map(|home| home.join("Library").join("Application Support"))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn base() -> Option<PathBuf> {
    absolute("XDG_DATA_HOME")
        .or_else(|| absolute("HOME").map(|home| home.join(".local").join("share")))
}

/// A folder named by the environment. A relative value would put the files
/// wherever the program happened to start, so it counts as unknown.
fn absolute(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_folder_is_our_own_inside_an_absolute_one() {
        let data = data();
        assert!(data.as_ref().is_some_and(|path| path.is_absolute()));
        assert!(data.is_some_and(|path| path.ends_with(FOLDER)));
    }
}
