//! What can lie on top of a screen. There is never more than one.

use std::path::PathBuf;

use tete_core::Phrase;

use super::cleaning::{Cleaning, Stage};
use crate::words::dialogs as words;

#[derive(Debug, Clone)]
pub struct Overlay {
    pub opened: f64,
    pub kind: Kind,
    /// The selected button. Pressing the first one never loses anything for
    /// good.
    pub choice: usize,
}

#[derive(Debug, Clone)]
pub enum Kind {
    Help,
    Log,
    Ask(Question),
    Cleaning(Cleaning),
}

/// A question about something outside of Tê Tê.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    Uninstall { name: Phrase, uri: &'static str },
    OpenOlder { path: PathBuf, name: String, old: u16, new: u16 },
}

/// What a button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Close,
    Clean,
    Undo,
    AskPurge,
    BackToResult,
    Purge,
    Health,
    Open,
}

#[derive(Debug, Clone)]
pub struct Choice {
    pub key: Option<char>,
    pub label: Phrase,
    /// Cannot be taken back.
    pub grave: bool,
    pub then: Then,
}

impl Choice {
    const fn new(label: Phrase, then: Then) -> Self {
        Self { key: None, label, grave: false, then }
    }

    fn key(self, key: char) -> Self {
        Self { key: Some(key), ..self }
    }

    fn grave(self) -> Self {
        Self { grave: true, ..self }
    }
}

impl Overlay {
    pub const fn new(kind: Kind, now: f64) -> Self {
        Self { opened: now, kind, choice: 0 }
    }

    /// The buttons, from left to right.
    pub fn choices(&self) -> Vec<Choice> {
        match &self.kind {
            Kind::Help | Kind::Log => Vec::new(),
            Kind::Ask(Question::Uninstall { .. }) => vec![
                Choice::new(words::KEEP_APP, Then::Close),
                Choice::new(words::OPEN_UNINSTALLER, Then::Open).grave(),
            ],
            Kind::Ask(Question::OpenOlder { .. }) => {
                vec![Choice::new(words::GO_BACK, Then::Close), Choice::new(words::OPEN_ANYWAY, Then::Open)]
            }
            Kind::Cleaning(cleaning) => choices(&cleaning.stage),
        }
    }
}

fn choices(stage: &Stage) -> Vec<Choice> {
    match stage {
        Stage::Ask(_) => {
            vec![Choice::new(words::MOVE_TO_BIN, Then::Clean), Choice::new(words::GO_BACK, Then::Close)]
        }
        Stage::Moved(outcome) if outcome.record.is_none() => vec![Choice::new(words::CLOSE, Then::Close)],
        Stage::Moved(_) => vec![
            Choice::new(words::LEAVE_THERE, Then::Close),
            Choice::new(words::PUT_BACK, Then::Undo).key('u'),
            Choice::new(words::DELETE, Then::AskPurge).key('x').grave(),
        ],
        Stage::Sure { back, .. } => vec![
            Choice::new(words::KEEP_THEM, if back.is_some() { Then::BackToResult } else { Then::Close }),
            Choice::new(words::DELETE_NOW, Then::Purge).grave(),
        ],
        Stage::Purged { .. } => {
            vec![Choice::new(words::TO_HEALTH, Then::Health), Choice::new(words::STAY, Then::Close)]
        }
        Stage::Running { .. } | Stage::Undoing(_) | Stage::Purging { .. } => Vec::new(),
    }
}

/// Lines of the journal that fit on the screen.
pub const fn log_rows(height: i32) -> i32 {
    height - 12
}
