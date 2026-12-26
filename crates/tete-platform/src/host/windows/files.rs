//! Questions about one file or folder.

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, PathBuf, Prefix};

use tete_core::Identity;
use windows::Wdk::Storage::FileSystem::{
    FileProcessIdsUsingFileInformation, NtQueryInformationFile, RtlSetThreadPlaceholderCompatibilityMode,
};
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION, ERROR_USER_MAPPED_FILE, HANDLE,
};
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_WRITE_DATA, FileIdInfo,
    FindClose, FindFirstFileW, GetFileAttributesW, GetFileInformationByHandleEx, INVALID_FILE_ATTRIBUTES,
    WIN32_FIND_DATAW,
};
use windows::Win32::System::IO::IO_STATUS_BLOCK;
use windows::core::PCWSTR;

const SHARE_ALL: u32 = FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0;

/// Links and every kind of file whose content may live in the cloud.
///
/// Windows uses the bit of `RECALL_ON_OPEN` for something else as well. That
/// is a reason to stop too, never a reason to go on.
const DETOURS: u32 = FILE_ATTRIBUTE_REPARSE_POINT.0
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0
    | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
    | FILE_ATTRIBUTE_OFFLINE.0;

pub fn identity(path: &Path) -> Option<Identity> {
    let file = open(path, FILE_READ_ATTRIBUTES.0, SHARE_ALL).ok()?;
    identity_of(&file)
}

pub(crate) fn identity_of(file: &File) -> Option<Identity> {
    let mut info = FILE_ID_INFO::default();
    // SAFETY: the handle is open for the whole call, and the buffer has the
    // type and size that `FileIdInfo` asks for.
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileIdInfo,
            (&raw mut info).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    }
    .ok()?;
    Some(Identity { volume: info.VolumeSerialNumber, file: u128::from_le_bytes(info.FileId.Identifier) })
}

/// Two questions, because one is not enough. Asking for `DELETE` without
/// sharing finds every open handle. It does not find a running program or a
/// loaded library, which keep no handle; asking for write access does.
///
/// Both handles are closed at once. Nothing is written and nothing is marked
/// for deletion.
pub fn in_use(file: &Path) -> Option<bool> {
    match open(file, DELETE.0, 0) {
        Ok(_) => {}
        Err(error) if is_busy(&error) => return Some(true),
        Err(_) => return None,
    }
    match open(file, FILE_WRITE_DATA.0, SHARE_ALL) {
        Ok(_) => Some(false),
        Err(error) if is_busy(&error) => Some(true),
        // Read-only files never grant write access, so ask the slow way.
        Err(error) if is_error(&error, ERROR_ACCESS_DENIED.0) => has_users(file),
        Err(_) => None,
    }
}

/// Does any process use this file, be it through a handle or as a program?
fn has_users(file: &Path) -> Option<bool> {
    let handle = open(file, FILE_READ_ATTRIBUTES.0, SHARE_ALL).ok()?;
    // A count followed by process ids. One slot is enough to learn whether the
    // count is zero; when more would follow, the call fails and we say so.
    let mut ids = [0usize; 64];
    let mut status = IO_STATUS_BLOCK::default();
    // SAFETY: the handle is open for the whole call, the buffer is writable,
    // aligned for process ids, and its size is passed along.
    let result = unsafe {
        NtQueryInformationFile(
            HANDLE(handle.as_raw_handle()),
            &raw mut status,
            ids.as_mut_ptr().cast(),
            size_of_val(&ids) as u32,
            FileProcessIdsUsingFileInformation,
        )
    };
    // The count is 32 bits wide; the rest of the first slot is padding.
    result.is_ok().then_some(ids[0] as u32 != 0)
}

/// Reads the attributes twice: `RECALL_ON_OPEN` only shows up in a folder
/// listing, and a drive's root can only be asked directly.
pub fn detour(path: &Path) -> Option<bool> {
    let _exposed = ExposedPlaceholders::new()?;
    let path = verbatim(path)?;
    let mut attributes = attributes(&path)?;
    if path.file_name().is_some() {
        attributes |= listed_attributes(&path)?;
    }
    Some(attributes & DETOURS != 0)
}

fn attributes(path: &Path) -> Option<u32> {
    let path = wide(path);
    // SAFETY: the string is null-terminated and outlives the call.
    let attributes = unsafe { GetFileAttributesW(PCWSTR(path.as_ptr())) };
    (attributes != INVALID_FILE_ATTRIBUTES).then_some(attributes)
}

fn listed_attributes(path: &Path) -> Option<u32> {
    // These would turn the question into a search for something else.
    if path.file_name()?.encode_wide().any(is_wildcard) {
        return None;
    }
    let path = wide(path);
    let mut found = WIN32_FIND_DATAW::default();
    // SAFETY: the string is null-terminated, `found` is a valid place for the
    // answer, and the search handle is closed right away.
    unsafe {
        let search = FindFirstFileW(PCWSTR(path.as_ptr()), &raw mut found).ok()?;
        FindClose(search).ok()?;
    }
    Some(found.dwFileAttributes)
}

fn is_wildcard(unit: u16) -> bool {
    b"*?<>\"".map(u16::from).contains(&unit)
}

/// Windows may hide from a program that a file is only a placeholder. While
/// this value lives, the current thread sees them as they are.
struct ExposedPlaceholders {
    before: i8,
}

impl ExposedPlaceholders {
    const EXPOSE: i8 = 2;

