//! Asking the shell to recycle one item.

use std::path::{Path, PathBuf};

use tete_core::TrashError;
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SHARING_VIOLATION,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_Transfer, COPYENGINE_E_ACCESS_DENIED_SRC, COPYENGINE_E_ACCESSDENIED_READONLY,
    COPYENGINE_E_PATH_NOT_FOUND_SRC, COPYENGINE_E_PATH_TOO_DEEP_SRC,
    COPYENGINE_E_RECYCLE_BIN_NOT_FOUND, COPYENGINE_E_RECYCLE_FORCE_NUKE,
    COPYENGINE_E_RECYCLE_PATH_TOO_LONG, COPYENGINE_E_RECYCLE_SIZE_TOO_BIG,
    COPYENGINE_E_REQUIRES_ELEVATION, COPYENGINE_E_SHARING_VIOLATION_SRC,
    FOLDERID_RecycleBinFolder, IShellItem, ITransferSource, KF_FLAG_DEFAULT,
    SHCreateItemFromParsingName, SHGetKnownFolderItem, SIGDN_FILESYSPATH, TSF_NORMAL,
};
use windows::core::{Error, HRESULT, PCWSTR};

use crate::host::windows::com::in_apartment;
use crate::host::windows::files::wide;

/// Moves `path` into the bin and returns where it is now.
///
/// `RecycleItem` either recycles or fails and leaves the item where it was.
/// It never deletes and never asks.
pub fn recycle(path: &Path) -> Result<PathBuf, TrashError> {
    in_apartment(|| transfer(path).map_err(|error| reason(&error)))
        .unwrap_or_else(|| Err(TrashError::Other("the shell is not available".to_owned())))
}

fn transfer(path: &Path) -> windows::core::Result<PathBuf> {
    let path = wide(path);
    // SAFETY: COM is initialised on this thread by `in_apartment`, the path is
    // null-terminated and outlives the calls, and the returned text is copied
    // before it is freed exactly once.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None)?;
        let source: ITransferSource = item.GetParent()?.BindToHandler(None, &BHID_Transfer)?;
        let bin: IShellItem =
            SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        let moved = source.RecycleItem(&item, &bin, TSF_NORMAL.0 as u32)?;
        let name = moved.GetDisplayName(SIGDN_FILESYSPATH)?;
        let place = name.to_string();
        CoTaskMemFree(Some(name.as_ptr().cast()));
        Ok(PathBuf::from(place?))
    }
}

fn reason(error: &Error) -> TrashError {
    const IN_USE: [HRESULT; 2] = [
        COPYENGINE_E_SHARING_VIOLATION_SRC,
        ERROR_SHARING_VIOLATION.to_hresult(),
    ];
    const DENIED: [HRESULT; 4] = [
        COPYENGINE_E_ACCESS_DENIED_SRC,
        COPYENGINE_E_ACCESSDENIED_READONLY,
        COPYENGINE_E_REQUIRES_ELEVATION,
        ERROR_ACCESS_DENIED.to_hresult(),
    ];
    const REFUSED: [HRESULT; 5] = [
        COPYENGINE_E_RECYCLE_BIN_NOT_FOUND,
        COPYENGINE_E_RECYCLE_FORCE_NUKE,
        COPYENGINE_E_RECYCLE_PATH_TOO_LONG,
        COPYENGINE_E_RECYCLE_SIZE_TOO_BIG,
        COPYENGINE_E_PATH_TOO_DEEP_SRC,
    ];
    const MISSING: [HRESULT; 3] = [
        COPYENGINE_E_PATH_NOT_FOUND_SRC,
        ERROR_FILE_NOT_FOUND.to_hresult(),
        ERROR_PATH_NOT_FOUND.to_hresult(),
    ];
    let code = error.code();
    if IN_USE.contains(&code) {
        TrashError::InUse
    } else if DENIED.contains(&code) {
        TrashError::Denied
    } else if REFUSED.contains(&code) {
        TrashError::Refused
    } else if MISSING.contains(&code) {
        TrashError::Missing
    } else {
        TrashError::Other(format!("shell error {:#010x}", code.0))
    }
}
