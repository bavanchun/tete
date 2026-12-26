//! Moving things into the bin, back out of it, and removing them for good.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tete_core::{Identity, TrashError, TrashRef};
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS, ERROR_SHARING_VIOLATION,
};
use windows::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
use windows::core::PCWSTR;

use super::address::{Address, Place};
use super::{bin, note, shell};
use crate::host::windows::files::{detour, identity, is_error, real, same, verbatim, wide};

pub use super::bin::room;

pub fn recycle(path: &Path) -> Result<TrashRef, TrashError> {
    let literal = verbatim(path).ok_or(TrashError::Refused)?;
    if !exists(&literal)? {
        return Err(TrashError::Missing);
    }
    // A short name or a link on the way would make the bin note another place.
    if !leads_nowhere_else(path) {
        return Err(other("the path leads somewhere else"));
    }
    let before = identity(path).ok_or(TrashError::Denied)?;
    let size = size(&literal).map_err(|error| reason(&error))?;
    let room = room(path).ok_or_else(|| other("the size of the Recycle Bin is unknown"))?;
    if room == 0 || size > room {
        return Err(TrashError::Refused);
    }

    let address = Address {
        identity: before,
        item: shell::recycle(path)?,
        original: path.to_path_buf(),
    };
    // The shell reported success. Believe it only after looking.
    let arrived = is_ours(&address) && is_there(&address) == Some(true);
    if !arrived || exists(&literal)? {
        return Err(other("the item could not be found in the Recycle Bin"));
    }
    address
        .encode()
        .ok_or_else(|| other("the path cannot be written down"))
}

pub fn restore(item: &TrashRef, original: &Path) -> Result<(), TrashError> {
    let address = confirmed(item)?;
    if address.original != original {
        return Err(other("the item came from another place"));
    }
    let target = verbatim(original).ok_or(TrashError::Refused)?;
    if exists(&target)? {
        return Err(TrashError::Occupied);
    }
    let parent = target.parent().ok_or(TrashError::Refused)?;
    if !leads_nowhere_else(parent) {
        return Err(other("a folder on the way back is a link"));
    }
    fs::create_dir_all(parent).map_err(|error| reason(&error))?;
    rename(&address.item, &target)?;
    if identity(original) != Some(address.identity) {
        return Err(other("the item could not be found at its old place"));
    }
    // The item is back. If this fails, a tiny file stays behind that Explorer
    // ignores, and the user has lost nothing.
    if let Some(place) = address.place() {
        let _ = fs::remove_file(place.note());
    }
    Ok(())
}

pub fn purge(item: &TrashRef) -> Result<(), TrashError> {
    let address = confirmed(item)?;
    let place = address.place().ok_or(TrashError::Missing)?;
    // Links are never recycled by Tê Tê, so this would not be ours.
    if detour(&address.item) != Some(false) {
        return Err(other("the item in the Recycle Bin is a link"));
    }
    let literal = verbatim(&address.item).ok_or(TrashError::Refused)?;
    let is_folder = fs::symlink_metadata(&literal)
        .map_err(|error| reason(&error))?
        .is_dir();
    // Links inside are removed as links, never followed. The note goes last:
    // while anything is left, Explorer still shows the item.
    let removed = if is_folder {
        fs::remove_dir_all(&literal)
    } else {
        fs::remove_file(&literal)
    };
    removed
        .and_then(|()| fs::remove_file(place.note()))
        .map_err(|error| reason(&error))
}

pub fn holds(item: &TrashRef) -> Option<bool> {
    let address = Address::decode(item)?;
    // Without the drive, a missing file proves nothing.
    let root = address.item.ancestors().last()?;
    if !is_ours(&address) || !root.exists() {
        return None;
    }
    is_there(&address)
}

