//! Hands a file, a folder or a settings page to the system to show.

#[cfg(not(windows))]
mod portable;
#[cfg(windows)]
mod win32;

#[cfg(not(windows))]
use portable as system;
#[cfg(windows)]
use win32 as system;

use std::fmt;
use std::path::Path;

/// The pages of the system that may be opened. Nothing else is, because an
/// address can start any program that registered for it.
const SETTINGS_PREFIX: &str = "ms-settings:";
const RECYCLE_BIN: &str = "shell:RecycleBinFolder";

/// Why nothing was shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellError {
    /// There is nothing at this path, or the path is not absolute.
    Missing,
    /// The address is not one of those that may be opened.
    NotAllowed,
    /// This system cannot show it.
    Unsupported,
    /// The system refused.
    Failed(String),
}

impl fmt::Display for ShellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("there is nothing at this path"),
            Self::NotAllowed => f.write_str("this address may not be opened"),
            Self::Unsupported => f.write_str("this system cannot show it"),
            Self::Failed(why) => write!(f, "it could not be shown: {why}"),
        }
    }
}

impl std::error::Error for ShellError {}

/// Opens a file or folder with the program that belongs to it. A program file
/// is thereby started.
pub fn open(path: &Path) -> Result<(), ShellError> {
    check(path)?;
    system::open(path)
}

/// Shows a file selected in its folder. A folder is just opened.
pub fn reveal(path: &Path) -> Result<(), ShellError> {
    check(path)?;
    if path.is_dir() {
        system::open(path)
    } else {
        system::reveal(path)
    }
}

/// Opens a settings page or the Recycle Bin.
pub fn open_uri(uri: &str) -> Result<(), ShellError> {
    if !allowed(uri) {
        return Err(ShellError::NotAllowed);
    }
    system::open_uri(uri)
}

/// A relative name could mean something else to the system than it does here.
fn check(path: &Path) -> Result<(), ShellError> {
    if path.is_absolute() && path.exists() {
        Ok(())
    } else {
        Err(ShellError::Missing)
    }
}

fn allowed(uri: &str) -> bool {
    uri.starts_with(SETTINGS_PREFIX) || uri == RECYCLE_BIN
}

#[cfg(test)]
mod tests {
    use super::*;

    // Only refusals are tried: a success would put a window on the screen.

    #[test]
    fn only_settings_pages_and_the_recycle_bin_are_allowed() {
        assert!(allowed("ms-settings:startupapps"));
        assert!(allowed("shell:RecycleBinFolder"));
        for uri in [
            "https://example.com",
            "file:///C:/a.exe",
            "shell:Startup",
            "shell:RecycleBinFolder\\x",
            "ms-settings",
            "",
        ] {
            assert!(!allowed(uri), "{uri}");
            assert_eq!(open_uri(uri), Err(ShellError::NotAllowed));
        }
    }

    #[test]
    fn a_path_must_be_absolute_and_there() {
        let gone = std::env::temp_dir().join("tete-test-nothing-here");
        for path in [Path::new("Cargo.toml"), &gone] {
            assert_eq!(open(path), Err(ShellError::Missing));
            assert_eq!(reveal(path), Err(ShellError::Missing));
        }
    }
}
