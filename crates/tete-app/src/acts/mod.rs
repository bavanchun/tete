//! What the user can do, whether with a key or with the mouse.

mod cleanup;
mod dialogs;
mod drawings;
mod startup;

use tete_core::{Group, RecordKind};

use crate::Cmd;
use crate::layout::Layout;
use crate::state::cleanup::Cursor;
use crate::state::drawings::Shelf;
use crate::state::health::Issue;
use crate::state::overlay::{Kind, Overlay};
use crate::state::scan::Scan;
use crate::state::{Screen, State};
use crate::words::toasts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Go(Screen),
    /// To the next or the previous screen.
    Turn(i32),
    Move(i32),
    /// Left or right.
    Side(i32),
    Toggle,
    Enter,
    Esc,
    Undo,
    Log,
    Help,
    Language,
    Still,
    Find,
    Recheck,
    TickEasy,
    Purge,
    Reveal,
    Pin,
    Details,
    Quit,
    /// A character for the search field.
    Type(char),
    Erase,
    /// A key that means nothing here.
    Other(char),
}

/// What a click on some part of the screen does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spot {
    Act(Act),
    /// Keeps clicks from falling through a dialog.
    Nothing,
    Issue(usize),
    Line(Cursor),
    Tick(Cursor),
    Fold(Group),
    More(Group),
    App(String),
    Switch(String),
    File(usize),
    Shelf(Shelf),
    Choice(usize),
    Record(usize),
}

impl State {
    pub fn act(&mut self, act: Act) {
        match act {
            Act::Language => {
                self.settings.lang = self.lang().other();
                self.save();
            }
            Act::Quit if self.overlay.is_none() => self.ask_for(Cmd::Quit),
            // Nobody should change things they cannot see.
            _ if !Layout::fits(self.size) => {}
            _ if self.overlay.is_some() => self.act_on_overlay(act),
            _ => self.act_on_screen(act),
        }
    }

    pub fn click(&mut self, spot: Spot, double: bool) {
        match spot {
            Spot::Act(act) => self.act(act),
            Spot::Nothing => {}
            Spot::Issue(row) if row == self.issue => self.act(Act::Enter),
            Spot::Issue(row) => self.issue = row,
            Spot::Line(cursor) => self.cleanup.cursor = cursor,
            Spot::Tick(cursor) => {
                self.cleanup.cursor = cursor;
                self.act(Act::Toggle);
            }
            Spot::Fold(group) => self.cleanup.fold(group, !self.cleanup.is_folded(group)),
            Spot::More(group) => self.cleanup.open(group),
            Spot::App(id) => self.startup.select(&id),
            Spot::Switch(id) => {
                self.startup.select(&id);
                self.act(Act::Toggle);
            }
            Spot::File(row) => {
                self.drawings.select(row);
                if double {
                    self.act(Act::Enter);
                }
            }
            Spot::Shelf(shelf) => self.drawings.show_shelf(shelf),
            Spot::Choice(choice) => {
                if self.overlay.as_ref().is_some_and(|o| o.takes_click(choice, self.now)) {
                    self.choose(choice);
                }
            }
            Spot::Record(row) => self.journal.cursor = row,
        }
    }

    pub fn open(&mut self, kind: Kind) {
        self.overlay = Some(Overlay::new(kind, self.now));
    }

    fn act_on_screen(&mut self, act: Act) {
        match act {
            Act::Go(screen) => self.go(screen),
            Act::Turn(by) => self.go(self.screen.turn(by)),
            Act::Move(by) => self.step(by),
            Act::Side(way) => self.side(way),
            Act::Toggle => self.toggle(),
            Act::Enter => self.enter(),
            Act::Esc => self.back(),
            Act::Undo => self.undo_latest(),
            Act::Log => {
                (self.journal.cursor, self.journal.top) = (0, 0);
                self.open(Kind::Log);
            }
            Act::Help => self.open(Kind::Help),
            Act::Still => self.toggle_still(),
            Act::Find => {
                self.go(Screen::Drawings);
                self.details = false;
                self.drawings.typing = true;
            }
            Act::Recheck => self.recheck(),
            Act::Details => self.details = !self.details && !self.layout().wide(),
            Act::Type(c) => self.drawings.type_char(c),
            Act::Erase => self.drawings.erase(),
            Act::TickEasy if self.screen == Screen::Cleanup => self.tick_easy(),
            Act::Purge if self.screen == Screen::Cleanup => self.ask_to_purge(),
            Act::Reveal if self.screen == Screen::Cleanup => self.reveal_finding(),
            Act::Reveal if self.screen == Screen::Drawings => self.reveal_drawing(),
            Act::Pin if self.screen == Screen::Startup => self.toggle_pin(),
            Act::TickEasy | Act::Purge | Act::Reveal | Act::Pin => {}
            Act::Language | Act::Quit | Act::Other(_) => {}
        }
    }

    pub fn go(&mut self, screen: Screen) {
        if screen != self.screen {
            self.screen = screen;
            self.details = false;
            self.drawings.typing = false;
            self.toast = None;
        }
    }

