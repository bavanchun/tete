//! The gates between a finding and the Recycle Bin.
//!
//! Every gate answers "go on" or gives a reason to stop. No answer from the
//! system is a reason to stop.

use std::fs::{self, File};
use std::io;
use std::path::{Component, Path};
use std::time::{Duration, SystemTime};

use tete_core::host::{Need, Process};
use tete_core::{Action, Companion, ExpectedItem, Finding, Guard, Host, Target, Trash};

use crate::place::{Place, fold};
use crate::plain::{is_plain, is_too_long, literal};
use crate::protect::Protected;
use crate::recent::Recent;
use crate::report::KeptReason;
use crate::tree::Tree;

type Verdict<T = ()> = Result<T, KeptReason>;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// The gates of one run.
pub struct Gates<'a> {
    host: &'a dyn Host,
    trash: &'a dyn Trash,
    protected: Option<Protected>,
    processes: Recent<Option<Vec<Process>>>,
    installer: Recent<Option<bool>>,
    references: Recent<Option<Vec<(Place, Need)>>>,
}

/// Passed every gate once. Good enough to be announced in the journal, but
/// not to be moved.
pub struct Checked<'a> {
    target: &'a Target,
    guard: &'a Guard,
    tree: Tree,
}

impl Checked<'_> {
    pub fn bytes(&self) -> u64 {
        self.tree.bytes
    }

    pub fn files(&self) -> u64 {
        self.tree.files.len() as u64
    }

    pub fn is_dir(&self) -> bool {
        self.tree.is_dir
    }
}

/// Passed every gate a second time, after it was announced, without the
/// slightest change. Only `Gates::clear` can make one, and only a `Cleared`
/// target can be moved.
pub struct Cleared<'a> {
    target: &'a Target,
    expected: ExpectedItem,
    /// Keeps the folders above from being swapped until the move is over.
    _held: Vec<File>,
}

impl Cleared<'_> {
    pub fn path(&self) -> &Path {
        &self.target.path
    }

    pub fn expected(&self) -> &ExpectedItem {
        &self.expected
    }
}

impl<'a> Gates<'a> {
    /// `limit` is how old an answer about the whole system may be.
    pub fn new(host: &'a dyn Host, trash: &'a dyn Trash, limit: Duration) -> Self {
        Self {
            host,
            trash,
            protected: Protected::new(&host.folders()),
            processes: Recent::new(limit),
            installer: Recent::new(limit),
            references: Recent::new(limit),
        }
    }

    /// The gates that only need names. One bad target spoils the finding,
    /// because the rule behind it is wrong.
    pub fn admit(&self, finding: &Finding) -> Verdict {
        is_offered(finding)?;
        for target in &finding.targets {
            is_plain_path(target)?;
            is_inside_root(target)?;
            self.is_not_protected(target)?;
        }
        Ok(())
    }

    /// All gates that look at the disk and the system.
    pub fn check<'t>(&self, guard: &'t Guard, target: &'t Target) -> Verdict<Checked<'t>> {
        let tree = self.inspect(guard, target)?;
        Ok(Checked { target, guard, tree })
    }

