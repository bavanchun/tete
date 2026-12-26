//! Showing things on macOS and Linux, through the command each desktop offers.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

use super::ShellError;

#[cfg(target_os = "macos")]
const OPENER: &str = "open";
#[cfg(not(target_os = "macos"))]
const OPENER: &str = "xdg-open";

pub fn open(path: &Path) -> Result<(), ShellError> {
    run([path.as_os_str()])
}

#[cfg(target_os = "macos")]
pub fn reveal(path: &Path) -> Result<(), ShellError> {
    run([OsStr::new("-R"), path.as_os_str()])
}

/// Linux has no common way to select a file, so its folder is opened.
#[cfg(not(target_os = "macos"))]
pub fn reveal(path: &Path) -> Result<(), ShellError> {
    open(path.parent().ok_or(ShellError::Missing)?)
}

pub fn open_uri(_uri: &str) -> Result<(), ShellError> {
    Err(ShellError::Unsupported)
}

fn run<'a>(arguments: impl IntoIterator<Item = &'a OsStr>) -> Result<(), ShellError> {
    let mut child = Command::new(OPENER)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| ShellError::Failed(error.to_string()))?;
    // The command may stay as long as the program it starts, so it is collected
    // on a thread of its own.
    std::thread::spawn(move || child.wait());
    Ok(())
}
