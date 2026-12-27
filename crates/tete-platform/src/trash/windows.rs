//! Moving things into the bin, back out of it, and removing them for good.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tete_core::{ExpectedFile, ExpectedItem, FileEntry, Identity, TrashError, TrashRef};
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS, ERROR_SHARING_VIOLATION,
};
use windows::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
use windows::core::PCWSTR;

use super::address::{Address, Place};
use super::{bin, note, shell};
use crate::host::windows::files::{detour, identity, is_error, real, same, verbatim, wide};

pub use super::bin::room;

pub fn recycle(path: &Path, expected: &ExpectedItem) -> Result<TrashRef, TrashError> {
    let literal = verbatim(path).ok_or(TrashError::Refused)?;
    if !exists(&literal)? {
        return Err(TrashError::Missing);
    }
    // A short name or a link on the way would make the bin note another place.
    if !leads_nowhere_else(path) || detour(path) != Some(false) {
        return Err(other("the path leads somewhere else"));
    }
    if identity(path).ok_or(TrashError::Denied)? != expected.identity {
        return Err(TrashError::Changed);
    }
    let room = room(path).ok_or_else(|| other("the size of the Recycle Bin is unknown"))?;
    if room == 0 || expected.bytes() > room {
        return Err(TrashError::Refused);
    }

    let moved = shell::recycle(path, || verify_before(path, &literal, expected))?;
    // Encode the expected identity, never a freshly read one, so a late swap
    // inside `RecycleItem` fails `is_there` instead of confirming the wrong file.
    let address = Address { identity: expected.identity, item: moved, original: path.to_path_buf() };
    // The shell reported success. Believe it only after looking.
    let arrived = is_ours(&address) && is_there(&address) == Some(true);
    if !arrived || exists(&literal)? {
        return Err(other("the item could not be found in the Recycle Bin"));
    }
    address.encode().ok_or_else(|| other("the path cannot be written down"))
}

fn verify_before(path: &Path, literal: &Path, expected: &ExpectedItem) -> Result<(), TrashError> {
    if !exists(literal)? {
        return Err(TrashError::Missing);
    }
    if !leads_nowhere_else(path) {
        return Err(other("the path leads somewhere else"));
    }
    if identity(path).ok_or(TrashError::Denied)? != expected.identity {
        return Err(TrashError::Changed);
    }
    if contents(literal)? != expected.contents {
        return Err(TrashError::Changed);
    }
    Ok(())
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
    let is_folder = fs::symlink_metadata(&literal).map_err(|error| reason(&error))?.is_dir();
    // Links inside are removed as links, never followed. The note goes last:
    // while anything is left, Explorer still shows the item.
    remove_entry(&literal, &place.note(), is_folder)
}

fn remove_entry(literal: &Path, note: &Path, is_folder: bool) -> Result<(), TrashError> {
    let removed = if is_folder { fs::remove_dir_all(literal) } else { fs::remove_file(literal) };
    removed.map_err(|error| reason(&error))?;
    // The item itself is gone. If removing its note fails, Explorer ignores the
    // leftover file and nothing of the user's stays.
    let _ = fs::remove_file(note);
    Ok(())
}

pub fn holds(item: &TrashRef) -> Option<bool> {
    let address = Address::decode(item)?;
    if !is_ours(&address) {
        return None;
    }
    is_there(&address).filter(|there| *there || is_on_its_drive(&address.item, address.identity.volume))
}

pub fn holds_identity(item: &TrashRef, expected: Identity) -> Option<bool> {
    let address = Address::decode(item)?;
    if address.identity != expected {
        return Some(false);
    }
    holds(item)
}

