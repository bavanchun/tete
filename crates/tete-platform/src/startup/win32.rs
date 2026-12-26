//! Where Windows keeps its startup entries, and the one thing that is changed
//! there: the record of whether an entry is switched off. The entries
//! themselves are never touched.

mod registry;
mod shortcut;
mod tasks;

use std::path::{Path, PathBuf};

use tete_core::{Host, Scope, StartupApp, Switch};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_SAM_FLAGS,
};

use self::registry::Key;
use super::approved::{self, Approval};
use super::entry::{self, Found};
use super::{StartupError, command};
use crate::host::SystemHost;
use crate::host::windows::com::in_apartment;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const STARTUP_FOLDER: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

// The first part of an id says where the entry was found.
const USER_RUN: &str = "user-run";
const USER_FOLDER: &str = "user-folder";
const MACHINE_RUN: &str = "machine-run";
const MACHINE_RUN32: &str = "machine-run32";
const MACHINE_FOLDER: &str = "machine-folder";
const TASK: &str = "task";

pub struct Places {
    /// Goes in front of every path under `HKEY_CURRENT_USER`. Empty but in tests.
    user_root: String,
    user_folder: Option<PathBuf>,
    /// The Startup folder shared by all users.
    common_folder: Option<PathBuf>,
}

impl Places {
    pub fn real() -> Self {
        let folders = SystemHost.folders();
        let startup = |base: PathBuf| base.join(STARTUP_FOLDER);
        Self {
            user_root: String::new(),
            user_folder: folders.roaming_data.map(startup),
            common_folder: folders.program_data.map(startup),
        }
    }
}

/// One source of entries, and the key that records which of them are off.
struct Source<'a> {
    id: &'static str,
    hive: HKEY,
    root: &'a str,
    /// Subkey of `StartupApproved`.
    approved: &'static str,
}

impl Source<'_> {
    fn approved_path(&self) -> String {
        format!(r"{}{APPROVED}\{}", self.root, self.approved)
    }

    /// Whether an entry is on, and whether its record is one that is understood.
    fn state(&self, name: &str) -> (bool, bool) {
        let value = Key::open(self.hive, &self.approved_path(), KEY_WOW64_64KEY)
            .and_then(|key| key.map_or(Ok(None), |key| key.value(name)));
        match value {
            Ok(None) => (true, true),
            Ok(Some(value)) => match value.binary().and_then(Approval::read) {
                Some(record) => (record.enabled(), true),
                None => (value.data.first().is_none_or(|state| state % 2 == 0), false),
            },
            Err(_) => (true, false),
        }
    }

    fn found(
        &self,
        name: &str,
        label: String,
        command: String,
        (program, arguments): (String, String),
    ) -> Found {
        let (enabled, understood) = self.state(name);
        let own = self.hive == HKEY_CURRENT_USER;
        Found {
            id: format!("{}:{name}", self.id),
            label,
            command,
            program,
            arguments,
            enabled,
            scope: if own { Scope::User } else { Scope::Machine },
            switch: if own && understood {
                Switch::Here
            } else {
                Switch::Settings
            },
        }
    }

    fn run_entries(&self, view: REG_SAM_FLAGS) -> Vec<Found> {
        let Ok(Some(run)) = Key::open(self.hive, &format!("{}{RUN}", self.root), view) else {
            return Vec::new();
        };
        run.values()
            .into_iter()
            .filter(|(name, _)| !name.is_empty())
            .filter_map(|(name, value)| {
                let line = value.text()?;
                let expanded = expand(&line);
                let (program, arguments) = command::split(&expanded);
                let parts = (program.to_owned(), arguments.to_owned());
                (!program.is_empty()).then(|| self.found(&name, name.clone(), line, parts))
            })
            .collect()
    }

    /// Needs COM for the shortcuts.
    fn folder_entries(&self, folder: Option<&Path>) -> Vec<Found> {
        let Some(files) = folder.and_then(|folder| folder.read_dir().ok()) else {
            return Vec::new();
        };
        files
            .filter_map(Result::ok)
            .filter(|file| file.file_type().is_ok_and(|kind| !kind.is_dir()))
            .filter_map(|file| {
                let name = file.file_name().into_string().ok()?;
                if name.eq_ignore_ascii_case("desktop.ini") {
                    return None;
                }
                let path = file.path();
                let is_shortcut = path
                    .extension()
                    .is_some_and(|kind| kind.eq_ignore_ascii_case("lnk"));
                let parts = is_shortcut
                    .then(|| shortcut::read(&path))
                    .flatten()
                    .unwrap_or_else(|| (path.display().to_string(), String::new()));
                let label = path.file_stem()?.to_string_lossy().into_owned();
                let line = command_line(&parts.0, &parts.1);
                Some(self.found(&name, label, line, parts))
            })
            .collect()
    }
}

