//! Ensures browser cache findings offered by `tete-scan` are not forbidden
//! unconditionally by `tete-clean`.

#![cfg(windows)]
// Clippy does not count helper functions in here as tests.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::SystemTime;

use tete_clean::Protected;
use tete_core::host::{Folders, InstalledApp, Launch, Process, Reference};
use tete_core::{Area, Drive, Host, Identity};
use tete_platform::host::SystemHost;
use tete_scan::Event;

const MB: usize = 1 << 20;

struct FakeHost {
    folders: Folders,
    drives: Vec<Drive>,
}

impl Host for FakeHost {
    fn folders(&self) -> Folders {
        self.folders.clone()
    }
    fn drives(&self) -> Vec<Drive> {
        self.drives.clone()
    }
    fn processes(&self) -> Option<Vec<Process>> {
        Some(Vec::new())
    }
    fn installed(&self) -> Option<Vec<InstalledApp>> {
        Some(Vec::new())
    }
    fn references(&self) -> Option<Vec<Reference>> {
        Some(Vec::new())
    }
    fn launches(&self) -> Option<Vec<Launch>> {
        Some(Vec::new())
    }
    fn installer_busy(&self) -> Option<bool> {
        Some(false)
    }
    fn identity(&self, path: &Path) -> Option<Identity> {
        SystemHost.identity(path)
    }
    fn in_use(&self, file: &Path) -> Option<bool> {
        SystemHost.in_use(file)
    }
    fn detour(&self, path: &Path) -> Option<bool> {
        SystemHost.detour(path)
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("tete-zalo-{name}-{pid}-{n}"));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn zalo_caches_offered_by_scan_are_not_forbidden_by_cleaner() {
    let scratch = Scratch::new("cache");
    let home = scratch.0.join("home");
    let folders = Folders {
        home: Some(home.clone()),
        temp: Some(scratch.0.join("Temp")),
        local_data: Some(scratch.0.join("Local")),
        roaming_data: Some(scratch.0.join("Roaming")),
        program_data: Some(scratch.0.join("ProgramData")),
        programs: vec![scratch.0.join("Programs")],
        system: Some(scratch.0.join("Windows")),
        system_drive: Some(scratch.0.join("Drive")),
        desktop: Some(home.join("Desktop")),
        documents: Some(home.join("Documents")),
        downloads: Some(home.join("Downloads")),
        synced: vec![home.join("OneDrive")],
    };
    for rel in ["Roaming/ZaloData/GPUCache/data_0", "Local/ZaloPC/GPUCache/data_0"] {
        let file = scratch.0.join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, vec![0x5a; 2 * MB]).unwrap();
    }
    let drive = scratch.0.ancestors().last().unwrap().to_path_buf();
    let host = FakeHost {
        folders: folders.clone(),
        drives: vec![Drive { name: "test".into(), root: drive, total: 1, free: 1, system: true }],
    };
    let from = Area::ALL.iter().position(|area| *area == Area::Browsers).unwrap();
    let stop = AtomicBool::new(false);
    let found = Mutex::new(Vec::new());
    tete_scan::scan(&host, SystemTime::now(), from, &stop, &|event| match event {
        Event::Entered(next) if next != Area::Browsers => stop.store(true, Ordering::Relaxed),
        Event::Found(finding) => found.lock().unwrap().push(*finding),
        _ => {}
    });
    let protected = Protected::new(&folders).unwrap();
    for finding in found.into_inner().unwrap() {
        for target in finding.targets {
            assert!(!protected.forbids(&target.path), "{}", target.path.display());
        }
    }
}