pub fn find(original: &Path, wanted: Identity) -> Result<Option<TrashRef>, TrashError> {
    let folder = bin::folder(original).ok_or_else(|| other("the bin is unknown"))?;
    let entries = match folder.read_dir() {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(reason(&error)),
    };
    for entry in entries {
        let entry = entry.map_err(|error| reason(&error))?;
        let address = Address {
            identity: wanted,
            item: entry.path(),
            original: original.to_path_buf(),
        };
        // Everything that is not an item, such as the notes, has no place.
        if address.place().is_none() || identity(&address.item) != Some(wanted) {
            continue;
        }
        return match is_there(&address) {
            Some(true) => Ok(address.encode()),
            // It is this very file, but what Windows notes about it differs.
            _ => Err(other("the item in the Recycle Bin has no matching note")),
        };
    }
    Ok(None)
}

/// The address behind `item`, once the bin proves that it still holds exactly
/// what was put there.
fn confirmed(item: &TrashRef) -> Result<Address, TrashError> {
    let address = Address::decode(item).ok_or_else(|| other("not an item of the bin"))?;
    if !is_ours(&address) {
        return Err(TrashError::Denied);
    }
    match is_there(&address) {
        Some(true) => Ok(address),
        Some(false) => Err(TrashError::Missing),
        None => Err(other("the item in the Recycle Bin could not be checked")),
    }
}

/// Is this in the bin of the current user, on the drive it came from?
fn is_ours(address: &Address) -> bool {
    address.place().is_some_and(|place| {
        bin::user().is_some_and(|user| user == place.user)
            && bin::folder(&address.original).is_some_and(|folder| {
                let (item, folder) = (address.item.to_str(), folder.to_str());
                item.zip(folder).is_some_and(|(item, folder)| {
                    item.to_ascii_lowercase()
                        .starts_with(&format!("{}\\", folder.to_ascii_lowercase()))
                })
            })
    })
}

/// Is the very same file still there, with a note naming its old place?
fn is_there(address: &Address) -> Option<bool> {
    let literal = verbatim(&address.item)?;
    if !exists(&literal).ok()? {
        return Some(false);
    }
    if identity(&address.item)? != address.identity {
        // Another file has taken the name. Ours is gone.
        return Some(false);
    }
    let place = Place::of(address.item.to_str()?)?;
    let note = fs::read(place.note()).ok()?;
    note::names(&note, &address.original).then_some(true)
}

fn exists(literal: &Path) -> Result<bool, TrashError> {
    match fs::symlink_metadata(literal) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(reason(&error)),
    }
}

/// Bytes of everything inside, without following links.
fn size(literal: &Path) -> io::Result<u64> {
    let found = fs::symlink_metadata(literal)?;
    if !found.is_dir() {
        return Ok(found.len());
    }
    let mut total = 0;
    let mut folders = vec![literal.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in folder.read_dir()? {
            let entry = entry?;
            let found = entry.metadata()?;
            if found.is_dir() {
                folders.push(entry.path());
            } else {
                total += found.len();
            }
        }
    }
    Ok(total)
}

/// Is `path`, or the deepest folder above it that exists, really where the
/// path says?
fn leads_nowhere_else(path: &Path) -> bool {
    let existing = path.ancestors().find(|path| path.exists());
    existing.is_some_and(|path| real(path).is_some_and(|real| same(&real, path)))
}

/// Fails if anything is at `to`. Never copies, never replaces.
fn rename(from: &Path, to: &Path) -> Result<(), TrashError> {
    let from: PathBuf = verbatim(from).ok_or(TrashError::Refused)?;
    let (from, to) = (wide(&from), wide(to));
    // SAFETY: both strings are null-terminated and outlive the call.
    let moved = unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVEFILE_WRITE_THROUGH,
        )
    };
    moved.map_err(|_| reason(&io::Error::last_os_error()))
}

fn reason(error: &io::Error) -> TrashError {
    let is = |code: u32| is_error(error, code);
    if is(ERROR_SHARING_VIOLATION.0) {
        TrashError::InUse
    } else if is(ERROR_ACCESS_DENIED.0) {
        TrashError::Denied
    } else if is(ERROR_ALREADY_EXISTS.0) || is(ERROR_FILE_EXISTS.0) {
        TrashError::Occupied
    } else if error.kind() == io::ErrorKind::NotFound {
        TrashError::Missing
    } else {
        TrashError::Other(error.to_string())
    }
}

fn other(why: &str) -> TrashError {
    TrashError::Other(why.to_owned())
}