pub fn list(places: &Places) -> Vec<StartupApp> {
    in_apartment(|| {
        let mut found = user_entries(places);
        found.extend(machine_entries(places));
        found.extend(task_entries());
        found.into_iter().map(entry::describe).collect()
    })
    .unwrap_or_default()
}

fn user_entries(places: &Places) -> Vec<Found> {
    let source = |id, approved| Source {
        id,
        hive: HKEY_CURRENT_USER,
        root: &places.user_root,
        approved,
    };
    let mut found = source(USER_RUN, "Run").run_entries(REG_SAM_FLAGS(0));
    found.extend(source(USER_FOLDER, "StartupFolder").folder_entries(places.user_folder.as_deref()));
    found
}

fn machine_entries(places: &Places) -> Vec<Found> {
    let source = |id, approved| Source {
        id,
        hive: HKEY_LOCAL_MACHINE,
        root: "",
        approved,
    };
    let mut found = source(MACHINE_RUN, "Run").run_entries(KEY_WOW64_64KEY);
    found.extend(source(MACHINE_RUN32, "Run32").run_entries(KEY_WOW64_32KEY));
    found.extend(
        source(MACHINE_FOLDER, "StartupFolder").folder_entries(places.common_folder.as_deref()),
    );
    found
}

fn task_entries() -> Vec<Found> {
    tasks::logon_tasks()
        .into_iter()
        .map(|task| {
            let program = expand(&task.logon.program).trim_matches('"').to_owned();
            let arguments = task.logon.arguments;
            Found {
                id: format!("{TASK}:{}", task.path),
                label: task.name,
                command: command_line(&program, &arguments),
                enabled: task.enabled,
                scope: if task.logon.one_user {
                    Scope::User
                } else {
                    Scope::Machine
                },
                switch: Switch::Settings,
                program,
                arguments,
            }
        })
        .collect()
}

fn expand(text: &str) -> String {
    command::expand(text, |name| std::env::var(name).ok())
}

fn command_line(program: &str, arguments: &str) -> String {
    if arguments.is_empty() {
        format!("\"{program}\"")
    } else {
        format!("\"{program}\" {arguments}")
    }
}

/// Switches one of the user's own entries by writing its record, and only that.
pub fn set(places: &Places, id: &str, enabled: bool) -> Result<(), StartupError> {
    let (source, name) = id.split_once(':').ok_or(StartupError::NotFound)?;
    let (approved, exists) = match source {
        USER_RUN => ("Run", has_run_value(places, name)?),
        USER_FOLDER => ("StartupFolder", has_file(places, name)),
        MACHINE_RUN | MACHINE_RUN32 | MACHINE_FOLDER | TASK => {
            return Err(StartupError::NotSwitchable);
        }
        _ => return Err(StartupError::NotFound),
    };
    if !exists {
        return Err(StartupError::NotFound);
    }
    let path = format!(r"{}{APPROVED}\{approved}", places.user_root);
    let record = Key::open(HKEY_CURRENT_USER, &path, KEY_WOW64_64KEY)
        .and_then(|key| key.map_or(Ok(None), |key| key.value(name)))
        .map_err(failed)?;
    let previous = match record {
        Some(value) => Some(
            value
                .binary()
                .and_then(Approval::read)
                .ok_or(StartupError::UnknownFormat)?,
        ),
        None => None,
    };
    if previous.is_none_or(Approval::enabled) == enabled {
        return Ok(());
    }
    let value = Approval::switched(previous, enabled, approved::now());
    Key::create(HKEY_CURRENT_USER, &path)
        .and_then(|key| key.set_binary(name, &value))
        .map_err(failed)
}

fn has_run_value(places: &Places, name: &str) -> Result<bool, StartupError> {
    let path = format!("{}{RUN}", places.user_root);
    let value = Key::open(HKEY_CURRENT_USER, &path, REG_SAM_FLAGS(0))
        .and_then(|key| key.map_or(Ok(None), |key| key.value(name)))
        .map_err(failed)?;
    Ok(!name.is_empty() && value.is_some())
}

fn has_file(places: &Places, name: &str) -> bool {
    // A bare file name only, never a way out of the folder.
    Path::new(name).file_name().is_some_and(|file| file == name)
        && places
            .user_folder
            .as_ref()
            .is_some_and(|folder| folder.join(name).is_file())
}

fn failed(error: windows::core::Error) -> StartupError {
    StartupError::Failed(error.to_string())
}

#[cfg(test)]
mod tests;
