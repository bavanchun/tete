//! End-to-end checks that cleaning re-verifies companion files produced by
//! `tete-scan` (`user.duplicate`, `win.revit.backup`, `win.autocad.backup`).

#![cfg(windows)]
// Clippy does not count helper functions in here as tests.
#![allow(clippy::unwrap_used)]

use std::fs::{self, FileTimes, OpenOptions};
use std::io::Write;
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use tete_clean::{Cleaner, Journal};
use tete_core::host::{Folders, InstalledApp, Launch, Process, Reference};
use tete_core::{Area, Drive, ExpectedItem, Finding, Host, Identity, Trash, TrashError, TrashRef};
use tete_platform::host::SystemHost;
use tete_scan::Event;

const MB: usize = 1 << 20;

fn real_path(path: &Path) -> PathBuf {
    let full = fs::canonicalize(path).unwrap();
    let text = full.to_string_lossy();
    text.strip_prefix(r"\\?\").map_or(full.clone(), PathBuf::from)
}

fn make_old(path: &Path, days: u64) {
    const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let at = SystemTime::now() - Duration::from_secs(days * 86_400);
    let handle = OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .unwrap();
    handle.set_times(FileTimes::new().set_created(at).set_modified(at)).unwrap();
}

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

struct FakeTrash {
    folder: PathBuf,
    log: Mutex<Vec<PathBuf>>,
}

impl FakeTrash {
    fn place(&self, item: &TrashRef) -> PathBuf {
        self.folder.join(&item.0)
    }
}

impl Trash for FakeTrash {
    fn recycle(&self, path: &Path, expected: &ExpectedItem) -> Result<TrashRef, TrashError> {
        if SystemHost.identity(path) != Some(expected.identity) {
            return Err(TrashError::Changed);
        }
        let mut log = self.log.lock().unwrap();
        let item = TrashRef(log.len().to_string());
        fs::rename(path, self.place(&item)).map_err(|error| TrashError::Other(error.to_string()))?;
        log.push(path.to_path_buf());
        Ok(item)
    }
    fn restore(&self, _item: &TrashRef, _original: &Path) -> Result<(), TrashError> {
        Err(TrashError::Unsupported)
    }
    fn purge(&self, _item: &TrashRef) -> Result<(), TrashError> {
        Err(TrashError::Unsupported)
    }
    fn holds(&self, item: &TrashRef) -> Option<bool> {
        Some(self.place(item).exists())
    }
    fn holds_identity(&self, item: &TrashRef, expected: Identity) -> Option<bool> {
        if !self.holds(item)? {
            return Some(false);
        }
        Some(SystemHost.identity(&self.place(item))? == expected)
    }
    fn room(&self, _path: &Path) -> Option<u64> {
        Some(1 << 30)
    }
}

struct Scratch {
    root: PathBuf,
    host: Arc<FakeHost>,
    trash: Arc<FakeTrash>,
}

impl Scratch {
    fn new(name: &str) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let base = real_path(&std::env::temp_dir());
        let root = base.join(format!("tete-companion-{name}-{pid}-{n}"));
        let home = root.join("home");
        for dir in ["home/Documents", "home/Desktop", "home/Downloads", "Temp", "bin", "journal"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        let drive = root.ancestors().last().unwrap().to_path_buf();
        let folders = Folders {
            home: Some(home.clone()),
            temp: Some(root.join("Temp")),
            local_data: Some(root.join("Local")),
            roaming_data: Some(root.join("Roaming")),
            program_data: Some(root.join("ProgramData")),
            programs: vec![root.join("Programs")],
            system: Some(root.join("Windows")),
            system_drive: Some(root.join("Drive")),
            desktop: Some(home.join("Desktop")),
            documents: Some(home.join("Documents")),
            downloads: Some(home.join("Downloads")),
            synced: vec![home.join("OneDrive")],
        };
        let host = Arc::new(FakeHost {
            folders,
            drives: vec![Drive { name: "test".into(), root: drive, total: 1, free: 1, system: true }],
        });
        let trash = Arc::new(FakeTrash { folder: root.join("bin"), log: Mutex::new(Vec::new()) });
        Self { root, host, trash }
    }

    fn write(&self, rel: &str, bytes: &[u8], age_days: u64) -> PathBuf {
        let path = self.root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        make_old(&path, age_days);
        path
    }

    fn scan_area(&self, area: Area) -> Vec<Finding> {
        let from = Area::ALL.iter().position(|entry| *entry == area).unwrap();
        let stop = AtomicBool::new(false);
        let found = Mutex::new(Vec::new());
        tete_scan::scan(&*self.host, SystemTime::now(), from, &stop, &|event| match event {
            Event::Entered(next) if next != area => stop.store(true, Ordering::Relaxed),
            Event::Found(finding) => found.lock().unwrap().push(*finding),
            _ => {}
        });
        found.into_inner().unwrap()
    }

    fn recycle(&self, findings: &[Finding]) -> u32 {
        let journal = Arc::new(Journal::open(&self.root.join("journal")).unwrap());
        let cleaner = Cleaner::new(self.host.clone(), self.trash.clone(), journal);
        cleaner.recycle(findings, &AtomicBool::new(false), &mut |_| {}).items()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn duplicate_copy_is_kept_when_original_is_deleted() {
    let scratch = Scratch::new("dup-deleted");
    let data = vec![0x5a; 8 * MB];
    let original = scratch.write("home/Documents/original.bin", &data, 30);
    let copy = scratch.write("home/Downloads/copy.bin", &data, 30);
    let finding =
        scratch.scan_area(Area::Duplicates).into_iter().find(|f| f.rule == "user.duplicate").unwrap();
    assert_eq!(finding.targets.len(), 1);
    assert_eq!(finding.targets[0].path, copy);

    fs::remove_file(&original).unwrap();
    assert_eq!(scratch.recycle(&[finding]), 0);
    assert!(copy.exists());
}

#[test]
fn duplicate_copy_is_kept_when_original_is_modified() {
    let scratch = Scratch::new("dup-modified");
    let data = vec![0x5a; 8 * MB];
    let original = scratch.write("home/Documents/original.bin", &data, 30);
    let copy = scratch.write("home/Downloads/copy.bin", &data, 30);
    let finding =
        scratch.scan_area(Area::Duplicates).into_iter().find(|f| f.rule == "user.duplicate").unwrap();
    assert_eq!(finding.targets.len(), 1);
    assert_eq!(finding.targets[0].path, copy);

    let mut file = OpenOptions::new().write(true).open(&original).unwrap();
    file.write_all(&[0x00]).unwrap();
    drop(file);
    make_old(&original, 10);

    assert_eq!(scratch.recycle(&[finding]), 0);
    assert!(copy.exists());
}

#[test]
fn cad_and_revit_backups_are_kept_when_main_file_breaks() {
    let scratch = Scratch::new("backup-broken");
    let data = vec![0x5a; 2 * MB];
    let rvt = scratch.write("home/Documents/Nhà.rvt", &data, 10);
    let rvt_bak = scratch.write("home/Documents/Nhà.0007.rvt", &data, 30);
    let dwg = scratch.write("home/Documents/Móng.dwg", &data, 10);
    let dwg_bak = scratch.write("home/Documents/Móng.bak", &data, 30);
    let findings: Vec<_> = scratch
        .scan_area(Area::Autodesk)
        .into_iter()
        .filter(|f| matches!(f.rule, "win.revit.backup" | "win.autocad.backup"))
        .collect();
    assert_eq!(findings.len(), 2);

    OpenOptions::new().write(true).open(&rvt).unwrap().set_len(0).unwrap();
    fs::remove_file(&dwg).unwrap();

    assert_eq!(scratch.recycle(&findings), 0);
    assert!(rvt_bak.exists());
    assert!(dwg_bak.exists());
}
