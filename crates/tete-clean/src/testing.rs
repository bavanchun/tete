//! Folders that tests make for themselves.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use tete_core::Host;
use tete_platform::host::SystemHost;

use crate::plain::literal;

/// The log of a journal in which no number is left.
pub const LAST_NUMBER: &str = concat!(
    r#"{"v":1,"seq":18446744073709551615,"at":"2026-12-26T10:00:00+07:00","#,
    r#""event":"pinned","name":"a","pinned":true}"#,
    "\n"
);

/// A new folder that disappears with everything in it.
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let temp = SystemHost.folders().temp.unwrap();
        let id = (std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
        let path = temp.join(format!("tete-{name}-{}-{}", id.0, id.1));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // Removes links as links.
        let _ = fs::remove_dir_all(literal(&self.0));
    }
}
