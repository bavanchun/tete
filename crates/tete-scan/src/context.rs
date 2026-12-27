//! What a rule can see and ask during one scan.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::SystemTime;

use tete_core::host::{Folders, InstalledApp, Launch, Need, Process};
use tete_core::{Drive, ExpectedFile, FileEntry, Finding, Host, Identity, Target};

use crate::answers::Answers;
use crate::pool;
use crate::protect::{Protected, absolute};
use crate::references::{References, within};
use crate::rules::user_files::{self, UserFile};
use crate::walk::Tree;
use crate::{Event, Summary};

/// Why something that a rule found is not offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// It is, holds or lies in something that is never touched.
    Protected,
    /// A link is on the way or inside, or it lives in the cloud.
    Detour,
    /// Not everything about it could be found out.
    Unknown,
}

pub struct Scan<'a> {
    pub now: SystemTime,
    pub folders: Folders,
    pub stop: &'a AtomicBool,
    host: &'a dyn Host,
    emit: &'a (dyn Fn(Event) + Sync),
    answers: &'a Answers,
    protected: Option<Protected>,
    user_files: OnceLock<Vec<UserFile>>,
    files: AtomicU64,
    bytes: AtomicU64,
    skipped: AtomicU32,
}

impl<'a> Scan<'a> {
    pub fn new(
        host: &'a dyn Host,
        now: SystemTime,
        stop: &'a AtomicBool,
        emit: &'a (dyn Fn(Event) + Sync),
        answers: &'a Answers,
    ) -> Self {
        let mut folders = host.folders();
        folders.system_drive = folders.system_drive.as_deref().map(absolute);
        Self {
            now,
            protected: Protected::new(&folders),
            folders,
            stop,
            host,
            emit,
            answers,
            user_files: OnceLock::new(),
            files: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            skipped: AtomicU32::new(0),
        }
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn looked_at(&self, files: u64, bytes: u64) {
        self.files.fetch_add(files, Ordering::Relaxed);
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn skip(&self) {
        self.skipped.fetch_add(1, Ordering::Relaxed);
    }

    pub fn summary(&self, areas_done: usize) -> Summary {
        Summary {
            areas_done,
            files: self.files.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
            skipped: self.skipped.load(Ordering::Relaxed),
            stopped: self.stopped(),
        }
    }

    /// After a stop nothing is reported any more: sums may be cut short.
    pub fn found(&self, finding: Finding) {
        if !self.stopped() {
            (self.emit)(Event::Found(Box::new(finding)));
        }
    }

    pub fn drives(&self) -> &[Drive] {
        self.answers.drives.wait(self.stop).map_or(&[], Vec::as_slice)
    }

    pub fn installed(&self) -> Option<&[InstalledApp]> {
        self.answers.installed.wait(self.stop)?.as_deref()
    }

    pub fn launches(&self) -> Option<&[Launch]> {
        self.answers.launches.wait(self.stop)?.as_deref()
    }

    pub fn processes(&self) -> Option<&[Process]> {
        self.answers.processes.wait(self.stop)?.as_deref()
    }

    fn references(&self) -> Option<&References> {
        self.answers.references.wait(self.stop)?.as_ref()
    }

    /// Are all of these programs closed? Names in lower case.
    pub fn closed(&self, programs: &[&str]) -> Option<bool> {
        let processes = self.processes()?;
        Some(!processes.iter().any(|process| programs.contains(&process.name.as_str())))
    }

    /// Does no program run from inside this folder? `files` is everything in
    /// it, or `None` if that is not known. If the system does not tell where a
    /// program was started, its name has to do.
    pub fn quiet(&self, folder: &Path, files: Option<&[PathBuf]>) -> Option<bool> {
        let mut placeless = Vec::new();
        for process in self.processes()? {
            match &process.path {
                Some(program) if within(program, folder) => return Some(false),
                Some(_) => {}
                None => placeless.push(process.name.as_str()),
            }
        }
        if placeless.is_empty() {
            return Some(true);
        }
        let runs = |file: &PathBuf| {
            file.file_name()
                .is_some_and(|name| placeless.contains(&name.to_string_lossy().to_lowercase().as_str()))
        };
        Some(!files?.iter().any(runs))
    }

    pub fn installers_idle(&self) -> Option<bool> {
        (*self.answers.installer_busy.wait(self.stop)?).map(|busy| !busy)
    }

    /// Does nothing in the system point at this?
    pub fn unreferenced(&self, path: &Path, root: &Path) -> Option<bool> {
        Some(!self.references()?.point_at(path, root))
    }

    /// Do only repairs and updates of installed apps look for this?
    pub fn only_for_repairs(&self, path: &Path) -> Option<bool> {
        Some(self.references()?.need(path) == Some(Need::Repair))
    }

    /// Which of these files does no other program hold open? The answers are in
    /// the order of the question.
    pub fn free(&self, files: &[PathBuf]) -> Vec<Option<bool>> {
        pool::each(self.stop, files, &|file| self.host.in_use(file))
            .into_iter()
            .map(|answer| answer.flatten().map(|used| !used))
            .collect()
    }

    pub fn identity(&self, path: &Path) -> Option<Identity> {
        self.host.identity(path)
    }

    /// Opens a file to read it. Refuses links, and files in the cloud, which
    /// this would download. A folder listing may hide that they are.
    pub fn open(&self, file: &Path) -> Option<File> {
        if self.host.detour(file)? { None } else { File::open(file).ok() }
    }

    /// Walks through the user's own folders the first time it is asked.
    pub fn user_files(&self) -> &[UserFile] {
        self.user_files.get_or_init(|| user_files::list(self))
    }

    /// The only place where a `Target` is made. What is refused must stay.
    pub fn target(&self, root: &Path, path: &Path, tree: &Tree) -> Result<Target, Refusal> {
        let protected = self.protected.as_ref().ok_or(Refusal::Unknown)?;
        let inside = within(path, root) && !within(root, path);
        if !inside || tree.protected || protected.forbids(path) {
            return Err(Refusal::Protected);
        }
        if tree.links > 0 || tree.cloud > 0 {
            return Err(Refusal::Detour);
        }
        if !tree.whole() {
            return Err(Refusal::Unknown);
        }
        // Every folder up to the drive, because a link anywhere above leads
        // elsewhere as well.
        for place in path.ancestors() {
            if self.host.detour(place).ok_or(Refusal::Unknown)? {
                return Err(Refusal::Detour);
            }
        }
        Ok(Target {
            path: path.to_owned(),
            root: root.to_owned(),
            identity: self.host.identity(path).ok_or(Refusal::Unknown)?,
            bytes: tree.bytes,
            files: tree.files,
            newest: tree.newest().ok_or(Refusal::Unknown)?,
            entries: self.identified(path, &tree.entries).ok_or(Refusal::Unknown)?,
            companion: None,
        })
    }

    /// The files of a tree with their identities. Another file may take the
    /// place of one of them before it is cleaned, and look the same.
    fn identified(&self, top: &Path, files: &[FileEntry]) -> Option<Vec<ExpectedFile>> {
        let identity = |entry: &FileEntry| match entry.path.as_os_str().is_empty() {
            true => self.host.identity(top),
            false => self.host.identity(&top.join(&entry.path)),
        };
        let found = pool::each(self.stop, files, &identity);
        let file = |(entry, identity): (&FileEntry, Option<Option<Identity>>)| {
            Some(ExpectedFile { entry: entry.clone(), identity: identity?? })
        };
        files.iter().zip(found).map(file).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Pc;
    use crate::walk::{Entry, measure};

    fn with_scan<T>(pc: &Pc, ask: impl FnOnce(&Scan) -> T) -> T {
        let stop = AtomicBool::new(false);
        let answers = Answers::default();
        let scan = Scan::new(&pc.host, pc.now, &stop, &|_| {}, &answers);
        std::thread::scope(|threads| {
            answers.ask(&pc.host, threads);
            ask(&scan)
        })
    }

    /// What is said to this as a target of a rule that works in `root`.
    fn verdict(pc: &Pc, root: &str, path: &str) -> Result<(), Refusal> {
        let (root, path) = (pc.path(root), pc.path(path));
        with_scan(pc, |scan| {
            let trees = measure(scan, std::slice::from_ref(&path));
            scan.target(&root, &path, &trees[0]).map(|_| ())
        })
    }

    fn allowed(pc: &Pc, root: &str, path: &str) -> bool {
        verdict(pc, root, path).is_ok()
    }

    #[test]
    fn a_target_needs_an_answer_to_every_question() {
        type Gap = fn(&mut Pc);
        let gaps: [(Gap, Refusal); 6] = [
            (|pc| pc.host.folders.documents = None, Refusal::Unknown),
            (|pc| pc.hide_detour("Local/Vendor"), Refusal::Unknown),
            (|pc| pc.hide_identity("Local/Vendor/Cache"), Refusal::Unknown),
            (|pc| pc.hide_identity("Local/Vendor/Cache/sub/a"), Refusal::Unknown),
            (|pc| pc.keep_in_the_cloud("Local/Vendor/Cache"), Refusal::Detour),
            (|pc| pc.file("Local/Vendor/Cache/sub/.git/x", 1, 9), Refusal::Protected),
        ];
        for (index, (open, reason)) in gaps.into_iter().enumerate() {
            let mut pc = Pc::new();
            pc.file("Local/Vendor/Cache/sub/a", 1, 9);
            assert!(allowed(&pc, "Local/Vendor", "Local/Vendor/Cache"));
            open(&mut pc);
            assert_eq!(verdict(&pc, "Local/Vendor", "Local/Vendor/Cache"), Err(reason), "{index}");
        }
        let pc = Pc::new();
        pc.file("Local/Vendor/Cache/sub/a", 1, 9);
        let _locked = pc.lock("Local/Vendor/Cache/sub");
        assert_eq!(verdict(&pc, "Local/Vendor", "Local/Vendor/Cache"), Err(Refusal::Unknown));
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_with_a_file_that_is_stored_elsewhere_is_no_target() {
        let pc = Pc::new();
        pc.file("Local/Vendor/Cache/sub/a", 1, 9);
        assert!(allowed(&pc, "Local/Vendor", "Local/Vendor/Cache"));
        pc.move_offline("Local/Vendor/Cache/sub/a");
        assert_eq!(verdict(&pc, "Local/Vendor", "Local/Vendor/Cache"), Err(Refusal::Detour));
    }

    #[test]
    fn a_folder_with_a_file_of_unknown_age_is_no_target() {
        let pc = Pc::new();
        pc.file("Local/Vendor/Cache/a", 1, 9);
        let (root, path) = (pc.path("Local"), pc.path("Local/Vendor/Cache"));
        let mut file = Entry::new("b".into(), &std::fs::metadata(path.join("a")).unwrap());
        with_scan(&pc, |scan| {
            let mut tree = measure(scan, std::slice::from_ref(&path)).remove(0);
            tree.include(&Tree::of_file(&file));
            assert!(scan.target(&root, &path, &tree).is_ok());
            file.modified = None;
            tree.include(&Tree::of_file(&file));
            assert_eq!(scan.target(&root, &path, &tree).unwrap_err(), Refusal::Unknown);
        });
    }

    #[test]
    fn a_name_alone_says_little_without_the_list_of_files() {
        let mut pc = Pc::new();
        pc.file("Temp/tool/run.exe", 1, 9);
        let folder = pc.path("Temp/tool");
        let files = [pc.path("Temp/tool/run.exe")];
        assert_eq!(with_scan(&pc, |scan| scan.quiet(&folder, None)), Some(true));
        // From here on a program runs of which nobody knows the place.
        pc.run_somewhere("other.exe");
        assert_eq!(with_scan(&pc, |scan| scan.quiet(&folder, Some(&files))), Some(true));
        assert_eq!(with_scan(&pc, |scan| scan.quiet(&folder, None)), None);
        pc.run_somewhere("run.exe");
        assert_eq!(with_scan(&pc, |scan| scan.quiet(&folder, Some(&files))), Some(false));
        pc.host.processes = None;
        assert_eq!(with_scan(&pc, |scan| scan.quiet(&folder, Some(&files))), None);
    }

    #[test]
    fn only_a_file_that_is_surely_here_is_opened() {
        let mut pc = Pc::new();
        for name in ["here", "cloud", "unclear"] {
            pc.file(&format!("Temp/{name}"), 1, 9);
        }
        pc.keep_in_the_cloud("Temp/cloud");
        pc.hide_detour("Temp/unclear");
        let opened = ["here", "cloud", "unclear"]
            .map(|name| with_scan(&pc, |scan| scan.open(&pc.path(&format!("Temp/{name}"))).is_some()));
        assert_eq!(opened, [true, false, false]);
    }

    #[test]
    fn only_things_inside_the_root_become_targets() {
        let pc = Pc::new();
        pc.file("Local/Vendor/Cache/a", 1, 9);
        assert!(allowed(&pc, "Local/Vendor", "Local/Vendor/Cache"));
        assert!(!allowed(&pc, "Local/Vendor", "Local/Vendor"));
        assert!(!allowed(&pc, "Local/Vendor/Cache", "Local/Vendor"));
        assert!(!allowed(&pc, "Temp", "Local/Vendor/Cache"));
        assert!(!allowed(&pc, "Local/Vendor", "Local/Vendor/Gone"));
    }

    #[test]
    fn protected_places_never_become_targets() {
        let pc = Pc::new();
        for (root, path) in [
            ("ProgramData", "ProgramData/Package Cache/x"),
            ("Local", "Local/Packages/App/Cache"),
            ("Programs", "Programs/App/log"),
            ("home", "home/Documents"),
            ("home/OneDrive", "home/OneDrive/x"),
            ("Local/App", "Local/App/IndexedDB/x"),
        ] {
            pc.file(&format!("{path}/a"), 1, 9);
            assert!(!allowed(&pc, root, path), "{path}");
        }
    }

    #[test]
    fn every_file_of_a_target_is_known_by_more_than_its_name() {
        let mut pc = Pc::new();
        for file in ["b", "a", "sub/c"] {
            pc.file(&format!("Local/Vendor/Cache/{file}"), 1, 9);
        }
        let entries = |pc: &Pc, path: &str| {
            let stop = AtomicBool::new(false);
            let answers = Answers::default();
            let scan = Scan::new(&pc.host, pc.now, &stop, &|_| {}, &answers);
            let path = pc.path(path);
            let trees = measure(&scan, std::slice::from_ref(&path));
            scan.target(&pc.path("Local"), &path, &trees[0]).map(|target| target.entries)
        };
        let found = entries(&pc, "Local/Vendor/Cache").unwrap();
        assert!(found.is_sorted());
        let files = ["a", "b", "sub/c"].map(|file| pc.path(&format!("Local/Vendor/Cache/{file}")));
        let known: Vec<_> = files.iter().map(|file| pc.host.identity(file)).collect();
        assert_eq!(found.iter().map(|file| Some(file.identity)).collect::<Vec<_>>(), known);
        let single = entries(&pc, "Local/Vendor/Cache/a").unwrap();
        assert_eq!((single.len(), Some(single[0].identity)), (1, known[0]));

        pc.hide_identity("Local/Vendor/Cache/sub/c");
        assert_eq!(entries(&pc, "Local/Vendor/Cache"), Err(Refusal::Unknown));
        assert!(entries(&pc, "Local/Vendor/Cache/a").is_ok());
    }

    #[test]
    fn what_is_reached_through_a_link_is_no_target() {
        let pc = Pc::new();
        pc.file("elsewhere/Cache/a", 1, 9);
        pc.link("Local/Vendor", "elsewhere");
        assert!(allowed(&pc, "elsewhere", "elsewhere/Cache"));
        assert!(!allowed(&pc, "Local/Vendor", "Local/Vendor/Cache"));
    }

    #[test]
    fn a_link_anywhere_above_is_a_link_on_the_way() {
        let pc = Pc::new();
        pc.file("elsewhere/App/Cache/a", 1, 9);
        pc.file("elsewhere/App/Deep/Cache/a", 1, 9);
        pc.link("Local/Vendor", "elsewhere");
        pc.link("Local/Other/Partitions", "elsewhere/App");
        assert!(allowed(&pc, "elsewhere/App", "elsewhere/App/Cache"));
        assert!(!allowed(&pc, "Local/Vendor/App", "Local/Vendor/App/Cache"));
        assert!(!allowed(&pc, "Local/Other", "Local/Other/Partitions/Deep/Cache"));
    }

    #[test]
    fn a_folder_with_a_link_inside_is_no_target() {
        let pc = Pc::new();
        pc.file("elsewhere/a", 1, 9);
        pc.file("Local/Vendor/Cache/a", 1, 9);
        assert!(allowed(&pc, "Local/Vendor", "Local/Vendor/Cache"));
        pc.link("Local/Vendor/Cache/way", "elsewhere");
        assert!(!allowed(&pc, "Local/Vendor", "Local/Vendor/Cache"));
    }
}
