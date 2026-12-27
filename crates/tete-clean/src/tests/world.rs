//! A small computer: folders on the real disk, a made-up system around them.

use std::collections::HashMap;
use std::fs::{self, FileTimes, Metadata, OpenOptions};
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use tete_core::host::{Folders, InstalledApp, Launch, Need, Process, Reference};
use tete_core::{
    Action, Area, Drive, ExpectedFile, ExpectedItem, FileEntry, Finding, Group, Guard, Host, Identity,
    Phrase, Target, Trash, TrashError, TrashRef,
};
use tete_platform::host::SystemHost;

use crate::plain::literal;
use crate::testing::Scratch;
use crate::{Cleaner, Journal, KeptReason, Progress, Report};

pub const OWNER: &str = "owner.exe";
type Hook = Box<dyn FnOnce() + Send>;

pub struct Knobs {
    pub folders: Folders,
    pub drives: Vec<Drive>,
    pub processes: Option<Vec<Process>>,
    pub references: Option<Vec<Reference>>,
    pub installer_busy: Option<bool>,
    pub identity: HashMap<PathBuf, Option<Identity>>,
    /// The question about the identity of this path that gets no answer,
    /// counted from one.
    pub identity_lost_at: HashMap<PathBuf, u32>,
    pub in_use: HashMap<PathBuf, Option<bool>>,
    pub detour: HashMap<PathBuf, Option<bool>>,
    /// Runs when the list of processes is asked for this many times. A target
    /// asks twice while it is checked and twice more while it is cleared.
    pub at_question: HashMap<u32, Hook>,
    questions: u32,
}

impl Knobs {
    /// Counts one question about this path. Is it the one without an answer?
    fn identity_is_lost(&mut self, path: &Path) -> bool {
        let Some(left) = self.identity_lost_at.get_mut(path) else { return false };
        *left -= 1;
        let lost = *left == 0;
        if lost {
            self.identity_lost_at.remove(path);
        }
        lost
    }
}

pub struct FakeHost(Mutex<Knobs>);

impl FakeHost {
    pub fn set(&self) -> MutexGuard<'_, Knobs> {
        self.0.lock().unwrap()
    }

    pub fn folders_home(&self) -> PathBuf {
        self.set().folders.home.clone().unwrap()
    }
}

impl Host for FakeHost {
    fn folders(&self) -> Folders {
        self.set().folders.clone()
    }
    fn drives(&self) -> Vec<Drive> {
        self.set().drives.clone()
    }
    fn processes(&self) -> Option<Vec<Process>> {
        let hook = {
            let mut knobs = self.set();
            knobs.questions += 1;
            let now = knobs.questions;
            knobs.at_question.remove(&now)
        };
        if let Some(hook) = hook {
            hook();
        }
        self.set().processes.clone()
    }
    fn installed(&self) -> Option<Vec<InstalledApp>> {
        None
    }
    fn references(&self) -> Option<Vec<Reference>> {
        self.set().references.clone()
    }
    fn launches(&self) -> Option<Vec<Launch>> {
        None
    }
    fn installer_busy(&self) -> Option<bool> {
        self.set().installer_busy
    }
    fn identity(&self, path: &Path) -> Option<Identity> {
        if self.set().identity_is_lost(path) {
            return None;
        }
        let fixed = self.set().identity.get(path).copied();
        fixed.unwrap_or_else(|| SystemHost.identity(path))
    }
    fn in_use(&self, file: &Path) -> Option<bool> {
        let fixed = self.set().in_use.get(file).copied();
        fixed.unwrap_or_else(|| SystemHost.in_use(file))
    }
    fn detour(&self, path: &Path) -> Option<bool> {
        let fixed = self.set().detour.get(path).copied();
        fixed.unwrap_or_else(|| SystemHost.detour(path))
    }
}

/// How a bin can misbehave.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Mood {
    #[default]
    Good,
    Refuses(TrashError),
    /// Reports success and does nothing.
    Pretends,
    /// Moves the item and reports an error.
    Panics,
    /// Moves the item and does not know where to.
    Forgets,
    /// Gives a file a second name in the bin and leaves the first one.
    Links,
}

/// A bin that is a folder.
pub struct FakeTrash {
    folder: PathBuf,
    pub room: Mutex<Option<u64>>,
    pub mood: Mutex<Mood>,
    /// Every path that arrived.
    pub log: Mutex<Vec<PathBuf>>,
    /// Does not say what it holds.
    pub silent: AtomicBool,
}

