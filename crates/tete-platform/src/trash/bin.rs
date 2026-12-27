//! The bin of one drive: whose it is, whether it is on, how much fits.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetVolumeNameForVolumeMountPointW};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::core::{Owned, PCWSTR, PWSTR};

use crate::host::windows::files::{verbatim, wide};
use crate::host::windows::registry::{Hive, Key, Value};

const POLICIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";

/// How much the bin of the drive that holds `path` still accepts.
///
/// Zero if it is switched off. This matters: with too little room Windows
/// makes some by deleting the oldest items, which may be the user's own.
pub fn room(path: &Path) -> Option<u64> {
    let root = root(path)?;
    let settings = settings(&root).ok()??;
    if !settings.enabled || disabled_by_policy().ok()? {
        return Some(0);
    }
    Some(left(settings.capacity, share_by_policy(&root).ok()?, held(&root)?))
}

/// What fits below the stricter limit. A little of it is never used: Windows
/// also stores a note for each item, and rounds sizes up in its own way.
fn left(capacity: u64, share: Option<u64>, held: u64) -> u64 {
    const SPARE_PART: u64 = 100;
    let limit = share.map_or(capacity, |share| share.min(capacity));
    (limit - limit / SPARE_PART).saturating_sub(held)
}

/// An administrator can limit every bin to a percentage of its drive. That
/// counts even if the settings of the bin itself say more.
fn share_by_policy(root: &Path) -> io::Result<Option<u64>> {
    let mut strictest: Option<u32> = None;
    for hive in [Hive::Machine, Hive::User] {
        let Some(key) = Key::open(hive, POLICIES)? else {
            continue;
        };
        match key.value("RecycleBinSize")? {
            Some(Value::Number(percent)) => {
                strictest = Some(strictest.map_or(percent, |other| other.min(percent)));
            }
            Some(_) => return Err(io::ErrorKind::InvalidData.into()),
            None => {}
        }
    }
    let Some(percent) = strictest else {
        return Ok(None);
    };
    Ok(Some(total(root)? / 100 * u64::from(percent.min(100))))
}

/// The size of the drive, or the part of it that this user may fill.
fn total(root: &Path) -> io::Result<u64> {
    let root = wide(root);
    let mut total = 0;
    // SAFETY: the path is null-terminated and the number outlives the call.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), None, Some(&raw mut total), None) }?;
    Ok(total)
}

/// The folder that holds the current user's items on the drive of `path`.
pub fn folder(path: &Path) -> Option<PathBuf> {
    Some(root(path)?.join("$Recycle.Bin").join(user()?))
}

/// `X:\` for a plain absolute path.
fn root(path: &Path) -> Option<PathBuf> {
    let literal = verbatim(path)?;
    let letter = literal.to_str()?.strip_prefix(r"\\?\")?.chars().next()?;
    Some(PathBuf::from(format!("{letter}:\\")))
}

struct Settings {
    enabled: bool,
    capacity: u64,
}

/// `Ok(None)` if Windows has not written them yet.
fn settings(root: &Path) -> io::Result<Option<Settings>> {
    const MEGABYTE: u64 = 1 << 20;
    let Some(volume) = volume(root) else {
        return Ok(None);
    };
    let path = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{volume}");
    let Some(key) = Key::open(Hive::User, &path)? else {
        return Ok(None);
    };
    let (capacity, nuke) = (key.number("MaxCapacity")?, key.number("NukeOnDelete")?);
    Ok(capacity
        .zip(nuke)
        .map(|(capacity, nuke)| Settings { enabled: nuke == 0, capacity: u64::from(capacity) * MEGABYTE }))
}

fn disabled_by_policy() -> io::Result<bool> {
    for hive in [Hive::Machine, Hive::User] {
        if let Some(key) = Key::open(hive, POLICIES)?
            && key.value("NoRecycleFiles")?.is_some()
            && key.number("NoRecycleFiles")? != Some(0)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `{…}`, the name under which Windows files the settings of a drive.
fn volume(root: &Path) -> Option<String> {
    // The documentation calls 50 characters a reasonable size for this name.
    let mut buffer = [0u16; 64];
    let root = wide(root);
    // SAFETY: the path is null-terminated and the buffer carries its length.
    unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(root.as_ptr()), &mut buffer) }.ok()?;
    let end = buffer.iter().position(|unit| *unit == 0)?;
    let name = String::from_utf16(&buffer[..end]).ok()?;
    let name = name.strip_prefix(r"\\?\Volume")?.strip_suffix('\\')?;
    Some(name.to_owned())
}

/// Bytes the current user already has in the bin of this drive.
fn held(root: &Path) -> Option<u64> {
    let root = wide(root);
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    // SAFETY: the path is null-terminated and `info` carries its own size.
    unsafe { SHQueryRecycleBinW(PCWSTR(root.as_ptr()), &raw mut info) }.ok()?;
    u64::try_from(info.i64Size).ok()
}

/// The identifier of the current user, which names the folder of their items.
pub fn user() -> Option<String> {
    // SAFETY: the token is owned and closed when it goes out of scope. The
    // buffer is aligned for `TOKEN_USER` and its size is passed along; Windows
    // fills it with a `TOKEN_USER` whose pointer stays inside the buffer. The
    // text is null-terminated, copied once and freed once.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token).ok()?;
        let token = Owned::new(token);
        // Larger than the structure and the longest identifier together.
        let mut buffer = [0u64; 32];
        let mut used = 0;
        GetTokenInformation(
            *token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size_of_val(&buffer) as u32,
            &raw mut used,
        )
        .ok()?;
        let found = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(found.User.Sid, &raw mut text).ok()?;
        let user = OsString::from_wide(text.as_wide());
        LocalFree(Some(HLOCAL(text.as_ptr().cast())));
        user.into_string().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIGABYTE: u64 = 1 << 30;

    #[test]
    fn the_stricter_limit_counts() {
        let own = left(50 * GIGABYTE, None, GIGABYTE);
        assert_eq!(left(50 * GIGABYTE, Some(80 * GIGABYTE), GIGABYTE), own);
        assert!(left(50 * GIGABYTE, Some(5 * GIGABYTE), GIGABYTE) < 4 * GIGABYTE);
        assert_eq!(left(50 * GIGABYTE, Some(0), 0), 0);
    }

    /// Windows also stores a note for each item and rounds sizes up. Filling
    /// the bin to the last byte would push out the oldest items.
    #[test]
    fn the_bin_is_never_filled_to_the_last_byte() {
        let room = left(50 * GIGABYTE, None, GIGABYTE);
        assert!(room < 49 * GIGABYTE && room > 48 * GIGABYTE);
        assert_eq!(left(50 * GIGABYTE, None, 50 * GIGABYTE), 0);
    }
}
