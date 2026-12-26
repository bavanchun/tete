//! What Tê Tê knows about each place. One module per kind of thing.

mod autodesk;
mod backups;
mod bin;
mod browsers;
mod crashes;
mod downloads;
mod duplicates;
mod graphics;
mod last_use;
mod leftovers;
mod nvidia;
mod packages;
mod steam;
mod temp;
mod temp_folders;
mod thumbnails;
mod updaters;
pub mod user_files;
mod windows;

use std::path::{Path, PathBuf};

use tete_core::{Area, Group, Guard, Phrase};

use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::walk::{self, measure};
use crate::when::Age;
use crate::words;

pub fn run(scan: &Scan, area: Area) {
    match area {
        Area::Temp => {
            packages::run(scan);
            updaters::run(scan);
            temp::run(scan);
        }
        Area::RecycleBin => bin::run(scan),
        Area::Browsers => browsers::run(scan),
        Area::Graphics => graphics::run(scan),
        Area::Steam => steam::run(scan),
        Area::Autodesk => {
            autodesk::run(scan);
            backups::run(scan);
        }
        Area::Nvidia => nvidia::run(scan),
        Area::CrashReports => crashes::run(scan),
        Area::WindowsUpdate => windows::run(scan),
        Area::Thumbnails => thumbnails::run(scan),
        Area::Downloads => downloads::run(scan),
        Area::Duplicates => duplicates::run(scan),
        Area::Leftovers => leftovers::run(scan),
        Area::LastUse => last_use::run(scan),
    }
}

/// `base` with the parts of `below`, written with forward slashes.
fn under(base: &Path, below: &str) -> PathBuf {
    let mut path = base.to_owned();
    path.extend(below.split('/'));
    path
}

/// Measures the given folders or files and leaves out what does not exist.
fn items(scan: &Scan, root: &Path, paths: Vec<PathBuf>) -> Vec<Item> {
    let trees = measure(scan, &paths);
    paths
        .into_iter()
        .zip(trees)
        .filter(|(_, tree)| tree.files > 0 || tree.newest().is_some())
        .map(|(path, tree)| Item::new(root, path, tree))
        .collect()
}

/// The age of the newest thing in all of them.
fn age_of(scan: &Scan, items: &[Item], min_days: u32) -> Age {
    items.iter().map(|item| Age::of(item.tree.newest(), scan.now, min_days)).fold(Age::Enough, Age::worst)
}

/// "Yes" only if every answer is yes. One "no" outweighs any "don't know".
fn all(answers: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    let mut known = Some(true);
    for answer in answers {
        match answer {
            Some(true) => {}
            Some(false) => return Some(false),
            None => known = None,
        }
    }
    known
}

/// Does nothing run from this folder, and is no file in it open?
fn idle(scan: &Scan, folder: &Path) -> Option<bool> {
    /// Asking about more files than this takes too long.
    const MOST_FILES: usize = 2_000;
    if scan.quiet(folder)? {
        let files = walk::files(scan, folder);
        if files.len() > MOST_FILES {
            return None;
        }
        all(scan.free(&files))
    } else {
        Some(false)
    }
}

/// A cache that one program fills and can fill again.
struct Cache<'a> {
    rule: &'static str,
    /// Tells findings of the same rule apart.
    id: Option<&'a str>,
    area: Area,
    owner: &'a str,
    /// File names of the programs that must be closed.
    programs: &'static [&'static str],
    name: Phrase,
    about: Phrase,
    outcome: Phrase,
    /// What is certainly not in there.
    safe: Phrase,
}

impl Cache<'_> {
    fn report(self, scan: &Scan, home: &Path, items: Vec<Item>) {
        if items.is_empty() {
            return;
        }
        let owner = self.owner;
        let closed = scan.closed(self.programs);
        let case = Case::new(
            self.rule,
            self.area,
            Group::Cache,
            Text {
                name: self.name,
                about: self.about,
                reason: words::rebuilds(owner),
                outcome: self.outcome,
            },
        );
        let case = match self.id {
            Some(id) => case.about_one(id),
            None => case,
        };
        case.plus(words::rebuilds_when_needed(owner))
            .prove(closed, words::is_closed(owner), words::risky_while_open(owner))
            .plus(self.safe)
            .wait_while(closed == Some(false), words::is_open(owner), words::close_then_scan(owner))
            .guard(Guard { owners: self.programs.to_vec(), ..Guard::default() })
            .reveal(home)
            .close(scan, items);
    }
}
