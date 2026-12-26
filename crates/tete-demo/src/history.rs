//! The journal: every change is written down, and most can be taken back. Each
//! answer is what the interface hears afterwards.

use chrono::Local;
use tete_app::Msg;
use tete_core::host::TrashRef;
use tete_core::journal::Moved;
use tete_core::{Record, RecordKind, RecordState, Switch};

use crate::data::replies;
use crate::world::World;

impl World {
    /// The whole journal, newest first.
    pub fn journal(&self) -> Msg {
        Msg::Journal(self.records.iter().rev().cloned().collect())
    }

    /// Writes down what went to the Recycle Bin together. `None` if nothing did.
    pub fn log_recycled(&mut self, ids: &[String]) -> Option<u64> {
        let findings = self.cases.iter().map(|case| &case.finding);
        let taken: Vec<_> = findings.filter(|finding| ids.contains(&finding.id)).collect();
        if taken.is_empty() {
            return None;
        }
        let moved = |(n, (id, target)): (usize, (&str, &tete_core::Target))| Moved {
            finding: id.to_owned(),
            original: target.path.clone(),
            item: TrashRef(format!("demo:{id}:{n}")),
            identity: target.identity,
            bytes: target.bytes,
        };
        let targets =
            taken.iter().flat_map(|finding| finding.targets.iter().map(|t| (finding.id.as_str(), t)));
        let kind = RecordKind::Recycled {
            items: taken.len() as u32,
            bytes: taken.iter().map(|finding| finding.bytes).sum(),
            moved: targets.enumerate().map(moved).collect(),
        };
        Some(self.log(kind, RecordState::Open))
    }

    pub fn log_pin(&mut self, name: String, pinned: bool) -> Vec<Msg> {
        self.log(RecordKind::Pinned { name, pinned }, RecordState::Open);
        vec![self.journal()]
    }

    pub fn set_startup(&mut self, id: &str, enabled: bool) -> Vec<Msg> {
        let Some(entry) = self.startup.iter_mut().find(|entry| entry.id == id) else {
            return vec![Msg::Failed(replies::NOT_THERE)];
        };
        if entry.switch == Switch::Settings {
            return vec![Msg::Failed(replies::WHOLE_PC)];
        }
        if entry.enabled == enabled {
            return vec![self.startup_list()];
        }
        entry.enabled = enabled;
        let name = entry.name.clone();
        self.log(RecordKind::Startup { id: id.to_owned(), name, enabled }, RecordState::Open);
        vec![self.startup_list(), self.journal()]
    }

    pub fn undo(&mut self, record: u64) -> Vec<Msg> {
        let Some(entry) = self.records.iter_mut().find(|r| r.id == record && r.state == RecordState::Open)
        else {
            return vec![Msg::Failed(replies::NOT_UNDOABLE)];
        };
        entry.state = RecordState::Undone;
        let kind = entry.kind.clone();
        let mut messages = Vec::new();
        let restored = match kind {
            RecordKind::Recycled { items, moved, .. } => {
                moved.iter().for_each(|m| {
                    self.removed.remove(&m.finding);
                });
                items
            }
            RecordKind::Startup { id, enabled, .. } => {
                if let Some(app) = self.startup.iter_mut().find(|app| app.id == id) {
                    app.enabled = !enabled;
                }
                messages.push(self.startup_list());
                1
            }
            // The pins themselves are one of the interface's settings.
            RecordKind::Pinned { .. } | RecordKind::Purged { .. } => 1,
        };
        messages.extend([Msg::Undone { record, restored, lost: 0 }, self.journal()]);
        messages
    }

    /// Deletes what one record put in the Recycle Bin, which frees the space.
    pub fn purge(&mut self, record: u64) -> Vec<Msg> {
        let open = |r: &&mut Record| r.id == record && r.state == RecordState::Open;
        let Some(entry) = self.records.iter_mut().find(open) else {
            return vec![Msg::Failed(replies::NOT_IN_BIN)];
        };
        let RecordKind::Recycled { items, bytes, moved } = entry.kind.clone() else {
            return vec![Msg::Failed(replies::NOT_IN_BIN)];
        };
        entry.state = RecordState::Final;
        moved.iter().for_each(|m| self.free_up(&m.original, m.bytes));
        self.log(RecordKind::Purged { items, bytes }, RecordState::Final);
        vec![Msg::Purged { record, bytes, failed: 0 }, self.journal()]
    }

    fn log(&mut self, kind: RecordKind, state: RecordState) -> u64 {
        let id = self.records.last().map_or(1, |last| last.id + 1);
        self.records.push(Record { id, at: Local::now(), kind, state });
        id
    }
}
