//! What was done on the invented PC before today.

use std::time::Duration;

use chrono::{DateTime, Local};
use tete_core::{Record, RecordKind, RecordState};

use super::mib;

/// Oldest first, numbered from 1. Nothing of it is left in the Recycle Bin.
pub fn older(now: DateTime<Local>) -> Vec<Record> {
    let ago = |days: u64, minutes: u64| now - Duration::from_secs(days * 86_400 + minutes * 60);
    let startup_off = |id: &str, name: &str| RecordKind::Startup {
        id: id.to_owned(),
        name: name.to_owned(),
        enabled: false,
    };
    let entries = [
        (
            ago(19, 130),
            RecordKind::Recycled { items: 4, bytes: mib(3480), moved: Vec::new() },
            RecordState::Final,
        ),
        (ago(19, 127), RecordKind::Purged { items: 4, bytes: mib(3480) }, RecordState::Final),
        (ago(6, 95), startup_off("steam", "Steam"), RecordState::Open),
        (ago(6, 94), startup_off("onedrive", "OneDrive"), RecordState::Open),
        (ago(2, 41), RecordKind::Pinned { name: "UniKey".to_owned(), pinned: true }, RecordState::Open),
    ];
    (1..).zip(entries).map(|(id, (at, kind, state))| Record { id, at, kind, state }).collect()
}
