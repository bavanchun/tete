//! Turns what was found into what is shown: names a person knows.

use std::path::Path;

use tete_core::{Scope, StartupApp, Switch};

use super::{command, known};
use crate::vitals::{names, version};

/// One entry as it was found.
pub struct Found {
    pub id: String,
    /// The name of the value, file or task.
    pub label: String,
    /// The command as the system holds it.
    pub command: String,
    pub program: String,
    pub arguments: String,
    pub enabled: bool,
    pub scope: Scope,
    pub switch: Switch,
}

pub fn describe(found: Found) -> StartupApp {
    let target = command::target(&found.program, &found.arguments);
    let known = known::find(target.exe, &found.label);
    // Only a full path is asked: a bare name could answer for another file.
    let info = target
        .file
        .map(Path::new)
        .filter(|file| file.is_absolute())
        .and_then(version::read);
    let name = known
        .map(|known| known.name.to_owned())
        .or_else(|| info.as_ref().and_then(names::title))
        .unwrap_or_else(|| found.label.clone());
    let publisher = known
        .map(|known| known.publisher.to_owned())
        .or_else(|| info.as_ref()?.company.as_deref().map(names::publisher))
        .unwrap_or_default();
    StartupApp {
        id: found.id,
        name,
        publisher,
        enabled: found.enabled,
        scope: found.scope,
        switch: found.switch,
        about: known.map(|known| known.about.clone()),
        without: known.map(|known| known.without.clone()),
        command: found.command,
    }
}
