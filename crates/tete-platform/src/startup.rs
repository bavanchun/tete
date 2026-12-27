//! Programs that open together with the PC.
//!
//! Only Windows is supported. Elsewhere the list is empty and nothing can be
//! switched.

#[cfg(windows)]
mod approved;
#[cfg(windows)]
mod command;
#[cfg(windows)]
mod entry;
#[cfg(windows)]
mod known;
#[cfg(windows)]
mod task_xml;
#[cfg(windows)]
mod win32;

use std::fmt;

use tete_core::StartupApp;

/// What became of an entry that was to be switched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switched {
    Changed,
    /// It was like this already, so nothing was written.
    AsBefore,
}

/// Why an entry was not switched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupError {
    /// There is no such entry any more.
    NotFound,
    /// It belongs to the whole PC and is changed on the system's own page.
    NotSwitchable,
    /// The system recorded its state in a form that is not known, so the record
    /// is left alone.
    UnknownFormat,
    /// This system is not supported yet.
    Unsupported,
    /// The system refused.
    Failed(String),
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("there is no such startup entry"),
            Self::NotSwitchable => f.write_str("this entry is not switched here"),
            Self::UnknownFormat => f.write_str("the state of this entry has an unknown form"),
            Self::Unsupported => f.write_str("startup entries are not supported on this system"),
            Self::Failed(why) => write!(f, "the entry could not be switched: {why}"),
        }
    }
}

impl std::error::Error for StartupError {}

/// Everything found. A place that cannot be read adds nothing.
#[cfg(windows)]
pub fn list() -> Vec<StartupApp> {
    win32::list(&win32::Places::real())
}

#[cfg(not(windows))]
pub fn list() -> Vec<StartupApp> {
    Vec::new()
}

/// Turns an entry on or off. Only entries whose switch is
/// [`tete_core::Switch::Here`] can be, and the entry itself stays as it is.
#[cfg(windows)]
pub fn set(id: &str, enabled: bool) -> Result<Switched, StartupError> {
    win32::set(&win32::Places::real(), id, enabled)
}

#[cfg(not(windows))]
pub fn set(_id: &str, _enabled: bool) -> Result<Switched, StartupError> {
    Err(StartupError::Unsupported)
}
