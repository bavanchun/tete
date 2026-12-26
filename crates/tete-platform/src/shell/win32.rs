//! Showing things through the Windows shell.

use std::path::Path;

use windows::Win32::UI::Shell::{
    ILCreateFromPathW, ILFree, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, SHOpenFolderAndSelectItems,
    ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR};

use super::ShellError;
use crate::host::windows::com::in_apartment;

pub fn open(path: &Path) -> Result<(), ShellError> {
    execute(&HSTRING::from(path))
}

pub fn open_uri(uri: &str) -> Result<(), ShellError> {
    execute(&HSTRING::from(uri))
}

pub fn reveal(path: &Path) -> Result<(), ShellError> {
    let path = HSTRING::from(path);
    shell_thread(|| {
        // SAFETY: the path is terminated. The list it returns is freed once,
        // after its only use.
        unsafe {
            let item = ILCreateFromPathW(&path);
            if item.is_null() {
                return Err(ShellError::Missing);
            }
            // With no list of children, the folder above opens and this item
            // is selected in it.
            let shown = SHOpenFolderAndSelectItems(item, None, 0);
            ILFree(Some(item));
            shown.map_err(failed)
        }
    })
}

fn execute(target: &HSTRING) -> Result<(), ShellError> {
    shell_thread(|| {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            // The thread ends right after, so the work must be done by then.
            fMask: SEE_MASK_NOASYNC,
            lpFile: PCWSTR(target.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: `info` is filled in, and its string outlives the call.
        unsafe { ShellExecuteExW(&mut info) }.map_err(failed)
    })
}

fn shell_thread(
    work: impl FnOnce() -> Result<(), ShellError> + Send,
) -> Result<(), ShellError> {
    in_apartment(work).unwrap_or_else(|| Err(ShellError::Failed("no shell thread".to_owned())))
}

fn failed(error: windows::core::Error) -> ShellError {
    ShellError::Failed(error.to_string())
}
