//! Ticking, clearing and looking closer on the Cleanup screen.

use tete_core::{Action, Group};

use crate::Cmd;
use crate::state::State;
use crate::state::cleaning::Cleaning;
use crate::state::cleanup::Cursor;
use crate::state::overlay::{Kind, Question};
use crate::words::toasts;

impl State {
    /// Space: ticks a row or a whole group.
    pub(super) fn toggle_line(&mut self) {
        match self.cleanup.cursor.clone() {
            Cursor::More(group) => self.cleanup.open(group),
            Cursor::Head(group) => self.toggle_group(group),
            Cursor::Row(id) => self.toggle_row(&id),
        }
    }

    fn toggle_group(&mut self, group: Group) {
        let ids = self.cleanup.tickable(|g| g == group);
        match group {
            Group::Hold => self.say(toasts::GROUP_ON_HOLD),
            Group::Unused => self.say(toasts::ONE_BY_ONE),
            _ if ids.is_empty() => self.say(toasts::GROUP_EMPTY),
            _ => self.cleanup.tick_all(&ids, !self.cleanup.all_ticked(&ids), self.now),
        }
    }

    fn toggle_row(&mut self, id: &str) {
        let Some(entry) = self.cleanup.entry(id) else { return };
        let finding = &entry.finding;
        if entry.tickable() {
            self.cleanup.tick(id, !self.cleanup.is_ticked(id), self.now);
        } else if !entry.here() {
            self.say(toasts::NOT_IN_PLACE);
        } else if finding.group != Group::Hold && matches!(finding.action, Action::OpenUri(_)) {
            self.say(toasts::APPS_ONE_BY_ONE);
        } else {
            self.warn(toasts::on_hold(&finding.name, &finding.reason));
        }
    }

    /// Everything that is easy to give up, or none of it.
    pub(super) fn tick_easy(&mut self) {
        let ids = self.cleanup.easy();
        if ids.is_empty() {
            self.say(toasts::NOTHING_TICKED);
        } else {
            self.cleanup.tick_all(&ids, !self.cleanup.all_ticked(&ids), self.now);
        }
    }

    /// Enter: opens what is closed, uninstalls an app, or asks about clearing.
    pub(super) fn enter_line(&mut self) {
        if let Cursor::More(group) = self.cleanup.cursor {
            self.cleanup.open(group);
            return;
        }
        let page = self.cleanup.at_cursor().filter(|e| e.here()).and_then(|e| match e.finding.action {
            Action::OpenUri(uri) => Some((e.finding.group, e.finding.name.clone(), uri)),
            Action::Recycle | Action::Report => None,
        });
        match page {
            Some((Group::Unused, name, uri)) => self.open(Kind::Ask(Question::Uninstall { name, uri })),
            Some((_, _, uri)) => self.open_page(uri),
            None => self.ask_to_clean(),
        }
    }

    pub(super) fn open_page(&mut self, uri: &'static str) {
        self.ask_for(Cmd::OpenUri(uri));
        self.say(toasts::system_page());
    }

    fn ask_to_clean(&mut self) {
        if self.scan.running() {
            self.say(toasts::WAIT);
            return;
        }
        let chosen = self.cleanup.chosen();
        if chosen.is_empty() {
            self.warn(toasts::NOTHING_TICKED);
        } else {
            let dialog = Cleaning::ask(&chosen);
            self.open(Kind::Cleaning(dialog));
        }
    }

    pub(super) fn ask_to_purge(&mut self) {
        match Cleaning::purge(self.journal.waiting(), &self.cleanup) {
            Some(dialog) => self.open(Kind::Cleaning(dialog)),
            None => self.say(toasts::BIN_EMPTY),
        }
    }

    pub(super) fn reveal_finding(&mut self) {
        let Some(entry) = self.cleanup.at_cursor() else { return };
        match entry.finding.reveal.clone() {
            Some(folder) => {
                self.ask_for(Cmd::Reveal(folder));
                self.say(toasts::OPENING_FOLDER);
            }
            None => self.say(toasts::NO_FOLDER),
        }
    }

    /// Left folds, right unfolds. In a narrow window right shows the details
    /// of a row.
    pub(super) fn cleanup_side(&mut self, way: i32, narrow: bool) {
        let group = self.cleanup.group();
        match self.cleanup.cursor {
            Cursor::More(group) if way > 0 => self.cleanup.open(group),
            Cursor::Row(_) if way > 0 => self.details = narrow,
            Cursor::Head(group) if way > 0 && narrow && !self.cleanup.is_folded(group) => self.details = true,
            _ => self.cleanup.fold(group, way < 0),
        }
    }
}
