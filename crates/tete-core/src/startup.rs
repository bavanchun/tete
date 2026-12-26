//! Programs that open together with the PC.

use crate::text::Phrase;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    User,
    Machine,
}

/// What Tê Tê may do about an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// Can be turned on and off here, and undone.
    Here,
    /// Belongs to the whole PC, so it is changed on the system's own page.
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupApp {
    /// Stable, unique, meaningful only to the platform.
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub enabled: bool,
    pub scope: Scope,
    pub switch: Switch,
    /// Filled in for programs that Tê Tê knows.
    pub about: Option<Phrase>,
    pub without: Option<Phrase>,
    pub command: String,
}
