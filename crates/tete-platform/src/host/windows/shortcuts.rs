//! What the shortcuts on the desktop and in the Start menu open.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{Interface, PCWSTR};

use super::com::in_apartment;
use super::files::wide;
use super::folders::{folders, public_desktop};

/// `None` if one of the folders cannot be listed. A single shortcut that
/// cannot be read is skipped: Windows cannot open it either.
pub fn targets() -> Option<Vec<PathBuf>> {
    const START_MENU: &str = r"Microsoft\Windows\Start Menu";
    let folders = folders();
    let mut files = Vec::new();
    for folder in [
        folders.desktop?,
        public_desktop()?,
        folders.roaming_data?.join(START_MENU),
        folders.program_data?.join(START_MENU),
    ] {
        collect(&folder, &mut files)?;
    }
    in_apartment(move || files.iter().filter_map(|file| target(file)).collect())
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) -> Option<()> {
    let entries = match folder.read_dir() {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Some(()),
        Err(_) => return None,
    };
    for entry in entries {
        let entry = entry.ok()?;
        let kind = entry.file_type().ok()?;
        let path = entry.path();
        if kind.is_dir() {
            // Only the Start menu is searched in depth. Folders on the desktop
            // hold the user's own files, not places Windows starts from.
            if folder.ends_with("Start Menu") || folder.iter().any(|p| p == "Start Menu") {
                collect(&path, files)?;
            }
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            files.push(path);
        }
    }
    Some(())
}

/// Reads the shortcut without resolving it, so nothing is searched or changed.
fn target(file: &Path) -> Option<PathBuf> {
    let file = wide(file);
    let mut buffer = [0u16; 1024];
    // SAFETY: COM is initialised on this thread by `in_apartment`, the file
    // name is null-terminated, and the buffer carries its own length.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let stored: IPersistFile = link.cast().ok()?;
        stored.Load(PCWSTR(file.as_ptr()), STGM_READ).ok()?;
        link.GetPath(&mut buffer, std::ptr::null_mut(), 0).ok()?;
    }
    let end = buffer.iter().position(|unit| *unit == 0)?;
    let path = PathBuf::from(OsString::from_wide(&buffer[..end]));
    path.is_absolute().then_some(path)
}