impl FakeTrash {
    fn place(&self, item: &TrashRef) -> PathBuf {
        self.folder.join(&item.0)
    }

    pub fn moved(&self) -> Vec<PathBuf> {
        self.log.lock().unwrap().clone()
    }

    pub fn set_mood(&self, mood: Mood) {
        *self.mood.lock().unwrap() = mood;
    }

    pub fn find(&self, original: &Path, identity: Identity) -> Result<Option<TrashRef>, TrashError> {
        for (at, path) in self.moved().iter().enumerate() {
            let item = TrashRef(at.to_string());
            if path == original && SystemHost.identity(&self.place(&item)) == Some(identity) {
                return Ok(Some(item));
            }
        }
        Ok(None)
    }
}

impl Trash for FakeTrash {
    fn recycle(&self, path: &Path, expected: &ExpectedItem) -> Result<TrashRef, TrashError> {
        let mood = self.mood.lock().unwrap().clone();
        let mut log = self.log.lock().unwrap();
        let item = TrashRef(log.len().to_string());
        match &mood {
            Mood::Refuses(error) => return Err(error.clone()),
            Mood::Pretends => return Ok(item),
            _ => {}
        }
        if SystemHost.identity(path) != Some(expected.identity) {
            return Err(TrashError::Changed);
        }
        if contents(path)? != expected.contents {
            return Err(TrashError::Changed);
        }
        if mood == Mood::Links {
            fs::hard_link(literal(path), self.place(&item)).unwrap();
            return Ok(item);
        }
        if let Err(error) = fs::rename(literal(path), self.place(&item)) {
            return Err(TrashError::Other(error.to_string()));
        }
        log.push(path.to_path_buf());
        match mood {
            Mood::Panics => Err(TrashError::Other("panic".into())),
            Mood::Forgets => Ok(TrashRef("nowhere".into())),
            _ => Ok(item),
        }
    }
    fn restore(&self, item: &TrashRef, original: &Path) -> Result<(), TrashError> {
        let mood = self.mood.lock().unwrap().clone();
        if let Mood::Refuses(error) = &mood {
            return Err(error.clone());
        }
        if mood == Mood::Pretends {
            return Ok(());
        }
        assert!(!original.exists(), "asked to replace something");
        fs::create_dir_all(original.parent().unwrap()).unwrap();
        fs::rename(self.place(item), original).unwrap();
        Ok(())
    }
    fn purge(&self, item: &TrashRef) -> Result<(), TrashError> {
        let mood = self.mood.lock().unwrap().clone();
        if let Mood::Refuses(error) = &mood {
            return Err(error.clone());
        }
        if mood == Mood::Pretends {
            return Ok(());
        }
        let place = self.place(item);
        if place.is_dir() {
            fs::remove_dir_all(place).unwrap();
        } else {
            fs::remove_file(place).unwrap();
        }
        if mood == Mood::Panics { Err(TrashError::Other("panic".into())) } else { Ok(()) }
    }
    fn holds(&self, item: &TrashRef) -> Option<bool> {
        (!self.silent.load(Ordering::Relaxed)).then(|| self.place(item).exists())
    }
    fn holds_identity(&self, item: &TrashRef, expected: Identity) -> Option<bool> {
        if !self.holds(item)? {
            return Some(false);
        }
        Some(SystemHost.identity(&self.place(item))? == expected)
    }
    fn room(&self, _path: &Path) -> Option<u64> {
        *self.room.lock().unwrap()
    }
}

fn contents(top: &Path) -> Result<Vec<ExpectedFile>, TrashError> {
    let mut found = Vec::new();
    for path in everything(top) {
        if SystemHost.detour(&path) != Some(false) {
            return Err(TrashError::Changed);
        }
        let meta = fs::symlink_metadata(literal(&path)).map_err(|_| TrashError::Changed)?;
        if meta.is_file() {
            let identity = SystemHost.identity(&path).ok_or(TrashError::Changed)?;
            found.push(ExpectedFile { entry: entry(top, &path, &meta), identity });
        } else if !meta.is_dir() {
            return Err(TrashError::Changed);
        }
    }
    found.sort();
    Ok(found)
}

fn entry(top: &Path, file: &Path, meta: &Metadata) -> FileEntry {
    FileEntry {
        path: file.strip_prefix(top).unwrap().to_path_buf(),
        bytes: meta.len(),
        created: meta.created().ok(),
        modified: meta.modified().unwrap(),
    }
}

