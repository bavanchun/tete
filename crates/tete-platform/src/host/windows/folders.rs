//! Well-known folders, synced folders and drives.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use tete_core::Drive;
use tete_core::host::Folders;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData, FOLDERID_Profile,
    FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_PublicDesktop,
    FOLDERID_RoamingAppData, FOLDERID_Windows, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath,
};
use windows::core::{GUID, PCWSTR};

use super::files::{real, wide};
use super::registry::{Hive, Key};

/// The value of `DRIVE_FIXED` in `GetDriveTypeW`.
const DRIVE_FIXED: u32 = 3;

pub fn folders() -> Folders {
    let home = known(&FOLDERID_Profile);
    let system = system();
    Folders {
        // The variable may hold a short name such as `LONGNA~1`.
        temp: real(&std::env::temp_dir()),
        local_data: known(&FOLDERID_LocalAppData),
        roaming_data: known(&FOLDERID_RoamingAppData),
        program_data: known(&FOLDERID_ProgramData),
        programs: programs(),
        system_drive: system.as_ref().and_then(|path| path.ancestors().last().map(PathBuf::from)),
        system,
        desktop: known(&FOLDERID_Desktop),
        documents: known(&FOLDERID_Documents),
        downloads: known(&FOLDERID_Downloads),
        synced: synced().unwrap_or_else(|_| home.iter().cloned().collect()),
        home,
    }
}

pub(super) fn public_desktop() -> Option<PathBuf> {
    known(&FOLDERID_PublicDesktop)
}

/// The Windows folder.
pub fn system() -> Option<PathBuf> {
    known(&FOLDERID_Windows)
}

fn programs() -> Vec<PathBuf> {
    let first = known(&FOLDERID_ProgramFiles);
    if cfg!(target_pointer_width = "64") {
        match (first, known(&FOLDERID_ProgramFilesX86)) {
            (Some(a), Some(b)) => vec![a, b],
            _ => Vec::new(),
        }
    } else {
        first.into_iter().collect()
    }
}

/// Also answers for a folder that was moved, for example into OneDrive.
fn known(id: &GUID) -> Option<PathBuf> {
    // SAFETY: `id` is a valid identifier. The returned string is
    // null-terminated, is copied once, and is freed exactly once.
    let path = unsafe {
        let text = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let path = PathBuf::from(OsString::from_wide(text.as_wide()));
        CoTaskMemFree(Some(text.as_ptr().cast()));
        path
    };
    path.is_absolute().then_some(path)
}

/// OneDrive writes its folders down itself. Every other service that uses the
/// cloud files of Windows registers with Explorer.
fn synced() -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    if let Some(accounts) = Key::open(Hive::User, r"Software\Microsoft\OneDrive\Accounts")? {
        for name in accounts.children()? {
            if let Some(account) = accounts.child(name)? {
                // An account that is not signed in has no folder.
                found.extend(account.text("UserFolder")?);
            }
        }
    }
    let manager = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SyncRootManager";
    if let Some(manager) = Key::open(Hive::Machine, manager)? {
        for name in manager.children()? {
            let Some(provider) = manager.child(name)? else {
                continue;
            };
            if let Some(users) = provider.child("UserSyncRoots")? {
                found.extend(users.values()?.into_iter().filter_map(|v| v.text()));
            }
        }
    }
    normalize_synced(found)
}

fn normalize_synced(found: Vec<OsString>) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for text in found {
        let lossy = text.to_string_lossy();
        if lossy.trim().is_empty() {
            continue;
        }
        // An unexpanded `%VAR%` or relative entry cannot be matched reliably;
        // fail closed so `folders()` falls back to protecting `home`.
        if contains_env_var(&lossy) {
            return Err(io::Error::other("unexpanded sync root"));
        }
        let path = PathBuf::from(text);
        if !path.is_absolute() {
            return Err(io::Error::other("relative sync root"));
        }
        paths.push(real(&path).unwrap_or(path));
    }
    Ok(paths)
}

fn contains_env_var(text: &str) -> bool {
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            return false;
        };
        if end > 0 && after[..end].chars().all(|c| !matches!(c, '\\' | '/' | ' ')) {
            return true;
        }
        rest = &after[end + 1..];
    }
    false
}

pub fn drives() -> Vec<Drive> {
    let home = system().and_then(|path| path.ancestors().last().map(PathBuf::from));
    // SAFETY: takes nothing and returns one bit per letter.
    let letters = unsafe { GetLogicalDrives() };
    ('A'..='Z')
        .enumerate()
        .filter(|(bit, _)| letters & (1 << bit) != 0)
        .filter_map(|(_, letter)| drive(letter, home.as_ref()))
        .collect()
}

fn drive(letter: char, system: Option<&PathBuf>) -> Option<Drive> {
    let root = PathBuf::from(format!("{letter}:\\"));
    let path = wide(&root);
    let (mut free, mut total) = (0, 0);
    // SAFETY: the string is null-terminated and both numbers outlive the call.
    unsafe {
        if GetDriveTypeW(PCWSTR(path.as_ptr())) != DRIVE_FIXED {
            return None;
        }
        GetDiskFreeSpaceExW(PCWSTR(path.as_ptr()), Some(&raw mut free), Some(&raw mut total), None).ok()?;
    }
    Some(Drive { name: letter.to_string(), system: system == Some(&root), root, total, free })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synced_skips_empty_and_rejects_unexpanded_entries() {
        let valid = PathBuf::from(r"C:\tete-nonexistent-sync");
        assert_eq!(normalize_synced(vec![OsString::from(""), valid.clone().into()]).unwrap(), vec![valid]);
        assert!(normalize_synced(vec![OsString::from(r"C:\Users\%UNSET%\OneDrive")]).is_err());
    }
}
