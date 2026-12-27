//! What the shortcuts on the desktop and in the Start menu open.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{Interface, PCWSTR};

use super::com::in_apartment;
use super::files::wide;
use super::folders::{folders, public_desktop};
use super::installer::is_inside;
use super::references::{paths, variable};
use crate::host::commands::expand;

/// The longest command line that Windows starts.
const LONGEST: usize = 32_768;

/// `None` if one of the folders cannot be listed, or if one of the shortcuts
/// cannot be read.
pub fn targets() -> Option<Vec<PathBuf>> {
    const START_MENU: &str = r"Microsoft\Windows\Start Menu";
    let folders = folders();
    let mut files = Vec::new();
    for folder in [
        folders.desktop.as_ref()?,
        &public_desktop()?,
        &folders.roaming_data.as_ref()?.join(START_MENU),
        &folders.program_data.as_ref()?.join(START_MENU),
    ] {
        collect(folder, &mut files)?;
    }
    let links = in_apartment(|| files.iter().map(|file| read(file)).collect::<Result<Vec<_>, _>>())?.ok()?;
    let general: Vec<PathBuf> = [
        folders.home,
        folders.temp,
        folders.local_data,
        folders.roaming_data,
        folders.program_data,
        folders.desktop,
        folders.documents,
        folders.downloads,
        folders.system,
    ]
    .into_iter()
    .flatten()
    .collect();
    Some(links.into_iter().flatten().flat_map(|link| link.places(&general)).collect())
}

/// What a shortcut says, as it is stored.
#[derive(Debug, Default, PartialEq, Eq)]
struct Shortcut {
    program: OsString,
    arguments: OsString,
    /// Where the program starts to work.
    folder: OsString,
}

