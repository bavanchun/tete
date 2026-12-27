//! What happens when something became known.

use tete_core::{Phrase, RecordKind};

use super::State;
use super::cleaning::{Outcome, Stage};
use super::overlay::{Kind, Overlay};
use crate::words::toasts;
use crate::{Cmd, Msg};

impl State {
    pub fn hear(&mut self, msg: Msg) {
        match msg {
            Msg::Machine(machine) => self.pc.machine = Some(machine),
            Msg::Vitals(vitals) => self.pc.sample(vitals, self.now),
            Msg::ScanEntered(area) => {
                if self.scan.area() != area {
                    self.cleanup.leave(self.scan.area());
                }
                self.scan.enter(area);
                self.cleanup.enter(area);
            }
            Msg::Found(finding) => self.cleanup.found(*finding),
            Msg::ScanFinished { at, areas_done, skipped, stopped } => {
                self.scan.finish(at, areas_done, skipped, stopped);
                if !stopped {
                    self.cleanup.complete();
                }
            }
            Msg::Journal(records) => self.journal.hear(records),
            Msg::CleanProgress(bytes) => {
                if let Some(Stage::Running { moved, .. }) = self.stage() {
                    *moved = bytes.max(*moved);
                }
            }
            Msg::CleanFinished { moved, kept, bytes, record } => {
                self.cleaned(Outcome { moved, kept, bytes, record });
            }
            Msg::Undone { record, restored, lost } => self.undone(record, restored, lost),
            Msg::Purged { record, bytes, failed } => self.purged(record, bytes, failed),
            Msg::Startup(apps) => self.startup.hear(apps),
            Msg::Drawings(files) => self.drawings.hear(files),
            Msg::DrawingsFinished => self.drawings.finish(),
            Msg::Preview { path, sketch } => self.previews.hear(path, sketch, self.now),
            Msg::Failed(why) => self.failed(why),
        }
    }

    /// The stage of the cleaning dialog, if it is open.
    pub fn stage(&mut self) -> Option<&mut Stage> {
        match &mut self.overlay {
            Some(Overlay { kind: Kind::Cleaning(cleaning), .. }) => Some(&mut cleaning.stage),
            _ => None,
        }
    }

    /// Goes on to the next stage, with the safe button selected.
    pub fn enter_stage(&mut self, next: Stage) {
        if let Some(stage) = self.stage() {
            *stage = next;
        }
        if let Some(overlay) = &mut self.overlay {
            overlay.turn_page();
        }
    }

    fn cleaned(&mut self, outcome: Outcome) {
        if let Some(record) = outcome.record {
            let mut ids = outcome.moved.clone();
            if let Some(RecordKind::Recycled { moved, .. }) = self.journal.record(record).map(|r| &r.kind) {
                for part in moved {
                    if !ids.contains(&part.finding) {
                        ids.push(part.finding.clone());
                    }
                }
            } else if ids.is_empty() && outcome.kept.len() == 1 {
                ids.push(outcome.kept[0].0.clone());
            }
            self.cleanup.recycled(&ids, record);
        }
        let nothing = outcome.moved.is_empty() && outcome.record.is_none() && outcome.kept.is_empty();
        match self.stage() {
            Some(Stage::Running { .. }) if nothing => {
                self.overlay = None;
                self.say(toasts::NOTHING_MOVED);
            }
            Some(Stage::Running { .. }) => self.enter_stage(Stage::Moved(outcome)),
            _ => self.say_undoable(toasts::moved(outcome.moved.len(), outcome.bytes)),
        }
    }

    fn undone(&mut self, id: u64, restored: u32, lost: u32) {
        if matches!(self.stage(), Some(Stage::Undoing(outcome)) if outcome.record == Some(id)) {
            self.overlay = None;
        }
        let kind = self.journal.record(id).map(|r| r.kind.clone());
        self.journal.undone(id);
        match kind {
            Some(RecordKind::Startup { id, name, enabled }) => {
                self.startup.set(&id, !enabled);
                self.say(toasts::startup_undone(&name));
            }
            Some(RecordKind::Pinned { name, pinned }) => {
                if let [id] = &self.pinned_as_recorded(&name, pinned)[..] {
                    self.set_pin(&id.clone(), !pinned);
                }
                self.say(toasts::pin_undone(&name, !pinned));
            }
            kind => {
                if restored > 0 {
                    let moved = match kind {
                        Some(RecordKind::Recycled { moved, .. }) => moved,
                        _ => Vec::new(),
                    };
                    self.cleanup.restored(id, moved.into_iter().map(|part| part.finding));
                }
                self.say(toasts::restored(restored, lost));
            }
        }
    }

    /// The entries a pin record can still mean: those of that name which are
    /// pinned or not as the record left them. A record keeps only the name, and
    /// two programs may share one.
    pub fn pinned_as_recorded(&self, name: &str, pinned: bool) -> Vec<String> {
        let named = self.startup.apps().iter().filter(|a| a.name == name);
        named.filter(|a| self.is_pinned(&a.id) == pinned).map(|a| a.id.clone()).collect()
    }

    pub fn set_pin(&mut self, id: &str, pinned: bool) {
        let Some(app) = self.startup.app(id).map(|a| a.id.clone()) else { return };
        self.settings.pins.retain(|p| *p != app);
        if pinned {
            self.settings.pins.push(app.clone());
        }
        // The entry moves to the other part of the list and the cursor follows.
        self.startup.select(&app);
        self.startup.moved = Some((app, self.now));
        self.save();
    }

    fn purged(&mut self, record: u64, freed: u64, not_freed: u32) {
        if not_freed == 0 {
            self.cleanup.purged(record);
        }
        let Some(Stage::Purging { waiting, bytes, failed, .. }) = self.stage() else {
            self.say(toasts::purged(freed));
            return;
        };
        waiting.retain(|&r| r != record);
        *bytes += freed;
        *failed += not_freed;
        if waiting.is_empty() {
            let end = Stage::Purged { bytes: *bytes, failed: *failed };
            self.enter_stage(end);
        }
    }

    /// Whatever was under way did not happen, so the screen goes back to what
    /// is true.
    fn failed(&mut self, why: Phrase) {
        self.journal.release();
        if self.startup.take_back() {
            self.ask_for(Cmd::LoadStartup);
        }
        match self.stage().cloned() {
            Some(Stage::Running { .. }) => self.overlay = None,
            Some(Stage::Purging { waiting, .. }) if waiting.len() <= 1 => self.overlay = None,
            Some(Stage::Purging { .. }) => {}
            Some(Stage::Undoing(outcome)) => self.enter_stage(Stage::Moved(outcome)),
            _ => {}
        }
        self.complain(why);
    }
}