pub fn find(original: &Path, wanted: Identity) -> Result<Option<TrashRef>, TrashError> {
    let folder = bin::folder(original).ok_or_else(|| other("the bin is unknown"))?;
    let not_there = || match is_on_its_drive(original, wanted.volume) {
        true => Ok(None),
        false => Err(other("the drive it came from is not connected")),
    };
    let entries = match folder.read_dir() {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return not_there(),
        Err(error) => return Err(reason(&error)),
    };
    // Everything that is not an item, such as the notes, has no place.
    let is_item = |path: &PathBuf| path.to_str().is_some_and(|path| Place::of(path).is_some());
    let items = entries
        .map(|entry| entry.map(|entry| entry.path()).map_err(|error| reason(&error)))
        .filter(|item| item.as_ref().map_or(true, is_item));
    let Some(item) = pick(items, look, wanted)? else {
        return not_there();
    };
    let address = Address { identity: wanted, item, original: original.to_path_buf() };
    match is_there(&address) {
        Some(true) => Ok(address.encode()),
        // It is this very file, but what Windows notes about it differs.
        _ => Err(other("the item in the Recycle Bin has no matching note")),
    }
}

/// The item with this identity. `Ok(None)` only if every other one is known
/// to be something else.
fn pick(
    items: impl Iterator<Item = Result<PathBuf, TrashError>>,
    look: impl Fn(&Path) -> Result<Option<Identity>, TrashError>,
    wanted: Identity,
) -> Result<Option<PathBuf>, TrashError> {
    let mut unclear = None;
    for item in items {
        let item = item?;
        match look(&item) {
            Ok(Some(found)) if found == wanted => return Ok(Some(item)),
            Ok(_) => {}
            Err(error) => unclear = Some(error),
        }
    }
    unclear.map_or(Ok(None), Err)
}

/// Which file this is. `Ok(None)` if it is certainly gone.
fn look(path: &Path) -> Result<Option<Identity>, TrashError> {
    if let Some(found) = identity(path) {
        return Ok(Some(found));
    }
    if exists(&verbatim(path).ok_or(TrashError::Refused)?)? {
        return Err(other("an item in the Recycle Bin could not be checked"));
    }
    Ok(None)
}

