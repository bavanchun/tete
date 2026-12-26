//! Installed programs, from the lists that uninstallers write.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use tete_core::host::InstalledApp;

use super::registry::{Hive, Key};

const UNINSTALL: [(Hive, &str); 4] = [
    (
        Hive::Machine,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
    (
        Hive::Machine,
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
    (
        Hive::User,
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
    (
        Hive::User,
        r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
];

/// One unreadable entry makes the whole list unknown: it may be the very app
/// whose folder would then look like a leftover. Apps from the Microsoft Store
/// are not in these lists.
pub fn installed() -> Option<Vec<InstalledApp>> {
    entries(app).ok()
}

/// Calls `read` for every entry of the four lists.
pub(super) fn entries<T>(
    mut read: impl FnMut(&OsString, &Key) -> io::Result<T>,
) -> io::Result<Vec<T>> {
    let mut found = Vec::new();
    for (hive, path) in UNINSTALL {
        let Some(list) = Key::open(hive, path)? else {
            continue;
        };
        for id in list.children()? {
            // An entry that vanished since it was listed is no longer an app.
            if let Some(entry) = list.child(&id)? {
                found.push(read(&id, &entry)?);
            }
        }
    }
    Ok(found)
}

fn app(id: &OsString, key: &Key) -> io::Result<InstalledApp> {
    let text = |name: &str| -> io::Result<String> {
        let text = key.text(name)?.unwrap_or_default();
        Ok(text.to_string_lossy().trim().to_owned())
    };
    let name = text("DisplayName")?;
    let location = text("InstallLocation")?;
    let location = PathBuf::from(location.trim_matches('"'));
    let part_of_another =
        key.number("SystemComponent")? == Some(1) || !text("ParentKeyName")?.is_empty();
    Ok(InstalledApp {
        hidden: part_of_another || name.is_empty(),
        name: if name.is_empty() {
            id.to_string_lossy().into_owned()
        } else {
            name
        },
        publisher: text("Publisher")?,
        version: text("DisplayVersion")?,
        location: location.is_absolute().then_some(location),
    })
}
