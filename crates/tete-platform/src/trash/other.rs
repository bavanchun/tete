//! Systems whose trash is not supported yet.

use std::path::Path;

use tete_core::{Identity, TrashError, TrashRef};

pub fn recycle(_path: &Path) -> Result<TrashRef, TrashError> {
    Err(TrashError::Unsupported)
}

pub fn restore(_item: &TrashRef, _original: &Path) -> Result<(), TrashError> {
    Err(TrashError::Unsupported)
}

pub fn purge(_item: &TrashRef) -> Result<(), TrashError> {
    Err(TrashError::Unsupported)
}

pub fn find(_original: &Path, _identity: Identity) -> Result<Option<TrashRef>, TrashError> {
    Err(TrashError::Unsupported)
}

pub fn holds(_item: &TrashRef) -> Option<bool> {
    None
}

pub fn room(_path: &Path) -> Option<u64> {
    None
}
