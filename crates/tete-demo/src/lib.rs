//! An invented PC, for trying Tê Tê without touching a real one.

mod clean;
mod data;
mod gallery;
mod history;
mod pace;
mod plan;
mod scan;
mod vitals;
mod world;

#[cfg(test)]
mod tests;

use std::sync::mpsc::Sender;
use std::time::SystemTime;

use chrono::Local;
use tete_app::{Cmd, Msg};

use crate::data::drawings::{self, Sheet};
use crate::data::{machine, replies, startup};
use crate::pace::Pace;
use crate::world::{Shared, World};

/// Answers commands the way a real PC would, in the same order and at a
/// believable pace. Nothing on disk is read or changed.
pub struct Demo {
    out: Sender<Msg>,
    pace: Pace,
    world: Shared,
    sheets: [Vec<Sheet>; 3],
    /// How to stop the running jobs.
    scan: Option<Sender<()>>,
    clean: Option<Sender<()>>,
    /// Vital signs stop when this is dropped.
    _pulse: Sender<()>,
}

impl Demo {
    /// Starts reporting vital signs at once.
    pub fn new(out: Sender<Msg>) -> Self {
        Self::paced(out, Pace::REAL)
    }

    fn paced(out: Sender<Msg>, pace: Pace) -> Self {
        let world = Shared::new(World::new(Local::now()));
        // Sending fails only when the program is on its way out.
        let _ = out.send(Msg::Machine(machine::machine()));
        let journal = world.lock().journal();
        let _ = out.send(journal);
        let _pulse = vitals::start(out.clone(), world.clone(), pace.vitals);
        let sheets = drawings::batches(SystemTime::now());
        Self { out, pace, world, sheets, scan: None, clean: None, _pulse }
    }

    /// The startup entries that the invented owner has pinned.
    pub fn pins() -> Vec<String> {
        startup::PINNED.map(str::to_owned).to_vec()
    }

    pub fn run(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Scan { from } => {
                self.scan = Some(scan::start(self.out.clone(), self.world.clone(), self.pace, from));
            }
            Cmd::StopScan => stop(&self.scan),
            Cmd::Clean(findings) => {
                self.clean = Some(clean::start(self.out.clone(), self.world.clone(), self.pace, findings));
            }
            Cmd::StopClean => stop(&self.clean),
            Cmd::Undo(record) => self.answer(|world| world.undo(record)),
            Cmd::Purge(record) => self.answer(|world| world.purge(record)),
            Cmd::SetStartup { id, enabled, .. } => self.answer(|world| world.set_startup(&id, enabled)),
            Cmd::LogPin { name, pinned } => self.answer(|world| world.log_pin(name, pinned)),
            Cmd::LoadStartup => self.answer(|world| vec![world.startup_list()]),
            Cmd::FindDrawings => gallery::find(self.out.clone(), &self.sheets, self.pace),
            Cmd::Preview { path, width, height, .. } => {
                gallery::preview(self.out.clone(), &self.sheets, path, (width, height), self.pace);
            }
            Cmd::Open(_) => self.send(Msg::Failed(replies::OPENS_NO_FILE)),
            Cmd::Reveal(_) => self.send(Msg::Failed(replies::SHOWS_NO_FOLDER)),
            Cmd::OpenUri(_) => self.send(Msg::Failed(replies::OPENS_NO_SETTINGS)),
            // Keeping settings and closing are the program's own business.
            Cmd::Save(_) | Cmd::Quit => {}
        }
    }

    fn answer(&self, change: impl FnOnce(&mut World) -> Vec<Msg>) {
        let messages = change(&mut self.world.lock());
        messages.into_iter().for_each(|message| self.send(message));
    }

    fn send(&self, message: Msg) {
        let _ = self.out.send(message);
    }
}

fn stop(job: &Option<Sender<()>>) {
    if let Some(job) = job {
        // A job that is over no longer listens.
        let _ = job.send(());
    }
}
