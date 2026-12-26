//! The real PC behind the interface.
//!
//! Reading happens side by side. Everything that changes something goes through
//! one keeper, one job after the other, so that no two changes can meet.

mod drawings;
mod keeper;
mod scanner;
mod words;

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use tete_app::{Cmd, Msg};
use tete_core::Phrase;
use tete_platform::host::SystemHost;
use tete_platform::shell;
use tete_platform::vitals::{self, Meter};

use crate::config::Config;
use crate::runtime::{Backend, Event};

use drawings::Drawings;
use keeper::{Job, Keeper};
use scanner::Scanner;

const PULSE: Duration = Duration::from_millis(500);

/// Sends messages to the interface. After it is gone they go nowhere.
#[derive(Clone)]
pub struct Outbox(Sender<Event>);

impl Outbox {
    /// `false` once nobody listens any more.
    pub fn send(&self, msg: Msg) -> bool {
        self.0.send(Event::Message(msg)).is_ok()
    }

    fn sorry(&self, vi: &'static str, en: &'static str) {
        self.send(Msg::Failed(Phrase::new(vi, en)));
    }
}

pub struct Pc {
    out: Outbox,
    scanner: Scanner,
    drawings: Drawings,
    keeper: Keeper,
}

impl Pc {
    /// Fails if the journal cannot be opened.
    pub fn new(out: Sender<Event>, config: Config) -> io::Result<Self> {
        let out = Outbox(out);
        let host = Arc::new(SystemHost);
        let keeper = Keeper::new(host.clone(), out.clone(), config)?;
        watch(out.clone());
        Ok(Self {
            scanner: Scanner::new(host.clone(), out.clone()),
            drawings: Drawings::new(host, out.clone()),
            keeper,
            out,
        })
    }

    fn open(&self, path: &Path) {
        if shell::open(path).is_err() {
            self.out.sorry("Không mở được tệp này.", "This file could not be opened.");
        }
    }

    fn reveal(&self, path: &Path) {
        if shell::reveal(path).is_err() {
            self.out.sorry("Không mở được thư mục này.", "This folder could not be opened.");
        }
    }

    fn open_uri(&self, uri: &str) {
        if shell::open_uri(uri).is_err() {
            self.out.sorry("Không mở được trang cài đặt này.", "This settings page could not be opened.");
        }
    }
}

impl Backend for Pc {
    fn run(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Scan { from } => self.scanner.start(from),
            Cmd::StopScan => self.scanner.stop(),
            Cmd::FindDrawings => self.drawings.find(),
            Cmd::Preview { path, kind, width, height } => self.drawings.preview(path, kind, (width, height)),
            Cmd::Open(path) => self.open(&path),
            Cmd::Reveal(path) => self.reveal(&path),
            Cmd::OpenUri(uri) => self.open_uri(uri),
            Cmd::StopClean => self.keeper.stop_cleaning(),
            Cmd::Clean(findings) => self.keeper.add(Job::Clean(findings)),
            Cmd::Undo(record) => self.keeper.add(Job::Undo(record)),
            Cmd::Purge(record) => self.keeper.add(Job::Purge(record)),
            Cmd::LoadStartup => self.keeper.add(Job::LoadStartup),
            Cmd::SetStartup { id, name, enabled } => self.keeper.add(Job::SetStartup { id, name, enabled }),
            Cmd::LogPin { name, pinned } => self.keeper.add(Job::LogPin { name, pinned }),
            Cmd::Save(settings) => self.keeper.add(Job::Save(settings)),
            Cmd::Quit => {
                self.scanner.stop();
                self.drawings.stop();
                self.keeper.finish();
            }
        }
    }
}

/// Reports the vital signs for as long as somebody listens.
fn watch(out: Outbox) {
    thread::spawn(move || {
        let mut meter = Meter::new();
        if !out.send(Msg::Machine(vitals::machine())) {
            return;
        }
        while out.send(Msg::Vitals(meter.read())) {
            thread::sleep(PULSE);
        }
    });
}