    /// The same gates again, at the last moment. `needed` is what the rest of
    /// the run will put into the bin of this drive, this target included.
    pub fn clear<'t>(&self, checked: &Checked<'t>, needed: u64) -> Verdict<Cleared<'t>> {
        let target = checked.target;
        let held = hold_folders_above(target)?;
        self.is_still_not_protected(target)?;
        // Never reuse cached system answers for the final look.
        self.processes.clear();
        self.installer.clear();
        self.references.clear();
        let tree = self.inspect(checked.guard, target)?;
        if tree != checked.tree {
            return Err(KeptReason::Changed);
        }
        self.fits(&target.path, needed)?;
        let expected = ExpectedItem { identity: target.identity, contents: tree.contents };
        Ok(Cleared { target, expected, _held: held })
    }

    /// Does the bin of this drive take `needed` bytes?
    pub fn fits(&self, path: &Path, needed: u64) -> Verdict {
        let room = self.trash.room(path).ok_or(KeptReason::Unknown)?;
        // A bin without any room is switched off. Even an empty file would be
        // deleted for good there.
        ensure(room > 0 && needed <= room, KeptReason::TrashFull)
    }

    fn inspect(&self, guard: &Guard, target: &Target) -> Verdict<Tree> {
        exists(&target.path)?;
        self.is_on_a_fixed_drive(&target.path)?;
        self.no_detour_on_the_way(target)?;
        is_spelled_as_on_disk(&target.path)?;
        self.is_the_scanned_one(target)?;
        self.owners_are_closed(guard)?;
        self.no_installer_runs(guard)?;
        self.nothing_points_at(guard, target)?;
        self.companion_holds(target)?;
        let tree = Tree::read(self.host, self.protected()?, &target.path)?;
        has_not_grown(target, &tree)?;
        is_old_enough(guard, &tree)?;
        self.no_program_runs_from(target, &tree)?;
        self.nothing_is_open(&tree)?;
        Ok(tree)
    }

    fn protected(&self) -> Verdict<&Protected> {
        self.protected.as_ref().ok_or(KeptReason::Unknown)
    }

    fn is_not_protected(&self, target: &Target) -> Verdict {
        let forbidden = self.protected()?.forbids(&target.path);
        ensure(!forbidden, KeptReason::Protected)
    }

    /// Asks for the list again. A run may take minutes, and meanwhile a cloud
    /// service may have been set up or a folder of the user moved.
    fn is_still_not_protected(&self, target: &Target) -> Verdict {
        let now = Protected::new(&self.host.folders()).ok_or(KeptReason::Unknown)?;
        ensure(!now.forbids(&target.path), KeptReason::Protected)
    }

    /// The name alone is not enough: a network share or a stick may be mounted
    /// into a folder of a fixed drive.
    fn is_on_a_fixed_drive(&self, path: &Path) -> Verdict {
        let drives = self.host.drives();
        let volume = self.host.identity(path).ok_or(KeptReason::Unknown)?.volume;
        let is_same = |root: &Path| self.host.identity(root).is_some_and(|root| root.volume == volume);
        let local = drives.iter().any(|drive| path.starts_with(&drive.root))
            && drives.iter().any(|drive| is_same(&drive.root));
        ensure(local, KeptReason::NotLocal)
    }

    /// Looks at every folder from the drive down, and at the target.
    fn no_detour_on_the_way(&self, target: &Target) -> Verdict {
        is_direct(self.host, target.path.ancestors())
    }

    fn is_the_scanned_one(&self, target: &Target) -> Verdict {
        let found = self.host.identity(&target.path);
        let found = found.ok_or(KeptReason::Unknown)?;
        ensure(found == target.identity, KeptReason::Replaced)
    }

    fn owners_are_closed(&self, guard: &Guard) -> Verdict {
        let processes = self.processes.get(|| self.host.processes());
        let processes = (*processes).as_ref().ok_or(KeptReason::Unknown)?;
        let open = guard
            .owners
            .iter()
            .find(|owner| processes.iter().any(|process| process.name.eq_ignore_ascii_case(owner)));
        open.map_or(Ok(()), |owner| Err(KeptReason::OwnerOpen(owner)))
    }

    fn no_installer_runs(&self, guard: &Guard) -> Verdict {
        if !guard.no_installer {
            return Ok(());
        }
        let busy = self.installer.get(|| self.host.installer_busy());
        let busy = (*busy).ok_or(KeptReason::Unknown)?;
        ensure(!busy, KeptReason::InstallerBusy)
    }

    /// A reference to something inside counts, and so does one to a folder
    /// that holds the target.
    fn nothing_points_at(&self, guard: &Guard, target: &Target) -> Verdict {
        if !guard.unreferenced && !guard.only_for_repairs {
            return Ok(());
        }
        let references = self.references.get(|| {
            let found = self.host.references()?;
            Some(found.iter().map(|to| (Place::of(&to.path), to.need)).collect())
        });
        let references = (*references).as_ref().ok_or(KeptReason::Unknown)?;
        let place = Place::of(&target.path);
        let counts = |need: Need| guard.unreferenced || need != Need::Repair;
        let referenced =
            references.iter().any(|(to, need)| counts(*need) && to.names().len() > 1 && to.overlaps(&place));
        ensure(!referenced, KeptReason::Referenced)
    }

    /// A duplicate needs its kept copy untouched; a backup needs its main file
    /// still present, non-empty, and at least as new.
    fn companion_holds(&self, target: &Target) -> Verdict {
        let Some(companion) = &target.companion else {
            return Ok(());
        };
        let path = match companion {
            Companion::Unchanged { path, .. } | Companion::NewerMain { path, .. } => path,
        };
        ensure(is_plain(path), KeptReason::OddPath)?;
        exists(path)?;
        self.is_on_a_fixed_drive(path)?;
        is_direct(self.host, path.ancestors())?;
        is_spelled_as_on_disk(path)?;
        let meta = fs::symlink_metadata(literal(path)).map_err(|_| KeptReason::Unknown)?;
        ensure(meta.is_file(), KeptReason::Changed)?;
        let modified = meta.modified().map_err(|_| KeptReason::Unknown)?;
        let found = self.host.identity(path).ok_or(KeptReason::Unknown)?;
        ensure(found != target.identity && meta.len() > 0, KeptReason::Changed)?;
        match companion {
            Companion::Unchanged { identity, bytes, modified: expected, .. } => ensure(
                found == *identity && meta.len() == *bytes && modified == *expected,
                KeptReason::Changed,
            ),
            Companion::NewerMain { not_older_than, .. } => {
                ensure(modified >= *not_older_than, KeptReason::Changed)
            }
        }
    }

    /// A running program may keep no handle on its own file. If the system
    /// does not tell where a process was started, its name has to do.
    fn no_program_runs_from(&self, target: &Target, tree: &Tree) -> Verdict {
        let processes = self.processes.get(|| self.host.processes());
        let processes = (*processes).as_ref().ok_or(KeptReason::Unknown)?;
        let place = Place::of(&target.path);
        let runs_here = |process: &Process| match &process.path {
            Some(path) => Place::of(path).is_within(&place),
            None => tree.files.iter().any(|file| {
                file.file_name().is_some_and(|name| fold(&name.to_string_lossy()) == fold(&process.name))
            }),
        };
        ensure(!processes.iter().any(runs_here), KeptReason::InUse)
    }

    fn nothing_is_open(&self, tree: &Tree) -> Verdict {
        for file in &tree.files {
            let open = self.host.in_use(file).ok_or(KeptReason::Unknown)?;
            ensure(!open, KeptReason::InUse)?;
        }
        Ok(())
    }
}