impl Shortcut {
    /// Many shortcuts start in the home folder, and some name a place like
    /// the one for downloads. That points at nothing in particular, and would
    /// hold every file of the user.
    fn places(self, general: &[PathBuf]) -> Vec<PathBuf> {
        let folder = expand(&self.folder.to_string_lossy(), variable);
        let hints = paths([self.arguments]).into_iter().chain([PathBuf::from(folder)]);
        let hints = hints.filter(|path| !general.iter().any(|general| is_inside(general, path)));
        [PathBuf::from(self.program)].into_iter().chain(hints).filter(|path| path.is_absolute()).collect()
    }
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) -> Option<()> {
    let entries = match folder.read_dir() {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Some(()),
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
/// `Ok(None)` for one that is damaged: Windows cannot open it either. One that
/// is only out of reach right now is an error, because it may open anything.
fn read(file: &Path) -> windows::core::Result<Option<Shortcut>> {
    let link = match load(file)? {
        Ok(link) => link,
        Err(error) => match is_readable(file) {
            Ok(()) => match load(file)? {
                Ok(link) => link,
                Err(_) => return Ok(None),
            },
            Err(gone) if gone.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(error),
        },
    };
    let mut buffer = vec![0u16; LONGEST];
    // SAFETY: COM is initialised on this thread by `in_apartment`, and the
    // buffer carries its own length.
    unsafe {
        // Shortcuts to things that are no files have no path.
        let program = match link.GetPath(&mut buffer, std::ptr::null_mut(), 0) {
            Ok(()) => text(&buffer),
            Err(_) => OsString::new(),
        };
        link.GetArguments(&mut buffer)?;
        let arguments = text(&buffer);
        link.GetWorkingDirectory(&mut buffer)?;
        Ok(Some(Shortcut { program, arguments, folder: text(&buffer) }))
    }
}

/// The outer error says that shortcuts cannot be read at all, the inner one
/// that this file cannot.
fn load(file: &Path) -> windows::core::Result<windows::core::Result<IShellLinkW>> {
    let file = wide(file);
    // SAFETY: COM is initialised on this thread by `in_apartment`, and the
    // file name is null-terminated and outlives the call.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let stored: IPersistFile = link.cast()?;
        Ok(stored.Load(PCWSTR(file.as_ptr()), STGM_READ).map(|()| link))
    }
}

/// Can the contents be read? Opening alone does not tell, for example if they
/// lie in the cloud or if a part is locked.
fn is_readable(file: &Path) -> io::Result<()> {
    /// Far more than any shortcut takes.
    const MOST_BYTES: u64 = 1 << 20;
    io::copy(&mut File::open(file)?.take(MOST_BYTES), &mut io::sink()).map(|_| ())
}

fn text(buffer: &[u16]) -> OsString {
    let end = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
    OsString::from_wide(&buffer[..end])
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::windows::fs::OpenOptionsExt;

    use super::super::files::real;
    use super::*;

    fn link(program: &str, arguments: &str, folder: &str) -> Shortcut {
        Shortcut { program: program.into(), arguments: arguments.into(), folder: folder.into() }
    }

    fn places(link: Shortcut) -> Vec<String> {
        let general = [r"C:\Users\An", r"C:\Users\An\Downloads", r"C:\Windows"].map(PathBuf::from);
        link.places(&general).iter().map(|path| path.display().to_string()).collect()
    }

    #[test]
    fn arguments_and_the_working_folder_are_pointed_at() {
        let shell = r"C:\Windows\System32\cmd.exe";
        let found = places(link(shell, r"/c C:\Temp\tool\run.bat /q", r"C:\my work"));
        for path in [shell, r"C:\Temp\tool\run.bat", r"C:\my work"] {
            assert!(found.contains(&path.to_owned()), "{path}: {found:?}");
        }
        // No part of a folder's name is taken for another folder.
        assert!(!found.contains(&r"C:\my".to_owned()), "{found:?}");
    }

    #[test]
    fn a_folder_of_everything_is_not_pointed_at() {
        for folder in [r"C:\", r"C:\Users", r"c:\users\an", r"C:\Users\An\Downloads\", r"C:\WINDOWS"] {
            let named = format!("\"{}\"", folder.trim_end_matches('\\'));
            assert_eq!(places(link("", &named, folder)), [""; 0], "{folder}");
        }
        let inside = r"C:\Users\An\Downloads\tool";
        assert_eq!(places(link("", "", inside)), [inside]);
        // What the shortcut itself opens always counts.
        assert_eq!(places(link(r"C:\Users\An\Downloads", "", "")), [r"C:\Users\An\Downloads"]);
    }

    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_stored_shortcut_is_read_in_full() {
        let name = format!("tete-shortcut-{}", std::process::id());
        let scratch = Scratch(real(&std::env::temp_dir()).unwrap().join(name));
        fs::create_dir(&scratch.0).unwrap();
        let file = scratch.0.join("Bản vẽ.lnk");
        let arguments = format!(r"/c C:\Temp\tool\run.bat {}", "x".repeat(2_000));
        let wanted = link(r"C:\Temp\không có\a.exe", &arguments, r"C:\Temp\tool");
        let [program, arguments, folder, path] =
            [&wanted.program, &wanted.arguments, &wanted.folder, file.as_os_str()]
                .map(|text| wide(Path::new(text)));
        let found = in_apartment(|| {
            // SAFETY: COM is ready on this thread, and all texts are
            // null-terminated and outlive the calls.
            unsafe {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                link.SetPath(PCWSTR(program.as_ptr()))?;
                link.SetArguments(PCWSTR(arguments.as_ptr()))?;
                link.SetWorkingDirectory(PCWSTR(folder.as_ptr()))?;
                link.cast::<IPersistFile>()?.Save(PCWSTR(path.as_ptr()), true)?;
            }
            read(&file)
        });
        assert_eq!(found.unwrap().unwrap(), Some(wanted));

        // What it opens is not known, which is not the same as nothing.
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
        assert!(in_apartment(|| read(&file)).unwrap().is_err());
        drop(held);

        fs::write(&file, "no shortcut").unwrap();
        assert_eq!(in_apartment(|| read(&file)).unwrap().unwrap(), None);
        // It went away after the folder was listed.
        fs::remove_file(&file).unwrap();
        assert_eq!(in_apartment(|| read(&file)).unwrap().unwrap(), None);
    }
}
