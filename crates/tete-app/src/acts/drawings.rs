//! Opening drawings.

use std::path::PathBuf;

use crate::Cmd;
use crate::state::State;
use crate::state::overlay::{Kind, Question};
use crate::words::toasts;

impl State {
    /// A Revit file from an older release needs a warning first: saving it
    /// would lock out everyone who still uses that release.
    pub(super) fn open_drawing(&mut self) {
        let Some(file) = self.drawings.current().map(|s| s.file.clone()) else { return };
        self.drawings.typing = false;
        match self.drawings.outgrown_by(&file) {
            Some((old, new)) => {
                self.open(Kind::Ask(Question::OpenOlder { path: file.path, name: file.name, old, new }));
            }
            None => self.open_file(file.path, &file.name),
        }
    }

    pub(super) fn open_file(&mut self, path: PathBuf, name: &str) {
        self.ask_for(Cmd::Open(path));
        self.say(toasts::opening(name));
    }

    pub(super) fn reveal_drawing(&mut self) {
        let Some(path) = self.drawings.current().map(|s| s.file.path.clone()) else { return };
        self.ask_for(Cmd::Reveal(path));
        self.say(toasts::OPENING_FOLDER);
    }
}
