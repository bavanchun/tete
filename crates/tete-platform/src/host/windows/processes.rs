//! Running programs.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use tete_core::host::Process;
use windows::Win32::Foundation::{ERROR_NO_MORE_FILES, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{Owned, PWSTR};

/// A process whose path is refused to us keeps `path: None`. Its name is
/// always known.
pub fn processes() -> Option<Vec<Process>> {
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = Vec::new();
    // SAFETY: the snapshot is owned and closed when it goes out of scope, and
    // `entry` carries its own size as the calls require.
    unsafe {
        let snapshot = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?);
        Process32FirstW(*snapshot, &raw mut entry).ok()?;
        loop {
            found.push(process(&entry));
            match Process32NextW(*snapshot, &raw mut entry) {
                Ok(()) => {}
                Err(error) if error.code() == ERROR_NO_MORE_FILES.to_hresult() => break,
                // The list is cut short, and the missing one could matter.
                Err(_) => return None,
            }
        }
    }
    Some(found)
}

fn process(entry: &PROCESSENTRY32W) -> Process {
    let end = entry.szExeFile.iter().position(|unit| *unit == 0);
    let name = &entry.szExeFile[..end.unwrap_or(entry.szExeFile.len())];
    Process {
        name: String::from_utf16_lossy(name).to_lowercase(),
        path: path(entry.th32ProcessID),
    }
}

fn path(id: u32) -> Option<PathBuf> {
    // The longest path that Windows knows.
    let mut buffer = vec![0u16; 32_768];
    let mut length = buffer.len() as u32;
    // SAFETY: the process handle is owned and closed when it goes out of
    // scope, and `length` tells the size of `buffer`.
    unsafe {
        let process: Owned<HANDLE> =
            Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?);
        QueryFullProcessImageNameW(
            *process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut length,
        )
        .ok()?;
    }
    Some(PathBuf::from(OsString::from_wide(
        buffer.get(..length as usize)?,
    )))
}
