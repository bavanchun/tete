//! Every path that something in the system still points at.
//!
//! A source that cannot be read makes the whole answer unknown. One is left
//! out on purpose: scheduled tasks are closed to users without administrator
//! rights, so asking for them would make the answer unknown on every PC.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::PathBuf;

use super::installed::entries;
use super::installer::pending_renames;
use super::registry::{Hive, Key, Value};
use super::shortcuts;
use crate::host::commands::paths_in;

const PRODUCTS: [(Hive, &str); 4] = [
    (Hive::Machine, r"SOFTWARE\Classes\Installer\Products"),
    (Hive::Machine, r"SOFTWARE\Classes\Installer\Patches"),
    (Hive::User, r"Software\Microsoft\Installer\Products"),
    (Hive::User, r"Software\Microsoft\Installer\Patches"),
];

const RUN: [(Hive, &str); 6] = [
    (
        Hive::Machine,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
    ),
    (
        Hive::Machine,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
    ),
    (
        Hive::Machine,
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
    ),
    (
        Hive::Machine,
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce",
    ),
    (
        Hive::User,
        r"Software\Microsoft\Windows\CurrentVersion\Run",
    ),
    (
        Hive::User,
        r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
    ),
];

pub fn references() -> Option<Vec<PathBuf>> {
    let mut found = Vec::new();
    for source in [msi_sources, uninstallers, services, run_keys, renames] {
        found.extend(source().ok()?);
    }
    found.extend(shortcuts::targets()?);
    found.sort_unstable();
    found.dedup();
    Some(found)
}

/// Where Windows Installer looks when an app is repaired or updated.
fn msi_sources() -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for (hive, path) in PRODUCTS {
        let Some(products) = Key::open(hive, path)? else {
            continue;
        };
        for id in products.children()? {
            let Some(list) = products.child(id)?.map(|p| p.child("SourceList")) else {
                continue;
            };
            let Some(list) = list? else { continue };
            // `n;1;C:\folder\`
            found.extend(list.text("LastUsedSource")?);
            for kind in ["Net", "URL"] {
                if let Some(places) = list.child(kind)? {
                    found.extend(texts(places.values()?));
                }
            }
        }
    }
    Ok(paths(found))
}

fn uninstallers() -> io::Result<Vec<PathBuf>> {
    const NAMES: [&str; 7] = [
        "InstallLocation",
        "InstallSource",
        "UninstallString",
        "QuietUninstallString",
        "ModifyPath",
        "BundleCachePath",
        "DisplayIcon",
    ];
    let found = entries(|_, entry| {
        let mut texts = Vec::new();
        for name in NAMES {
            texts.extend(entry.text(name)?);
        }
        Ok(texts)
    })?;
    Ok(paths(found.into_iter().flatten()))
}

fn services() -> io::Result<Vec<PathBuf>> {
    let Some(services) = Key::open(Hive::Machine, r"SYSTEM\CurrentControlSet\Services")? else {
        return Err(io::ErrorKind::NotFound.into());
    };
    let mut found = Vec::new();
    for name in services.children()? {
        let Some(service) = services.child(name)? else {
            continue;
        };
        found.extend(service.text("ImagePath")?);
        // A few security services close this key even for reading. Their
        // libraries lie in folders that are protected anyway.
        match service.child("Parameters") {
            Ok(Some(parameters)) => found.extend(parameters.text("ServiceDll")?),
            Ok(None) => {}
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {}
            Err(error) => return Err(error),
        }
    }
    Ok(paths(found))
}

fn run_keys() -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for (hive, path) in RUN {
        if let Some(key) = Key::open(hive, path)? {
            found.extend(texts(key.values()?));
        }
    }
    Ok(paths(found))
}

/// Files that Windows will still need at the next start.
fn renames() -> io::Result<Vec<PathBuf>> {
    Ok(pending_renames()?
        .into_iter()
        .filter_map(|rename| rename.to.map(|to| [rename.from, to]))
        .flatten()
        .collect())
}

fn texts(values: Vec<Value>) -> impl Iterator<Item = OsString> {
    values.into_iter().filter_map(Value::text)
}

fn paths(texts: impl IntoIterator<Item = OsString>) -> Vec<PathBuf> {
    let variable = |name: &str| {
        std::env::var_os(name)
            .as_deref()
            .map(OsStr::to_string_lossy)
            .map(String::from)
    };
    texts
        .into_iter()
        .flat_map(|text| paths_in(&text.to_string_lossy(), variable))
        .collect()
}
