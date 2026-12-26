//! What a rule can see and ask during one scan.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::SystemTime;

use tete_core::host::{Folders, InstalledApp, Launch, Process};
use tete_core::{Drive, Finding, Host, Target};

use crate::answers::Answers;
use crate::pool;
use crate::protect::{Protected, absolute};
use crate::references::{References, within};
use crate::rules::user_files::{self, UserFile};
use crate::walk::Tree;
use crate::{Event, Summary};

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

    fn processes(&self) -> Option<&[Process]> {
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

    /// Does no program run from inside this folder?
    pub fn quiet(&self, folder: &Path) -> Option<bool> {
        let processes = self.processes()?;
        Some(
            !processes
                .iter()
                .filter_map(|process| process.path.as_deref())
                .any(|program| within(program, folder)),
        )
    }

    pub fn installers_idle(&self) -> Option<bool> {
        (*self.answers.installer_busy.wait(self.stop)?).map(|busy| !busy)
    }

    /// Does nothing in the system point at this?
    pub fn unreferenced(&self, path: &Path, root: &Path) -> Option<bool> {
        Some(!self.references()?.point_at(path, root))
    }

    /// Which of these files does no other program hold open? The answers are in
    /// the order of the question.
    pub fn free(&self, files: &[PathBuf]) -> Vec<Option<bool>> {
        pool::each(self.stop, files, &|file| self.host.in_use(file))
            .into_iter()
            .map(|answer| answer.flatten().map(|used| !used))
            .collect()
    }

    pub fn identity(&self, path: &Path) -> Option<tete_core::Identity> {
        self.host.identity(path)
    }

    /// Walks through the user's own folders the first time it is asked.
    pub fn user_files(&self) -> &[UserFile] {
        self.user_files.get_or_init(|| user_files::list(self))
    }

    /// The only place where a `Target` is made. `None` means it must stay:
    /// it is protected, holds something protected, is reached through a link,
    /// or could not be identified.
    pub fn target(&self, root: &Path, path: &Path, tree: &Tree) -> Option<Target> {
        let protected = self.protected.as_ref()?;
        let inside = within(path, root) && !within(root, path);
        let detour = self.host.detour(root)? || self.host.detour(path)?;
        if !inside || detour || tree.protected || tree.cloud > 0 || !tree.whole() || protected.forbids(path) {
            return None;
        }
        Some(Target {
            path: path.to_owned(),
            root: root.to_owned(),
            identity: self.host.identity(path)?,
            bytes: tree.bytes,
            files: tree.files,
            newest: tree.newest()?,
            entries: tree.entries.clone(),
            companion: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Pc;
    use crate::walk::measure;

    /// Would this be allowed as a target of a rule that works in `root`?
    fn allowed(pc: &Pc, root: &str, path: &str) -> bool {
        let stop = AtomicBool::new(false);
        let answers = Answers::default();
        let scan = Scan::new(&pc.host, pc.now, &stop, &|_| {}, &answers);
        let (root, path) = (pc.path(root), pc.path(path));
        let trees = measure(&scan, std::slice::from_ref(&path));
        scan.target(&root, &path, &trees[0]).is_some()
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
    fn what_is_reached_through_a_link_is_no_target() {
        let pc = Pc::new();
        pc.file("elsewhere/Cache/a", 1, 9);
        pc.link("Local/Vendor", "elsewhere");
        assert!(allowed(&pc, "elsewhere", "elsewhere/Cache"));
        assert!(!allowed(&pc, "Local/Vendor", "Local/Vendor/Cache"));
    }
}