pub struct World {
    pub scratch: Scratch,
    pub host: Arc<FakeHost>,
    pub trash: Arc<FakeTrash>,
    /// The folder that the rule may work in.
    pub root: PathBuf,
}

impl World {
    pub fn new(name: &str) -> Self {
        let scratch = Scratch::new(name);
        let at = |inner: &str| scratch.path().join(inner);
        let home = at(r"Users\Ngân");
        let root = home.join(r"AppData\Local\Temp");
        let drive = scratch.path().ancestors().last().unwrap().to_path_buf();
        let folders = Folders {
            temp: Some(root.clone()),
            local_data: Some(home.join(r"AppData\Local")),
            roaming_data: Some(home.join(r"AppData\Roaming")),
            program_data: Some(at("ProgramData")),
            programs: vec![at("Program Files")],
            system: Some(at("Windows")),
            system_drive: Some(drive.clone()),
            desktop: Some(home.join("Desktop")),
            documents: Some(home.join("Documents")),
            downloads: Some(home.join("Downloads")),
            synced: vec![home.join("OneDrive")],
            home: Some(home),
        };
        fs::create_dir_all(&root).unwrap();
        fs::create_dir(at("bin")).unwrap();
        let host = FakeHost(Mutex::new(Knobs {
            folders,
            drives: vec![Drive { name: "test".into(), root: drive, total: 1, free: 1, system: true }],
            processes: Some(vec![process("explorer.exe", Some(r"X:\explorer.exe"))]),
            references: Some(vec![needs(Path::new(r"X:\Apps\app.exe"))]),
            installer_busy: Some(false),
            identity: HashMap::new(),
            identity_lost_at: HashMap::new(),
            in_use: HashMap::new(),
            detour: HashMap::new(),
            at_question: HashMap::new(),
            questions: 0,
        }));
        let trash = FakeTrash {
            folder: at("bin"),
            room: Mutex::new(Some(1 << 30)),
            mood: Mutex::default(),
            log: Mutex::default(),
            silent: AtomicBool::new(false),
        };
        Self { scratch, host: Arc::new(host), trash: Arc::new(trash), root }
    }

    pub fn journal(&self) -> Arc<Journal> {
        Arc::new(Journal::open(&self.scratch.path().join("journal")).unwrap())
    }

    pub fn cleaner(&self) -> Cleaner {
        self.cleaner_with(self.journal())
    }

    pub fn cleaner_with(&self, journal: Arc<Journal>) -> Cleaner {
        Cleaner::new(self.host.clone(), self.trash.clone(), journal).without_memory()
    }

    /// An old file of ten bytes below the root.
    pub fn file(&self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::create_dir_all(literal(path.parent().unwrap())).unwrap();
        fs::write(literal(&path), "0123456789").unwrap();
        self.settle_down();
        path
    }

    /// Makes everything below the root look a month old.
    pub fn settle_down(&self) {
        for path in everything(&self.root) {
            age(&path, 30);
        }
    }

    /// What the scanner would say about this path right now.
    pub fn target(&self, path: &Path) -> Target {
        let inside = everything(path);
        let found: Vec<_> = inside.iter().map(|path| fs::symlink_metadata(literal(path)).unwrap()).collect();
        let files = || found.iter().filter(|found| found.is_file());
        let mut entries: Vec<ExpectedFile> = inside
            .iter()
            .zip(&found)
            .filter(|(_, meta)| meta.is_file())
            .map(|(file, meta)| ExpectedFile {
                entry: entry(path, file, meta),
                identity: SystemHost.identity(file).unwrap(),
            })
            .collect();
        entries.sort();
        Target {
            path: path.to_path_buf(),
            root: self.root.clone(),
            identity: SystemHost.identity(path).unwrap(),
            bytes: files().map(|found| found.len()).sum(),
            files: files().count() as u64,
            newest: found
                .iter()
                .map(|found| found.modified().unwrap().max(found.created().unwrap()))
                .max()
                .unwrap(),
            entries,
            companion: None,
        }
    }

    /// A finding with every guard switched on.
    pub fn finding(&self, paths: &[&Path]) -> Finding {
        finding(paths.iter().map(|path| self.target(path)).collect())
    }

    pub fn run(&self, findings: &[Finding]) -> Report {
        self.run_watched(findings).0
    }

    pub fn run_watched(&self, findings: &[Finding]) -> (Report, Vec<Progress>) {
        let mut news = Vec::new();
        let stop = AtomicBool::new(false);
        let cleaner = self.cleaner();
        let report = cleaner.recycle(findings, &stop, &mut |progress| news.push(progress));
        (report, news)
    }

