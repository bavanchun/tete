//! How far the check of the PC has come.

use chrono::{DateTime, Local};
use tete_core::Area;

pub const AREAS: usize = Area::ALL.len();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scan {
    /// `done` areas are finished and the next one is being read.
    Running {
        done: usize,
        stopping: bool,
        skipped: u32,
    },
    Stopped {
        done: usize,
        skipped: u32,
    },
    Finished {
        at: DateTime<Local>,
        skipped: u32,
    },
}

impl Scan {
    pub const fn start() -> Self {
        Self::Running { done: 0, stopping: false, skipped: 0 }
    }

    /// Goes on where a stopped scan left off, or starts again.
    pub const fn again(self) -> Self {
        match self {
            Self::Stopped { done, skipped } if done < AREAS => {
                Self::Running { done, stopping: false, skipped }
            }
            _ => Self::start(),
        }
    }

    pub const fn done(self) -> usize {
        match self {
            Self::Running { done, .. } | Self::Stopped { done, .. } => done,
            Self::Finished { .. } => AREAS,
        }
    }

    pub const fn running(self) -> bool {
        matches!(self, Self::Running { .. })
    }

    /// Everything was seen, so there is enough for a score.
    pub const fn complete(self) -> bool {
        matches!(self, Self::Finished { .. })
    }

    /// The area being read, or the one to go on with.
    pub fn area(self) -> Area {
        Area::ALL[self.done().min(AREAS - 1)]
    }

    pub fn enter(&mut self, area: Area) {
        if let Self::Running { done, .. } = self {
            *done = Area::ALL.iter().position(|&a| a == area).unwrap_or(*done);
        }
    }

    pub fn finish(&mut self, at: DateTime<Local>, areas_done: usize, skipped: u32, stopped: bool) {
        let before = match *self {
            Self::Running { skipped, .. } | Self::Stopped { skipped, .. } => skipped,
            Self::Finished { .. } => 0,
        };
        let skipped = skipped + before;
        *self = if stopped {
            Self::Stopped { done: areas_done.max(self.done()).min(AREAS), skipped }
        } else {
            Self::Finished { at, skipped }
        };
    }
}
