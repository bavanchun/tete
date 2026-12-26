//! Is something being installed, or waiting for a restart to finish?

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND};
use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::core::{Owned, w};

use super::folders::folders;
use super::processes::processes;
use super::registry::{Hive, Key, Value};

/// Keys that exist only while an installation runs or waits for a restart.
const BUSY_KEYS: [&str; 3] = [
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Installer\InProgress",
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending",
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired",
];

pub fn installer_busy() -> Option<bool> {
    // One certain yes is enough, even if another source cannot be read.
    let answers = [msi_running(), key_present(), setup_running(), files_pending()];
    if answers.contains(&Some(true)) {
        return Some(true);
    }
    answers
        .iter()
        .all(|answer| *answer == Some(false))
        .then_some(false)
}

/// Windows Installer holds this mutex while it works. It is only looked at:
/// taking it, even for an instant, could make a real installation fail.
fn msi_running() -> Option<bool> {
    // SAFETY: the name is a null-terminated literal, and a handle that comes
    // back is owned and closed at once.
    let mutex = unsafe {
        OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!(r"Global\_MSIExecute"))
            .map(|handle| Owned::new(handle))
    };
    match mutex {
        Ok(_) => Some(true),
        Err(error) if error.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Some(false),
        // It is there, and somebody else owns it.
        Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => Some(true),
        Err(_) => None,
    }
}

fn key_present() -> Option<bool> {
    for path in BUSY_KEYS {
        if Key::open(Hive::Machine, path).ok()?.is_some() {
            return Some(true);
        }
    }
    Some(false)
}

fn setup_running() -> Option<bool> {
    Some(processes()?.iter().any(|process| is_setup(&process.name)))
}

/// `msiexec.exe` is left out: its service idles for minutes after the work is
/// done, and the mutex already tells when it is busy.
fn is_setup(program: &str) -> bool {
    let name = program.strip_suffix(".exe").unwrap_or(program);
    // Windows' own servicing, which replaces files of the system.
    if matches!(name, "tiworker" | "trustedinstaller") {
        return true;
    }
    // `setup`, `vs_setup`, `setup-x64`, `installer`, `uninstall`, but not the
    // permanent services that merely have the word inside, `…installerservice`.
    name.split(['-', '_', ' ', '.', '(']).any(|word| {
        ["setup", "install", "installer", "uninstall", "uninstaller"].contains(&word)
    }) || name.ends_with("setup")
        || name.ends_with("installer")
}

fn files_pending() -> Option<bool> {
    let folders = folders();
    let temp = [
        folders.temp?,
        folders.system.as_ref()?.join("Temp"),
        folders.system?.join("SystemTemp"),
    ];
    let pending = pending_renames().ok()?;
    Some(pending.iter().any(|rename| !rename.is_cleanup(&temp)))
}

/// Something Windows will do to a file at the next start.
pub(super) struct Rename {
    pub from: PathBuf,
    /// `None` means that the file will be deleted.
    pub to: Option<PathBuf>,
}

impl Rename {
    /// Deleting a leftover from a temporary folder keeps nobody waiting. Any
    /// other entry is the last step of an installation, including a file that
    /// is moved out of a temporary folder to its final place.
    fn is_cleanup(&self, temp: &[PathBuf]) -> bool {
        self.to.is_none() && temp.iter().any(|temp| is_inside(&self.from, temp))
    }
}

fn is_inside(path: &Path, folder: &Path) -> bool {
    let lower = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    lower(path).starts_with(lower(folder))
}

pub(super) fn pending_renames() -> io::Result<Vec<Rename>> {
    let path = r"SYSTEM\CurrentControlSet\Control\Session Manager";
    let Some(manager) = Key::open(Hive::Machine, path)? else {
        // The key is part of every Windows, so its absence tells nothing.
        return Err(io::ErrorKind::NotFound.into());
    };
    let mut found = Vec::new();
    for name in [
        "PendingFileRenameOperations",
        "PendingFileRenameOperations2",
    ] {
        match manager.value(name)? {
            Some(Value::List(entries)) => found.extend(renames(&entries)),
            Some(_) => return Err(io::ErrorKind::InvalidData.into()),
            None => {}
        }
    }
    Ok(found)
}

/// The list alternates between a source and a target, which may be empty.
fn renames(entries: &[OsString]) -> Vec<Rename> {
    entries
        .chunks(2)
        .filter(|pair| !pair[0].is_empty())
        .map(|pair| Rename {
            from: PathBuf::from(plain(&pair[0])),
            to: pair
                .get(1)
                .filter(|to| !to.is_empty())
                .map(|to| PathBuf::from(plain(to))),
        })
        .collect()
}

/// Removes the kernel's prefix, and the marks for "may replace" and "session".
fn plain(entry: &OsString) -> String {
    let text = entry.to_string_lossy();
    let text = text.trim_start_matches(['!', '*']);
    // `*1\??\C:\…` carries a digit in front.
    let text = text.find(r"\??\").map_or(text, |at| &text[at + 4..]);
    text.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn busy(entries: &[&str]) -> bool {
        let entries: Vec<_> = entries.iter().map(OsString::from).collect();
        let temp = [PathBuf::from(r"C:\Temp")];
        renames(&entries).iter().any(|r| !r.is_cleanup(&temp))
    }

    #[test]
    fn only_deleting_temporary_files_is_harmless() {
        assert!(!busy(&[]));
        assert!(!busy(&["", ""]));
        assert!(!busy(&[r"\??\C:\temp\a.dll", ""]));
        assert!(!busy(&[r"\??\C:\Temp\a.dll"]));
        assert!(busy(&[r"\??\C:\Temp\a.dll", r"!\??\C:\Windows\a.dll"]));
        assert!(busy(&[r"\??\C:\Program Files\A\a.dll", ""]));
        assert!(busy(&[r"\??\C:\Temp\x", "", r"*1\??\C:\Config.Msi\1.rbf", ""]));
        assert!(busy(&[r"\??\C:\Temporary\a.dll", ""]));
    }

    #[test]
    fn setup_programs_are_recognised_by_name() {
        for name in [
            "setup.exe",
            "vs_setup.exe",
            "appsetup.exe",
            "setup-x64.exe",
            "driver installer.exe",
            "tiworker.exe",
        ] {
            assert!(is_setup(name), "{name}");
        }
        for name in ["msiexec.exe", "explorer.exe", "vendorinstallerservice.exe"] {
            assert!(!is_setup(name), "{name}");
        }
    }
}