    /// Runs one finding and expects that every target stays for this reason.
    #[track_caller]
    pub fn refuses(&self, finding: &Finding, reason: KeptReason) {
        let before = everything(self.scratch.path().join("Users").as_path());
        let (report, news) = self.run_watched(std::slice::from_ref(finding));
        let kept: Vec<_> = report.outcomes[0].kept.iter().map(|k| k.reason).collect();
        assert_eq!(kept, vec![reason; finding.targets.len()]);
        assert_eq!((report.items(), report.record), (0, None));
        assert_eq!(self.trash.moved(), Vec::<PathBuf>::new());
        assert_eq!(news.last(), Some(&Progress::Kept { finding: 0, reason }));
        let after = everything(self.scratch.path().join("Users").as_path());
        assert_eq!(before, after);
    }

    #[track_caller]
    pub fn refuses_unseen(&self, finding: &Finding, reason: KeptReason) {
        let report = self.run(std::slice::from_ref(finding));
        assert_eq!(report.outcomes[0].kept[0].reason, reason);
        assert_eq!(self.trash.moved(), Vec::<PathBuf>::new());
    }

    #[track_caller]
    pub fn accepts(&self, finding: &Finding) {
        let report = self.run(std::slice::from_ref(finding));
        assert_eq!(report.outcomes[0].kept, []);
        assert_eq!(report.items() as usize, finding.targets.len());
    }
}

pub fn finding(targets: Vec<Target>) -> Finding {
    Finding {
        id: "test:1".into(),
        rule: "test",
        area: Area::Temp,
        group: Group::Junk,
        name: Phrase::default(),
        reason: Phrase::default(),
        about: Phrase::default(),
        evidence: Vec::new(),
        outcome: Phrase::default(),
        bytes: targets.iter().map(|target| target.bytes).sum(),
        files: targets.iter().map(|target| target.files).sum(),
        largest: Vec::new(),
        targets,
        guard: Guard {
            owners: vec![OWNER],
            min_age_days: 7,
            no_installer: true,
            unreferenced: true,
            only_for_repairs: true,
        },
        action: Action::Recycle,
        reveal: None,
    }
}

/// Something in the system does not work without this path.
pub fn needs(path: &Path) -> Reference {
    Reference { path: path.to_path_buf(), need: Need::Use }
}

pub fn process(name: &str, path: Option<&str>) -> Process {
    Process { name: name.into(), path: path.map(PathBuf::from) }
}

/// The path itself and all below it, not looking behind links, sorted.
pub fn everything(path: &Path) -> Vec<PathBuf> {
    let mut found = vec![path.to_path_buf()];
    let mut at = 0;
    while at < found.len() {
        let path = found[at].clone();
        at += 1;
        if fs::symlink_metadata(literal(&path)).unwrap().is_dir() {
            for entry in fs::read_dir(literal(&path)).unwrap() {
                found.push(path.join(entry.unwrap().file_name()));
            }
        }
    }
    found.sort();
    found
}

pub fn age(path: &Path, days: u64) {
    let time = SystemTime::now() - Duration::from_secs(days * 86_400);
    set_times(path, time, time);
}

pub fn set_times(path: &Path, created: SystemTime, written: SystemTime) {
    const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
    const BACKUP_SEMANTICS_AND_OPEN_REPARSE_POINT: u32 = 0x0220_0000;
    OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(BACKUP_SEMANTICS_AND_OPEN_REPARSE_POINT)
        .open(literal(path))
        .unwrap()
        .set_times(FileTimes::new().set_created(created).set_modified(written))
        .unwrap();
}

/// Nobody may list this folder until this is dropped.
pub struct Denied(PathBuf);

impl Denied {
    pub fn new(folder: &Path) -> Self {
        change_rights(folder, &["/deny", "*S-1-1-0:(RD)"]);
        Self(folder.to_path_buf())
    }
}

impl Drop for Denied {
    fn drop(&mut self) {
        change_rights(&self.0, &["/remove:d", "*S-1-1-0"]);
    }
}

fn change_rights(folder: &Path, how: &[&str]) {
    let done = Command::new("icacls").arg(folder).args(how).stdout(Stdio::null()).status();
    assert!(done.unwrap().success());
}

/// Needs no special rights, unlike a symbolic link.
pub fn junction(at: &Path, to: &Path) {
    let done = Command::new("cmd").args(["/c", "mklink", "/J"]).args([at, to]).stdout(Stdio::null()).status();
    assert!(done.unwrap().success());
}
