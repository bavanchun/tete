//! A made-up PC inside a temporary folder.
//!
//! Its clock runs 400 days ahead. Everything a test creates is therefore 400
//! days old, and only the write time has to be set to make something younger.
//! That works on every system, while setting a creation time does not.

use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;
use tete_core::host::{Folders, InstalledApp, Launch, Need, Process, Reference};
use tete_core::{Area, Drive, Evidence, Finding, Group, Host, Identity, Lang, Phrase};

use crate::answers::Answers;
use crate::context::Scan;
use crate::references::{Key, within};
use crate::walk::{Entry, Kind};
use crate::when::days;
use crate::{Event, Summary, rules};

pub const MB: u64 = 1 << 20;
const AHEAD: u32 = 400;

pub struct FakeHost {
    pub folders: Folders,
    pub drives: Vec<Drive>,
    pub processes: Option<Vec<Process>>,
    pub installed: Option<Vec<InstalledApp>>,
    pub references: Option<Vec<Reference>>,
    pub launches: Option<Vec<Launch>>,
    pub installer_busy: Option<bool>,
    pub knows_open_files: bool,
    open: Vec<PathBuf>,
    /// Placeholders that look like plain files in a listing.
    cloud: Vec<PathBuf>,
    /// The second name of a file, and the first.
    twins: Vec<(PathBuf, PathBuf)>,
    /// The system does not tell which files these are.
    nameless: Vec<PathBuf>,
    /// The system does not tell whether these lead elsewhere.
    unclear: Vec<PathBuf>,
}

impl Host for FakeHost {
    fn folders(&self) -> Folders {
        self.folders.clone()
    }

    fn drives(&self) -> Vec<Drive> {
        self.drives.clone()
    }

    fn processes(&self) -> Option<Vec<Process>> {
        self.processes.clone()
    }

    fn installed(&self) -> Option<Vec<InstalledApp>> {
        self.installed.clone()
    }

    fn references(&self) -> Option<Vec<Reference>> {
        self.references.clone()
    }

    fn launches(&self) -> Option<Vec<Launch>> {
        self.launches.clone()
    }

    fn installer_busy(&self) -> Option<bool> {
        self.installer_busy
    }

    fn identity(&self, path: &Path) -> Option<Identity> {
        fs::symlink_metadata(path).ok()?;
        if self.nameless.iter().any(|nameless| nameless == path) {
            return None;
        }
        let path = self.twins.iter().find(|(second, _)| second == path).map_or(path, |(_, first)| first);
        let mut hasher = DefaultHasher::new();
        Key::new(path).hash(&mut hasher);
        Some(Identity { volume: 1, file: hasher.finish().into() })
    }

    fn in_use(&self, file: &Path) -> Option<bool> {
        self.knows_open_files.then(|| self.open.iter().any(|open| open == file))
    }

    fn detour(&self, path: &Path) -> Option<bool> {
        if self.unclear.iter().any(|unclear| unclear == path) {
            return None;
        }
        let entry =
            Entry::new(path.file_name().unwrap_or_default().to_owned(), &fs::symlink_metadata(path).ok()?);
        let hidden = self.cloud.iter().any(|cloud| cloud == path);
        Some(hidden || matches!(entry.kind, Kind::Link | Kind::Cloud))
    }
}

pub struct Pc {
    _base: TempDir,
    top: PathBuf,
    pub now: SystemTime,
    pub host: FakeHost,
}

impl Pc {
    pub fn new() -> Self {
        let base = tempfile::tempdir().unwrap();
        // On macOS the usual place for temporary folders is reached through a link.
        #[cfg(unix)]
        let top = base.path().canonicalize().unwrap();
        #[cfg(windows)]
        let top = base.path().to_owned();
        let at = |path: &str| Some(top.join(path));
        for folder in ["home", "Temp"] {
            fs::create_dir(top.join(folder)).unwrap();
        }
        let host = FakeHost {
            folders: Folders {
                home: at("home"),
                temp: at("Temp"),
                local_data: at("Local"),
                roaming_data: at("Roaming"),
                program_data: at("ProgramData"),
                programs: at("Programs").into_iter().collect(),
                system: at("Windows"),
                system_drive: at("Drive"),
                desktop: at("home/Desktop"),
                documents: at("home/Documents"),
                downloads: at("home/Downloads"),
                synced: at("home/OneDrive").into_iter().collect(),
            },
            drives: vec![drive(&top, true)],
            processes: Some(Vec::new()),
            installed: Some(Vec::new()),
            references: Some(Vec::new()),
            launches: Some(Vec::new()),
            installer_busy: Some(false),
            knows_open_files: true,
            open: Vec::new(),
            cloud: Vec::new(),
            twins: Vec::new(),
            nameless: Vec::new(),
            unclear: Vec::new(),
        };
        Self { now: SystemTime::now() + days(AHEAD), top, host, _base: base }
    }