    fn step(&mut self, by: i32) {
        match self.screen {
            Screen::Health => {
                let last = self.issues().len().saturating_sub(1);
                self.issue = self.issue.saturating_add_signed(by as isize).min(last);
            }
            Screen::Cleanup => self.cleanup.step(by),
            Screen::Startup => self.startup.step(by, &self.settings.pins),
            Screen::Drawings => self.drawings.step(by),
        }
    }

    fn side(&mut self, way: i32) {
        let narrow = !self.layout().wide();
        match self.screen {
            Screen::Health => {}
            _ if narrow && self.details => self.details = way > 0,
            Screen::Drawings => self.drawings.other_shelf(),
            Screen::Cleanup => self.cleanup_side(way, narrow),
            Screen::Startup => self.details = narrow && way > 0,
        }
    }

    fn toggle(&mut self) {
        match self.screen {
            Screen::Cleanup => self.toggle_line(),
            Screen::Startup => self.toggle_startup(),
            // Left and right switch the shelves here.
            Screen::Drawings if !self.drawings.is_empty() => self.act_on_screen(Act::Details),
            Screen::Health | Screen::Drawings => {}
        }
    }

    fn enter(&mut self) {
        match self.screen {
            Screen::Health => self.open_issue(),
            Screen::Cleanup => self.enter_line(),
            Screen::Startup => self.toggle_startup(),
            Screen::Drawings => self.open_drawing(),
        }
    }

    /// One step back: from the details, the search, the scan, the screen.
    fn back(&mut self) {
        if self.details {
            self.details = false;
        } else if self.drawings.typing || (self.screen == Screen::Drawings && !self.drawings.query.is_empty())
        {
            self.drawings.clear_search();
        } else if let (Scan::Running { stopping, .. }, Screen::Health | Screen::Cleanup) =
            (&mut self.scan, self.screen)
        {
            if !std::mem::replace(stopping, true) {
                self.ask_for(Cmd::StopScan);
            }
        } else if self.screen != Screen::Health {
            self.go(Screen::Health);
        } else {
            self.say(toasts::PRESS_Q);
        }
    }

    fn undo_latest(&mut self) {
        match self.journal.newest_open() {
            Some(record) => self.undo(record),
            None => self.say(toasts::NOTHING_TO_UNDO),
        }
    }

    pub fn undo(&mut self, record: u64) {
        // Guessing between namesakes could take the pin off the wrong program.
        if let Some(RecordKind::Pinned { name, pinned }) = self.journal.record(record).map(|r| &r.kind)
            && self.pinned_as_recorded(name, *pinned).len() > 1
        {
            let why = toasts::same_name(name);
            self.warn(why);
            return;
        }
        if self.journal.start_undo(record) {
            self.ask_for(Cmd::Undo(record));
            self.say(toasts::UNDOING);
        }
    }

    fn toggle_still(&mut self) {
        self.settings.still = !self.settings.still;
        self.say(if self.settings.still { toasts::STILL } else { toasts::MOVING });
        self.save();
    }

    fn recheck(&mut self) {
        if self.scan.running() {
            self.say(toasts::ALREADY_CHECKING);
            return;
        }
        self.scan = self.scan.again();
        let from = self.scan.done();
        self.ask_for(Cmd::Scan { from });
        if from > 0 {
            self.say(toasts::GOING_ON);
            return;
        }
        self.cleanup.expect_all();
        self.drawings.restart();
        self.previews.clear();
        self.ask_for(Cmd::LoadStartup);
        self.ask_for(Cmd::FindDrawings);
        self.say(toasts::CHECKING);
    }

    /// Goes to the place where the selected issue can be dealt with.
    fn open_issue(&mut self) {
        // While the PC is being checked, the list is not on the screen.
        if self.scan.running() {
            return;
        }
        let Some(issue) = self.issues().into_iter().nth(self.issue) else { return };
        match issue {
            Issue::Halted(_) => self.recheck(),
            Issue::Junk(_) | Issue::Waiting(_) => self.go_to_group(Group::Junk),
            Issue::Caches(_) => self.go_to_group(Group::Cache),
            Issue::LowDrive { .. } => {
                let worth = |g: Group| self.cleanup.live(g).next().is_some();
                let group = [Group::Review, Group::Cache].into_iter().find(|&g| worth(g));
                self.go_to_group(group.unwrap_or(Group::Junk));
            }
            Issue::Large { id, .. } | Issue::Idle { id, .. } => {
                self.go(Screen::Cleanup);
                self.cleanup.show(&id);
            }
            Issue::PinnedOff { id, .. } => {
                self.go(Screen::Startup);
                self.startup.select(&id);
            }
            Issue::Startup(_) => self.go(Screen::Startup),
        }
    }

    fn go_to_group(&mut self, group: Group) {
        self.go(Screen::Cleanup);
        self.cleanup.fold(group, false);
        self.cleanup.cursor = Cursor::Head(group);
    }
}