fn ensure(good: bool, otherwise: KeptReason) -> Verdict {
    if good { Ok(()) } else { Err(otherwise) }
}

fn is_offered(finding: &Finding) -> Verdict {
    let offered =
        finding.group.removable() && finding.action == Action::Recycle && !finding.targets.is_empty();
    ensure(offered, KeptReason::NotOffered)
}

fn is_plain_path(target: &Target) -> Verdict {
    let plain = is_plain(&target.path) && is_plain(&target.root);
    ensure(plain, KeptReason::OddPath)?;
    ensure(!is_too_long(&target.path), KeptReason::PathTooLong)
}

/// Strictly inside, compared letter by letter. The root itself stays, and a
/// whole drive is no root.
fn is_inside_root(target: &Target) -> Verdict {
    let inside = target.path.strip_prefix(&target.root).is_ok_and(|rest| {
        rest.components().next().is_some()
            && rest.components().all(|part| matches!(part, Component::Normal(_)))
    });
    let bounded = target.root.parent().is_some();
    ensure(inside && bounded, KeptReason::OutsideRoot)
}

fn exists(path: &Path) -> Verdict {
    let missing = is_missing(path).ok_or(KeptReason::Unknown)?;
    ensure(!missing, KeptReason::Missing)
}

/// Is there certainly nothing at this path?
pub fn is_missing(path: &Path) -> Option<bool> {
    match fs::symlink_metadata(literal(path)) {
        Ok(_) => Some(false),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Some(true),
        Err(_) => None,
    }
}