/// Is the drive of this path connected, and is it still the same one? Without
/// that, a missing file proves nothing.
fn is_on_its_drive(path: &Path, volume: u64) -> bool {
    path.ancestors().last().and_then(identity).is_some_and(|root| root.volume == volume)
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
                    item.to_ascii_lowercase().starts_with(&format!("{}\\", folder.to_ascii_lowercase()))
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

/// Every file inside, or the item itself if it is a file, sorted. Refuses
/// links and cloud entries.
fn contents(top: &Path) -> Result<Vec<ExpectedFile>, TrashError> {
    let mut found = Vec::new();
    let mut waiting = vec![top.to_path_buf()];
    while let Some(path) = waiting.pop() {
        if detour(&path) != Some(false) {
            return Err(other("something in it leads somewhere else"));
        }
        let meta = fs::symlink_metadata(&path).map_err(|error| reason(&error))?;
        if meta.is_dir() {
            for entry in path.read_dir().map_err(|error| reason(&error))? {
                waiting.push(entry.map_err(|error| reason(&error))?.path());
            }
        } else if meta.is_file() {
            let entry = FileEntry {
                path: path.strip_prefix(top).map_err(|_| other("the path is unclear"))?.to_path_buf(),
                bytes: meta.len(),
                created: meta.created().ok(),
                modified: meta.modified().map_err(|error| reason(&error))?,
            };
            found.push(ExpectedFile { entry, identity: identity(&path).ok_or(TrashError::Denied)? });
        } else {
            return Err(other("something in it is neither a file nor a folder"));
        }
    }
    found.sort_unstable();
    Ok(found)
}

/// Is `path`, or the deepest folder above it that exists, really where the
/// path says, with nothing on the way that is a link or lives in the cloud?
/// Dangling links and unreadable entries fail closed.
fn leads_nowhere_else(path: &Path) -> bool {
    let mut deepest = None;
    for ancestor in path.ancestors() {
        let Some(literal) = verbatim(ancestor) else {
            return false;
        };
        match exists(&literal) {
            Ok(true) if detour(ancestor) == Some(false) => {
                deepest.get_or_insert(ancestor);
            }
            Ok(false) if deepest.is_none() => {}
            _ => return false,
        }
    }
    deepest.is_some_and(|deepest| real(deepest).is_some_and(|real| same(&real, deepest)))
}

/// Fails if anything is at `to`. Never copies, never replaces.
fn rename(from: &Path, to: &Path) -> Result<(), TrashError> {
    let from: PathBuf = verbatim(from).ok_or(TrashError::Refused)?;
    let (from, to) = (wide(&from), wide(to));
    // SAFETY: both strings are null-terminated and outlive the call.
    let moved = unsafe { MoveFileExW(PCWSTR(from.as_ptr()), PCWSTR(to.as_ptr()), MOVEFILE_WRITE_THROUGH) };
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use std::fs::FileTimes;
    use std::os::windows::fs::FileTimesExt;
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_OFFLINE, SetFileAttributesW};

    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let n = COUNT.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let base = real(&std::env::temp_dir()).unwrap();
            let path = base.join(format!("tete-trash-{name}-{pid}-{n}"));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn verify_before_refuses_replaced_file_and_mutated_folder() {
        let temp = Temp::new("verify");
        let file = temp.0.join("a.tmp");
        fs::write(&file, "0123456789").unwrap();
        let literal = verbatim(&file).unwrap();
        let expected = as_seen(&file);
        assert_eq!(verify_before(&file, &literal, &expected), Ok(()));

        let other = temp.0.join("b.tmp");
        fs::write(&other, "0123456789").unwrap();
        fs::remove_file(&file).unwrap();
        fs::rename(&other, &file).unwrap();
        assert_eq!(verify_before(&file, &literal, &expected), Err(TrashError::Changed));

        let folder = temp.0.join("dir");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("a.tmp"), "0123456789").unwrap();
        let dir_lit = verbatim(&folder).unwrap();
        let dir_expected = as_seen(&folder);
        assert_eq!(verify_before(&folder, &dir_lit, &dir_expected), Ok(()));

        fs::write(folder.join("late.txt"), "").unwrap();
        assert_eq!(verify_before(&folder, &dir_lit, &dir_expected), Err(TrashError::Changed));
    }

    /// What the cleaner saw when it looked at this path for the last time.
    fn as_seen(path: &Path) -> ExpectedItem {
        let contents = contents(&verbatim(path).unwrap()).unwrap();
        ExpectedItem { identity: identity(path).unwrap(), contents }
    }

    #[test]
    fn a_twin_of_a_file_inside_is_noticed_before_the_move() {
        let temp = Temp::new("twin");
        let folder = temp.0.join("junk");
        fs::create_dir(&folder).unwrap();
        let (inside, twin) = (folder.join("a.tmp"), temp.0.join("twin.tmp"));
        fs::write(&inside, "0123456789").unwrap();
        fs::write(&twin, "9876543210").unwrap();
        let meta = fs::metadata(&inside).unwrap();
        let times =
            FileTimes::new().set_created(meta.created().unwrap()).set_modified(meta.modified().unwrap());
        let before = as_seen(&folder);

        fs::remove_file(&inside).unwrap();
        fs::rename(&twin, &inside).unwrap();
        fs::OpenOptions::new().write(true).open(&inside).unwrap().set_times(times).unwrap();
        assert_eq!(as_seen(&folder).contents[0].entry, before.contents[0].entry);

        let literal = verbatim(&folder).unwrap();
        assert_eq!(verify_before(&folder, &literal, &before), Err(TrashError::Changed));
    }

    /// Windows marks folders this way whose content is stored elsewhere.
    #[test]
    fn a_folder_above_that_is_not_kept_here_is_a_detour() {
        let temp = Temp::new("above");
        let folder = temp.0.join("offline");
        let inner = folder.join("inner");
        fs::create_dir_all(&inner).unwrap();
        assert!(leads_nowhere_else(&inner) && leads_nowhere_else(&inner.join("new.tmp")));

        let name = wide(&verbatim(&folder).unwrap());
        // SAFETY: the path is null-terminated and outlives the call.
        unsafe { SetFileAttributesW(PCWSTR(name.as_ptr()), FILE_ATTRIBUTE_OFFLINE) }.unwrap();
        assert_eq!(detour(&folder), Some(true));
        assert!(!leads_nowhere_else(&inner));
        assert!(!leads_nowhere_else(&inner.join("new.tmp")));
    }

    #[test]
    fn an_empty_place_on_another_drive_proves_nothing() {
        let temp = Temp::new("drive");
        let file = temp.0.join("a.tmp");
        let volume = identity(&temp.0).unwrap().volume;
        assert!(is_on_its_drive(&file, volume));
        assert!(!is_on_its_drive(&file, volume.wrapping_add(1)));
        let unused = ('A'..='Z').map(|letter| PathBuf::from(format!(r"{letter}:\a.tmp")));
        for path in unused.filter(|path| identity(path.parent().unwrap()).is_none()) {
            assert!(!is_on_its_drive(&path, volume), "{path:?}");
        }
    }

    #[test]
    fn an_item_that_cannot_be_identified_leaves_the_search_open() {
        let [ours, another] = [1, 2].map(|file| Identity { volume: 1, file });
        let search = |answers: &[(&str, Result<Option<Identity>, TrashError>)]| {
            let items = answers.iter().map(|(name, _)| Ok(PathBuf::from(name)));
            let look = |path: &Path| {
                let answer = answers.iter().find(|(name, _)| Path::new(name) == path);
                answer.unwrap().1.clone()
            };
            pick(items, look, ours)
        };
        let denied = || Err(TrashError::Denied);
        assert_eq!(search(&[("a", Ok(Some(another))), ("b", Ok(None))]), Ok(None));
        assert_eq!(search(&[("a", denied()), ("b", Ok(Some(another)))]), Err(TrashError::Denied));
        // One that cannot be read does not matter once ours is found.
        let found = search(&[("a", denied()), ("b", Ok(Some(ours)))]);
        assert_eq!(found, Ok(Some(PathBuf::from("b"))));
    }

    #[test]
    fn holds_identity_rejects_mismatched_identity_without_reading_bin() {
        let item = TrashRef(r"1|2|C:\$Recycle.Bin\S-1-5-21-1\$RABC.txt|C:\a.txt".to_owned());
        assert_eq!(holds_identity(&item, Identity { volume: 1, file: 3 }), Some(false));
    }

    /// Only the address is read here, no bin is opened.
    #[test]
    fn an_item_in_the_bin_of_somebody_else_is_not_ours() {
        let temp = std::env::temp_dir();
        let drive = temp.ancestors().last().unwrap();
        let Identity { volume, .. } = identity(drive).unwrap();
        let original = drive.join("a.txt");
        let item = drive.join(r"$Recycle.Bin\S-1-5-21-1\$RABC.txt");
        let address = Address { identity: Identity { volume, file: 2 }, item, original: original.clone() };
        let item = address.encode().unwrap();
        assert_eq!(holds(&item), None);
        assert_eq!(restore(&item, &original), Err(TrashError::Denied));
        assert_eq!(purge(&item), Err(TrashError::Denied));
    }

    #[test]
    fn leads_nowhere_else_refuses_a_dangling_junction() {
        use std::process::{Command, Stdio};

        let temp = Temp::new("dangling");
        let gone = temp.0.join("gone");
        let link = temp.0.join("link");
        fs::create_dir(&gone).unwrap();
        let made = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([&link, &gone])
            .stdout(Stdio::null())
            .status();
        assert!(made.unwrap().success());
        fs::remove_dir(&gone).unwrap();
        assert!(!leads_nowhere_else(&link));
        assert!(!leads_nowhere_else(&link.join("child.tmp")));
    }

    #[test]
    fn remove_entry_succeeds_even_if_note_cannot_be_removed() {
        let temp = Temp::new("remove-note");
        let item = temp.0.join("$RABC.tmp");
        let note = temp.0.join("$IABC.tmp");
        fs::write(&item, "x").unwrap();
        // A directory cannot be deleted with `remove_file`.
        fs::create_dir(&note).unwrap();
        assert_eq!(remove_entry(&item, &note, false), Ok(()));
        assert!(!item.exists());
    }
}