    fn new() -> Option<Self> {
        // SAFETY: takes no pointers and affects the current thread only.
        let before = unsafe { RtlSetThreadPlaceholderCompatibilityMode(Self::EXPOSE) };
        // Negative values are errors.
        (before >= 0).then_some(Self { before })
    }
}

impl Drop for ExposedPlaceholders {
    fn drop(&mut self) {
        // SAFETY: puts back the mode that was active before, on this thread.
        unsafe { RtlSetThreadPlaceholderCompatibilityMode(self.before) };
    }
}

/// Opens the thing itself, be it a file, a folder or a link.
pub(crate) fn open(path: &Path, access: u32, share: u32) -> io::Result<File> {
    let path = verbatim(path).ok_or(io::ErrorKind::InvalidInput)?;
    OpenOptions::new()
        .access_mode(access)
        .share_mode(share)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
}

fn is_busy(error: &io::Error) -> bool {
    [ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION, ERROR_USER_MAPPED_FILE]
        .iter()
        .any(|code| is_error(error, code.0))
}

pub(crate) fn is_error(error: &io::Error, code: u32) -> bool {
    error.raw_os_error() == Some(code as i32)
}

/// The same path in the form that Windows takes literally. Without it a name
/// ending in a dot would silently mean another file.
///
/// `None` unless the path is plain and absolute on a drive letter.
pub(crate) fn verbatim(path: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    let drive = match parts.next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => char::from(letter),
            _ => return None,
        },
        _ => return None,
    };
    if parts.next()? != Component::RootDir {
        return None;
    }
    let mut out = OsString::from(format!(r"\\?\{drive}:"));
    let mut bare = true;
    for part in parts {
        let Component::Normal(name) = part else {
            return None;
        };
        out.push("\\");
        out.push(name);
        bare = false;
    }
    if bare {
        out.push("\\");
    }
    Some(PathBuf::from(out))
}

/// The path as it is really spelled on disk, in the usual form `X:\…`.
/// Follows links and resolves short names. `None` if it does not exist.
pub(crate) fn real(path: &Path) -> Option<PathBuf> {
    plain(&path.canonicalize().ok()?)
}

/// Do both spell the same place, apart from capitals?
pub(crate) fn same(a: &Path, b: &Path) -> bool {
    let lower = |path: &Path| Some(verbatim(path)?.to_str()?.to_lowercase());
    lower(a).is_some() && lower(a) == lower(b)
}

/// Drops the `\\?\` that marks a literal path on a drive letter.
fn plain(path: &Path) -> Option<PathBuf> {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return None;
    };
    match prefix.kind() {
        Prefix::Disk(_) => Some(path.to_path_buf()),
        Prefix::VerbatimDisk(letter) => {
            let root = PathBuf::from(format!("{}:\\", char::from(letter)));
            Some(root.join(path.components().skip(2).collect::<PathBuf>()))
        }
        _ => None,
    }
}

/// Null-terminated, for the system.
pub(crate) fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_literal_path_keeps_odd_names() {
        let made = |path: &str| verbatim(Path::new(path)).map(|p| p.display().to_string());
        assert_eq!(made(r"C:\a\b.").as_deref(), Some(r"\\?\C:\a\b."));
        assert_eq!(made(r"\\?\C:\a").as_deref(), Some(r"\\?\C:\a"));
        assert_eq!(made(r"C:\").as_deref(), Some(r"\\?\C:\"));
        assert_eq!(made(r"C:\a\..\b"), None);
        assert_eq!(made(r"C:a"), None);
        assert_eq!(made(r"\\server\share\a"), None);
        assert_eq!(made(r"\\.\C:\a"), None);
        assert_eq!(made(r"a\b"), None);
    }

    #[test]
    fn a_plain_path_has_no_marker() {
        assert_eq!(plain(Path::new(r"\\?\C:\a\b")), Some(PathBuf::from(r"C:\a\b")));
        assert_eq!(plain(Path::new(r"\\?\UNC\server\share")), None);
    }

    #[test]
    fn an_idle_read_only_file_is_not_in_use() {
        use std::fs;

        struct Cleanup {
            dir: PathBuf,
            file: PathBuf,
        }

        impl Drop for Cleanup {
            fn drop(&mut self) {
                use windows::Win32::Storage::FileSystem::{
                    FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_READONLY, FILE_FLAGS_AND_ATTRIBUTES,
                    SetFileAttributesW,
                };

                if let Some(attrs) = attributes(&self.file) {
                    let path = wide(&self.file);
                    let next = attrs & !FILE_ATTRIBUTE_READONLY.0;
                    let next = if next == 0 { FILE_ATTRIBUTE_NORMAL.0 } else { next };
                    // SAFETY: `path` is null-terminated and outlives the call.
                    let _ =
                        unsafe { SetFileAttributesW(PCWSTR(path.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(next)) };
                }
                let _ = fs::remove_dir_all(&self.dir);
            }
        }

        let dir = real(&std::env::temp_dir()).unwrap().join(format!("tete-ro-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let file = dir.join("readonly.tmp");
        let _cleanup = Cleanup { dir, file: file.clone() };
        fs::write(&file, "hello").unwrap();
        let mut perms = fs::metadata(&file).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&file, perms).unwrap();

        let open = OpenOptions::new().read(true).share_mode(SHARE_ALL).open(&file).unwrap();
        assert_eq!(in_use(&file), Some(true));
        drop(open);
        assert_eq!(in_use(&file), Some(false));
    }
}
