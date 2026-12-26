//! What the interface hears and what it asks for.
//!
//! The interface never touches the system. It receives a [`Msg`] when something
//! became known and returns a [`Cmd`] when it wants something done.

use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Local};
use tete_core::{
    Area, Drawing, DrawingKind, Finding, Lang, Machine, Phrase, Record, Sketch, StartupApp, Vitals,
};

/// Choices that survive a restart.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    pub lang: Lang,
    /// Keep the scenery still.
    pub still: bool,
    /// Startup entries the user wants to keep, by id.
    pub pins: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Machine(Machine),
    /// Arrives twice a second.
    Vitals(Vitals),

    ScanEntered(Area),
    Found(Box<Finding>),
    ScanFinished {
        at: DateTime<Local>,
        areas_done: usize,
        /// Folders that could not be read.
        skipped: u32,
        /// The user stopped it before it had seen everything.
        stopped: bool,
    },

    /// The whole list, newest first, after every change.
    Journal(Vec<Record>),

    /// Bytes moved so far, over all findings of the run.
    CleanProgress(u64),
    CleanFinished {
        /// Findings that are in the Recycle Bin now.
        moved: Vec<String>,
        /// Findings that stayed, and why.
        kept: Vec<(String, Phrase)>,
        bytes: u64,
        /// What to undo or purge. `None` if nothing was moved.
        record: Option<u64>,
    },
    Undone {
        record: u64,
        restored: u32,
        /// Items that were no longer in the bin.
        lost: u32,
    },
    Purged {
        record: u64,
        bytes: u64,
        failed: u32,
    },

    Startup(Vec<StartupApp>),

    /// A batch of files. Batches add up until `DrawingsFinished`.
    Drawings(Vec<Drawing>),
    DrawingsFinished,
    /// `None` when the file carries no usable preview.
    Preview {
        path: PathBuf,
        sketch: Option<Arc<Sketch>>,
    },

    /// Something the user asked for did not work, in words for the user.
    Failed(Phrase),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cmd {
    /// Starts at this index of [`Area::ALL`].
    Scan {
        from: usize,
    },
    StopScan,
    Clean(Vec<Finding>),
    /// Stops after the item that is being moved.
    StopClean,
    /// Undoes one record of the journal, whatever kind it is.
    Undo(u64),
    /// Deletes the items of this record from the Recycle Bin for good.
    Purge(u64),
    SetStartup {
        id: String,
        name: String,
        enabled: bool,
    },
    LoadStartup,
    FindDrawings,
    Preview {
        path: PathBuf,
        kind: DrawingKind,
        /// Largest useful size in pixels.
        width: u32,
        height: u32,
    },
    /// Opens a file with its own program.
    Open(PathBuf),
    /// Shows a file or folder in the file manager.
    Reveal(PathBuf),
    OpenUri(&'static str),
    Save(Settings),
    /// Writes a pin or unpin to the journal.
    LogPin {
        name: String,
        pinned: bool,
    },
    Quit,
}
