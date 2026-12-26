//! Keys and buttons while something lies on top of the screen.

use super::Act;
use crate::Cmd;
use crate::state::cleaning::{Doomed, Outcome, Stage};
use crate::state::overlay::{Kind, Question, Then};
use crate::state::{Screen, State};

impl State {
    pub(super) fn act_on_overlay(&mut self, act: Act) {
        match self.overlay.as_ref().map(|o| &o.kind) {
            None => {}
            Some(Kind::Help) => {
                let arrow = matches!(act, Act::Move(_) | Act::Side(_) | Act::Turn(_));
                if !arrow {
                    self.overlay = None;
                }
            }
            Some(Kind::Log) => self.act_on_log(act),
            Some(Kind::Ask(_) | Kind::Cleaning(_)) => self.act_on_dialog(act),
        }
    }

    fn act_on_log(&mut self, act: Act) {
        match act {
            Act::Move(by) => self.journal.step(by),
            Act::Esc | Act::Log => self.overlay = None,
            Act::Undo => {
                if let Some(id) = self.journal.at_cursor().map(|r| r.id) {
                    self.undo(id);
                }
            }
            _ => {}
        }
    }

    fn act_on_dialog(&mut self, act: Act) {
        let Some(overlay) = &mut self.overlay else { return };
        let choices = overlay.choices();
        let key = match act {
            Act::Side(way) | Act::Turn(way) => {
                let last = choices.len().saturating_sub(1);
                overlay.choice = overlay.choice.saturating_add_signed(way as isize).min(last);
                return;
            }
            Act::Enter | Act::Toggle => {
                let choice = overlay.choice;
                return self.choose(choice);
            }
            Act::Esc => return self.leave_dialog(),
            Act::Undo => 'u',
            Act::Purge => 'x',
            _ => return,
        };
        if let Some(choice) = choices.iter().position(|c| c.key == Some(key)) {
            self.choose(choice);
        }
    }

    /// Escape, or a click next to the dialog.
    fn leave_dialog(&mut self) {
        match self.stage() {
            Some(Stage::Running { stopping, .. }) => {
                if !std::mem::replace(stopping, true) {
                    self.ask_for(Cmd::StopClean);
                }
            }
            Some(Stage::Undoing(_) | Stage::Purging { .. }) => {}
            Some(Stage::Sure { back: Some(_), .. }) => self.back_to_result(),
            _ => self.overlay = None,
        }
    }

    /// Presses a button of the open dialog.
    pub(super) fn choose(&mut self, choice: usize) {
        let Some(overlay) = &self.overlay else { return };
        let Some(then) = overlay.choices().get(choice).map(|c| c.then) else { return };
        match then {
            Then::Close => self.overlay = None,
            Then::Clean => self.clean(),
            Then::Undo => self.undo_cleaning(),
            Then::AskPurge => self.ask_again(),
            Then::BackToResult => self.back_to_result(),
            Then::Purge => self.purge(),
            Then::Health => {
                self.overlay = None;
                self.go(Screen::Health);
            }
            Then::Open => self.answer_yes(),
        }
    }

    fn clean(&mut self) {
        let Some(Stage::Ask(findings)) = self.stage().cloned() else { return };
        self.ask_for(Cmd::Clean(findings));
        self.enter_stage(Stage::Running { moved: 0, stopping: false });
    }

    fn undo_cleaning(&mut self) {
        let Some(Stage::Moved(outcome)) = self.stage().cloned() else { return };
        if let Some(record) = outcome.record.filter(|&r| self.journal.start_undo(r)) {
            self.ask_for(Cmd::Undo(record));
            self.enter_stage(Stage::Undoing(outcome));
        }
    }

    fn ask_again(&mut self) {
        let Some(Stage::Moved(outcome)) = self.stage().cloned() else { return };
        let Outcome { moved, bytes, record: Some(record), .. } = &outcome else { return };
        let count = self
            .journal
            .record(*record)
            .map(crate::state::cleaning::count_of)
            .filter(|&n| n > 0)
            .unwrap_or((moved.len() as u64).max(1));
        let doomed = Doomed { records: vec![*record], count, bytes: *bytes };
        self.enter_stage(Stage::Sure { doomed, back: Some(outcome) });
    }

    fn back_to_result(&mut self) {
        if let Some(Stage::Sure { back: Some(outcome), .. }) = self.stage().cloned() {
            self.enter_stage(Stage::Moved(outcome));
        }
    }

    /// The only place that deletes anything for good. It needs the question to
    /// be on the screen.
    fn purge(&mut self) {
        let Some(Stage::Sure { doomed, .. }) = self.stage().cloned() else { return };
        for &record in &doomed.records {
            self.ask_for(Cmd::Purge(record));
        }
        let waiting = doomed.records.clone();
        self.enter_stage(Stage::Purging { doomed, waiting, bytes: 0, failed: 0 });
    }

    fn answer_yes(&mut self) {
        let Some(Kind::Ask(question)) = self.overlay.take().map(|o| o.kind) else { return };
        match question {
            Question::Uninstall { uri, .. } => self.open_page(uri),
            Question::OpenOlder { path, name, .. } => self.open_file(path, &name),
        }
    }
}