    pub fn path(&self, path: &str) -> PathBuf {
        path.split('/').fold(self.top.clone(), |path, part| path.join(part))
    }

    pub fn folder(&self, path: &str) {
        fs::create_dir_all(self.path(path)).unwrap();
    }

    fn create(&self, path: &str) -> File {
        let path = self.path(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        File::create(path).unwrap()
    }

    fn age(&self, file: &File, age: i64) {
        const DAY: u64 = 86_400;
        let distance = Duration::from_secs(age.unsigned_abs() * DAY);
        let at = if age < 0 { self.now + distance } else { self.now - distance };
        file.set_modified(at).unwrap();
    }

    /// An empty file of this size, last written `age` days ago.
    pub fn file(&self, path: &str, bytes: u64, age: i64) {
        let file = self.create(path);
        file.set_len(bytes).unwrap();
        self.age(&file, age);
    }

    pub fn data(&self, path: &str, data: &[u8], age: i64) {
        use std::io::Write;
        let mut file = self.create(path);
        file.write_all(data).unwrap();
        self.age(&file, age);
    }

    pub fn install(&mut self, name: &str, version: &str, location: Option<&str>) {
        let app = InstalledApp {
            name: name.into(),
            version: version.into(),
            location: location.map(|path| self.path(path)),
            ..InstalledApp::default()
        };
        self.host.installed.get_or_insert_default().push(app);
    }

    pub fn run(&mut self, program: &str) {
        let path = self.path(program);
        let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
        let process = Process { name, path: Some(path) };
        self.host.processes.get_or_insert_default().push(process);
    }

    /// A program of which the system tells the name but not the place.
    pub fn run_somewhere(&mut self, name: &str) {
        let process = Process { name: name.to_lowercase(), path: None };
        self.host.processes.get_or_insert_default().push(process);
    }

    pub fn launched(&mut self, program: &str, days_ago: i64) {
        let launch = Launch { path: self.path(program), at: self.now - days(days_ago.try_into().unwrap()) };
        self.host.launches.get_or_insert_default().push(launch);
    }

    /// Another program has this file open.
    pub fn hold(&mut self, path: &str) {
        self.host.open.push(self.path(path));
    }

    /// The contents of this file live in the cloud, and only the system knows.
    pub fn keep_in_the_cloud(&mut self, path: &str) {
        self.host.cloud.push(self.path(path));
    }

    /// Something in the system needs what is at this path.
    pub fn point_at(&mut self, path: &str) {
        self.refer(path, Need::Use);
    }

    /// An installed app came from here and looks here to repair itself.
    pub fn repairs_from(&mut self, path: &str) {
        self.refer(path, Need::Repair);
    }

    fn refer(&mut self, path: &str, need: Need) {
        let path = self.path(path);
        self.host.references.get_or_insert_default().push(Reference { path, need });
    }

    pub fn same_file(&mut self, first: &str, second: &str) {
        self.host.twins.push((self.path(second), self.path(first)));
    }

    pub fn hide_identity(&mut self, path: &str) {
        self.host.nameless.push(self.path(path));
    }

    pub fn hide_detour(&mut self, path: &str) {
        self.host.unclear.push(self.path(path));
    }

    /// Marks a file the way Windows marks one that is stored elsewhere.
    #[cfg(windows)]
    pub fn move_offline(&self, path: &str) {
        run(Command::new("attrib").arg("+O").arg(self.path(path)));
    }

    pub fn add_drive(&mut self, path: &str) {
        self.host.drives.push(drive(&self.path(path), false));
    }

    /// A folder at `from` that is really a way to `to`.
    pub fn link(&self, from: &str, to: &str) {
        let (from, to) = (self.path(from), self.path(to));
        fs::create_dir_all(from.parent().unwrap()).unwrap();
        #[cfg(windows)]
        run(Command::new("cmd").args(["/c", "mklink", "/J"]).arg(from).arg(to));
        #[cfg(unix)]
        std::os::unix::fs::symlink(to, from).unwrap();
    }

    /// Makes a folder unreadable until the returned value is dropped.
    pub fn lock(&self, path: &str) -> Locked {
        let locked = Locked(self.path(path));
        #[cfg(windows)]
        run(Command::new("icacls").arg(&locked.0).args(["/deny", "*S-1-1-0:(RD)"]));
        #[cfg(unix)]
        run(Command::new("chmod").arg("000").arg(&locked.0));
        locked
    }

    pub fn scan(&self, area: Area) -> Found {
        let findings = Mutex::new(Vec::new());
        let emit = |event| {
            if let Event::Found(finding) = event {
                findings.lock().unwrap().push(*finding);
            }
        };
        let stop = AtomicBool::new(false);
        let answers = Answers::default();
        let scan = Scan::new(&self.host, self.now, &stop, &emit, &answers);
        std::thread::scope(|threads| {
            answers.ask(&self.host, threads);
            rules::run(&scan, area);
        });
        let summary = scan.summary(0);
        let findings = findings.into_inner().unwrap();
        for finding in &findings {
            check(finding);
        }
        Found { findings, summary }
    }
}

fn drive(root: &Path, system: bool) -> Drive {
    Drive { name: "X".into(), root: root.to_owned(), total: 0, free: 0, system }
}

fn run(command: &mut Command) {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{command:?}: {output:?}");
}

pub struct Locked(PathBuf);

impl Drop for Locked {
    fn drop(&mut self) {
        #[cfg(windows)]
        run(Command::new("icacls").arg(&self.0).args(["/remove:d", "*S-1-1-0"]));
        #[cfg(unix)]
        run(Command::new("chmod").arg("700").arg(&self.0));
    }
}

pub struct Found {
    pub findings: Vec<Finding>,
    pub summary: Summary,
}

impl Found {
    pub fn rule(&self, rule: &str) -> Finding {
        let mut matching = self.findings.iter().filter(|finding| finding.rule == rule);
        let found = matching.next().cloned();
        assert!(matching.next().is_none(), "more than one {rule}");
        found.unwrap_or_else(|| {
            let rules: Vec<_> = self.findings.iter().map(|f| f.rule).collect();
            panic!("no {rule} among {rules:?}")
        })
    }

