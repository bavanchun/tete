//! Why a finding is where it is.

use tete_core::{Action, Group};
use tete_ui::{Rect, color};

use crate::state::State;
use crate::state::cleanup::Entry;
use crate::widgets::Ui;
use crate::widgets::panel::Panel;
use crate::words::{cleanup as words, files, items};

pub fn draw(ui: &mut Ui, state: &State, area: Rect) {
    let mut panel = Panel::new(ui, area);
    match state.cleanup.at_cursor() {
        Some(entry) => finding(ui, &mut panel, entry),
        None => group(ui, &mut panel, state, state.cleanup.group()),
    }
}

fn group(ui: &mut Ui, panel: &mut Panel, state: &State, group: Group) {
    let l = ui.lang;
    let about = words::group(group);
    panel.title(ui, about.name.get(l));
    let count = state.cleanup.live(group).count() as u64;
    let line = match count {
        0 => items(l, 0),
        _ => format!("{}, {}", items(l, count), l.size(state.cleanup.bytes(group))),
    };
    panel.say(ui, &line, color::MOON);
    panel.skip();
    let reasons: Vec<(bool, &str)> = about.reasons.iter().map(|(good, text)| (*good, text.get(l))).collect();
    let closing = about.closing.get(l);
    let below = 1 + panel.rows(closing);
    panel.reasons(ui, &about.heading, &reasons, below, |n| words::more_reasons(l, n));
    panel.say(ui, closing, color::MUTED);
}

fn finding(ui: &mut Ui, panel: &mut Panel, entry: &Entry) {
    let l = ui.lang;
    let finding = &entry.finding;
    panel.title(ui, finding.name.get(l));
    let is_app = finding.group == Group::Unused && matches!(finding.action, Action::OpenUri(_));
    let kind = match finding.files {
        0 if is_app => words::APP.get(l).to_owned(),
        0 => String::new(),
        count => files(l, count),
    };
    panel.facts(ui, &l.size(finding.bytes), &kind);
    panel.skip();
    panel.section(ui, &words::WHAT, finding.about.get(l), color::INK);
    let reasons: Vec<(bool, &str)> = finding.evidence.iter().map(|e| (e.supports, e.text.get(l))).collect();
    let outcome = finding.outcome.get(l);
    // An empty row, the label and the text.
    let below = 2 + panel.rows(outcome);
    panel.reasons(ui, &words::why(finding.group), &reasons, below, |n| words::more_reasons(l, n));
    let after = match finding.group {
        Group::Hold => words::NEXT,
        _ if is_app => words::IF_UNINSTALLED,
        _ => words::IF_CLEARED,
    };
    panel.section(ui, &after, outcome, color::INK);
    let parts: Vec<(&str, String)> =
        finding.largest.iter().map(|part| (part.name.as_str(), l.size(part.bytes))).collect();
    panel.table(ui, &words::LARGEST, &parts);
}