/// Refuses links and files in the cloud.
pub fn is_direct<'p>(host: &dyn Host, places: impl Iterator<Item = &'p Path>) -> Verdict {
    for place in places {
        let detour = host.detour(place).ok_or(KeptReason::Unknown)?;
        ensure(!detour, KeptReason::Detour)?;
    }
    Ok(())
}

/// A short name such as `LONGNA~1`, or a drive letter that stands for a
/// folder, would slip past every comparison of names.
fn is_spelled_as_on_disk(path: &Path) -> Verdict {
    let real = fs::canonicalize(literal(path)).map_err(|_| KeptReason::Unknown)?;
    let lower = |path: &Path| path.to_str().map(str::to_lowercase);
    let (real, typed) = (lower(&real), lower(&literal(path)));
    ensure(real.is_some() && real == typed, KeptReason::Detour)
}

/// Never more than the user agreed to, and nothing newer than what the scan
/// judged. Folders are left out here: their times change when anything inside
/// is removed.
fn has_not_grown(target: &Target, tree: &Tree) -> Verdict {
    let same = tree.bytes <= target.bytes
        && tree.files.len() as u64 <= target.files
        && tree.newest_file.is_none_or(|newest| newest <= target.newest)
        && tree.contents.iter().all(|file| target.entries.binary_search(file).is_ok());
    ensure(same, KeptReason::Changed)
}

/// Folders count as well. A time in the future counts as brand new.
fn is_old_enough(guard: &Guard, tree: &Tree) -> Verdict {
    let age = SystemTime::now().duration_since(tree.newest).map_err(|_| KeptReason::TooNew)?;
    ensure(age >= DAY * guard.min_age_days, KeptReason::TooNew)
}

/// Opens every folder from the root of the rule down to the target in a way
/// that forbids others to rename or remove it.
#[cfg(windows)]
fn hold_folders_above(target: &Target) -> Verdict<Vec<File>> {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_LIST_DIRECTORY: u32 = 0x1;
    const FILE_SHARE_READ_WRITE: u32 = 0x1 | 0x2;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;

    target
        .path
        .ancestors()
        .skip(1)
        .take_while(|folder| folder.starts_with(&target.root))
        .map(|folder| {
            fs::OpenOptions::new()
                .access_mode(FILE_LIST_DIRECTORY)
                .share_mode(FILE_SHARE_READ_WRITE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(literal(folder))
                .map_err(|_| KeptReason::Unknown)
        })
        .collect()
}

/// Other systems have no such lock.
#[cfg(not(windows))]
fn hold_folders_above(_target: &Target) -> Verdict<Vec<File>> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tete_core::Identity;

    use super::*;

    /// The check of the spelling comes first and refuses the same paths. This
    /// one has to hold on its own as well.
    #[test]
    fn the_way_back_out_of_the_root_is_not_inside() {
        let root = std::env::temp_dir().join("root");
        let inside = |rest: &str| {
            let target = Target {
                path: rest.split('/').fold(root.clone(), |path: PathBuf, part| path.join(part)),
                root: root.clone(),
                identity: Identity { volume: 0, file: 0 },
                bytes: 0,
                files: 0,
                newest: SystemTime::UNIX_EPOCH,
                entries: Vec::new(),
                companion: None,
            };
            is_inside_root(&target)
        };
        assert_eq!(inside("a/b"), Ok(()));
        assert_eq!(inside("../b"), Err(KeptReason::OutsideRoot));
        assert_eq!(inside("a/../../b"), Err(KeptReason::OutsideRoot));
    }
}