    pub fn none(&self, rule: &str) -> bool {
        !self.findings.iter().any(|finding| finding.rule == rule)
    }
}

/// What has to be true of every finding, whatever the rule.
pub fn check(finding: &Finding) {
    let id = &finding.id;
    assert!(finding.bytes >= MB, "{id} is too small to mention");
    let mut texts: Vec<&Phrase> = vec![&finding.name, &finding.reason, &finding.about, &finding.outcome];
    texts.extend(finding.evidence.iter().map(|Evidence { text, .. }| text));
    for text in texts {
        for lang in [Lang::Vi, Lang::En] {
            let text = text.get(lang);
            assert!(!text.trim().is_empty(), "{id} has an empty text");
            assert!(!text.contains(['!', '—', '–']), "{id}: {text}");
        }
    }
    for lang in [Lang::Vi, Lang::En] {
        let reason = finding.reason.get(lang);
        assert!(reason.chars().count() <= 24, "{id}: {reason}");
    }

    if finding.group == Group::Junk {
        assert!(finding.evidence.iter().all(|evidence| evidence.supports), "{id}");
        assert!(finding.selectable(), "{id}");
    }
    if finding.group == Group::Hold {
        assert!(finding.targets.is_empty(), "{id}");
    }
    let targets = finding.targets.iter();
    assert!(finding.targets.is_empty() || targets.clone().map(|t| t.bytes).sum::<u64>() == finding.bytes);
    for target in targets {
        assert!(within(&target.path, &target.root), "{id}");
        assert!(!within(&target.root, &target.path), "{id}");
    }
}
