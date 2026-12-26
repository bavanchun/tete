//! The state of the invented PC: what is still on its disks and what is not.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, Local};
use tete_app::Msg;
use tete_core::{Area, Drive, Finding, Phrase, Record, StartupApp};

use crate::data::findings::{self, Case};
use crate::data::{journal, machine, replies, startup};

/// The one PC that the commands and the background jobs share.
#[derive(Clone)]
pub struct Shared(Arc<Mutex<World>>);

impl Shared {
    pub fn new(world: World) -> Self {
        Self(Arc::new(Mutex::new(world)))
    }

    /// A job that died while holding it leaves a PC that is still usable.
    pub fn lock(&self) -> MutexGuard<'_, World> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct World {
    pub cases: Vec<Case>,
    /// Ids of the findings that were moved off their places.
    pub removed: HashSet<String>,
    pub drives: Vec<Drive>,
    pub startup: Vec<StartupApp>,
    /// Oldest first.
    pub records: Vec<Record>,
}

impl World {
    pub fn new(now: DateTime<Local>) -> Self {
        Self {
            cases: findings::all(now),
            removed: HashSet::new(),
            drives: machine::drives(),
            startup: startup::all(),
            records: journal::older(now),
        }
    }

    /// What a scan of this area finds now.
    pub fn found_in(&self, area: Area) -> Vec<Finding> {
        let present = |finding: &&Finding| finding.area == area && !self.removed.contains(&finding.id);
        self.cases.iter().map(|case| &case.finding).filter(present).cloned().collect()
    }

    /// Takes a finding off its place and says how big it was, or why it stays.
    pub fn take(&mut self, id: &str) -> Result<u64, Phrase> {
        let case = self.cases.iter().find(|case| case.finding.id == id).ok_or(replies::NOT_THERE)?;
        if !case.finding.selectable() {
            return Err(replies::LEFT_ALONE);
        }
        if case.in_use {
            return Err(replies::IN_USE);
        }
        let bytes = case.finding.bytes;
        if self.removed.insert(id.to_owned()) { Ok(bytes) } else { Err(replies::NOT_THERE) }
    }

    /// Gives space back to the drive that holds this path.
    pub fn free_up(&mut self, path: &Path, bytes: u64) {
        let path = path.to_string_lossy();
        if let Some(drive) = self.drives.iter_mut().find(|drive| path.starts_with(&drive.name)) {
            drive.free = (drive.free + bytes).min(drive.total);
        }
    }

    pub fn startup_list(&self) -> Msg {
        Msg::Startup(self.startup.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finding_is_taken_only_once_and_only_if_it_may_be() {
        let mut world = World::new(Local::now());
        assert!(world.take("nv").is_ok());
        assert_eq!(world.take("nv"), Err(replies::NOT_THERE));
        assert_eq!(world.take("temp"), Err(replies::IN_USE));
        assert_eq!(world.take("wu"), Err(replies::LEFT_ALONE));
        assert_eq!(world.take("rdr"), Err(replies::LEFT_ALONE));
        assert_eq!(world.take("no such thing"), Err(replies::NOT_THERE));
    }
}
