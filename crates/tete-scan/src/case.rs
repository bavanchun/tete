//! Turning evidence into a finding.
//!
//! A case starts in the group its missing evidence deserves and is promoted
//! only when everything that was asked for is there.

use std::path::{Path, PathBuf};

use tete_core::{Action, Area, Companion, Evidence, Finding, Group, Guard, Part, Phrase};

use crate::context::{Refusal, Scan};
use crate::walk::{Tree, largest};
use crate::words;

/// Less than this is not worth a line on the screen.
pub const WORTH_SHOWING: u64 = 1 << 20;
/// More would make checking and moving them slow.
pub const MOST_TARGETS: usize = 500;

/// One file or folder that belongs to a case.
pub struct Item {
    pub root: PathBuf,
    pub path: PathBuf,
    pub name: String,
    pub tree: Tree,
    pub companion: Option<Companion>,
}

impl Item {
    pub fn new(root: &Path, path: PathBuf, tree: Tree) -> Self {
        Self { root: root.to_owned(), name: words::file_name(&path), path, tree, companion: None }
    }

    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    pub fn with_companion(mut self, companion: Companion) -> Self {
        self.companion = Some(companion);
        self
    }
}

/// Words that a rule always has to supply.
pub struct Text {
    pub name: Phrase,
    pub about: Phrase,
    pub reason: Phrase,
    pub outcome: Phrase,
}

struct Wait {
    reason: Phrase,
    outcome: Phrase,
}

pub struct Case {
    id: String,
    rule: &'static str,
    area: Area,
    best: Group,
    text: Text,
    evidence: Vec<Evidence>,
    proven: bool,
    wait: Option<Wait>,
    guard: Guard,
    action: Action,
    reveal: Option<PathBuf>,
    /// There is more of the same than was handed over.
    cut_short: bool,
}

impl Case {
    /// `best` is the most removable group this rule may ever reach.
    pub fn new(rule: &'static str, area: Area, best: Group, text: Text) -> Self {
        Self {
            id: rule.to_owned(),
            rule,
            area,
            best,
            text,
            evidence: Vec::new(),
            proven: true,
            wait: None,
            guard: Guard::default(),
            action: Action::Recycle,
            reveal: None,
            cut_short: false,
        }
    }

    /// For rules that report several things of the same kind.
    pub fn about_one(mut self, which: &str) -> Self {
        self.id = format!("{}:{which}", self.rule);
        self
    }

    /// Evidence the rule cannot do without. `None` means nobody could tell,
    /// and is as bad as "no".
    pub fn prove(mut self, holds: Option<bool>, yes: Phrase, no: Phrase) -> Self {
        self.proven &= holds == Some(true);
        self.evidence.push(match holds {
            Some(true) => Evidence::yes(yes),
            Some(false) => Evidence::no(no),
            None => Evidence::no(words::cannot_tell(&yes)),
        });
        self
    }

    /// Something in favour that decides nothing.
    pub fn plus(mut self, text: Phrase) -> Self {
        self.evidence.push(Evidence::yes(text));
        self
    }

    /// Something against that the user should weigh. Rules out junk.
    pub fn minus(mut self, text: Phrase) -> Self {
        self.proven = false;
        self.evidence.push(Evidence::no(text));
        self
    }

    /// A drawback worth knowing that takes nothing away from the proof.
    pub fn caveat(mut self, text: Phrase) -> Self {
        self.evidence.push(Evidence::no(text));
        self
    }

    /// Holds it back while `waiting`. The first reason wins.
    pub fn wait_while(mut self, waiting: bool, reason: Phrase, outcome: Phrase) -> Self {
        if waiting && self.wait.is_none() {
            self.wait = Some(Wait { reason, outcome });
        }
        self
    }

    pub fn guard(mut self, guard: Guard) -> Self {
        self.guard = guard;
        self
    }

    /// Something else than moving files happens on Enter.
    pub fn action(mut self, action: Action) -> Self {
        self.action = action;
        self
    }

    pub fn reveal(mut self, folder: &Path) -> Self {
        self.reveal = Some(folder.to_owned());
        self
    }

    /// For rules that hand over only the largest of many.
    pub fn cut_short(mut self, cut: bool) -> Self {
        self.cut_short |= cut;
        self
    }

    /// Reports the case if there is enough to report.
    pub fn close(self, scan: &Scan, items: Vec<Item>) {
        if let Some(finding) = self.finding(scan, items) {
            scan.found(finding);
        }
    }

    fn finding(mut self, scan: &Scan, mut items: Vec<Item>) -> Option<Finding> {
        let complete = items.iter().all(|item| item.tree.whole());
        let plain = items.iter().all(|item| item.tree.plain());
        if !complete {
            self.evidence.push(Evidence::no(words::partly_unread()));
        }

        let group = if self.wait.is_some() || self.best == Group::Hold {
            Group::Hold
        } else if self.proven && plain {
            self.best
        } else if self.best == Group::Unused {
            // "Not used for long" without proof is a claim about a person.
            return None;
        } else {
            Group::Review
        };

        let mut targets = Vec::new();
        if group.removable() && self.action == Action::Recycle {
            items.sort_by_key(|item| std::cmp::Reverse(item.tree.bytes));
            let mut offered = Vec::new();
            let mut refused = Vec::new();
            let mut reasons = Vec::new();
            for item in items {
                if targets.len() == MOST_TARGETS {
                    self.cut_short = true;
                    break;
                }
                match scan.target(&item.root, &item.path, &item.tree) {
                    Ok(mut target) => {
                        target.companion = item.companion.clone();
                        targets.push(target);
                        offered.push(item);
                    }
                    Err(reason) => {
                        if !reasons.contains(&reason) {
                            reasons.push(reason);
                        }
                        refused.push(item);
                    }
                }
            }
            let nothing_to_offer = targets.is_empty() && group == Group::Review;
            // Neither what stays nor what is still to come says anything
            // against the rest, so both count as support.
            if nothing_to_offer {
                self.action = Action::Report;
                self.evidence.extend(reasons.into_iter().map(|reason| Evidence::no(why_nothing(reason))));
            } else {
                self.evidence.extend(reasons.into_iter().map(|reason| Evidence::yes(what_stays(reason))));
                if self.cut_short {
                    self.evidence.push(Evidence::yes(words::only_the_largest()));
                }
            }
            // The numbers have to say what would really be moved.
            items = if nothing_to_offer { refused } else { offered };
        }

        let bytes = items.iter().fold(0_u64, |sum, item| sum.saturating_add(item.tree.bytes));
        if bytes < WORTH_SHOWING {
            return None;
        }
        let demoted = group == Group::Review && matches!(self.best, Group::Junk | Group::Cache);
        let (reason, outcome) = match self.wait {
            Some(wait) => (wait.reason, wait.outcome),
            None if demoted => (words::not_proven(), self.text.outcome),
            None => (self.text.reason, self.text.outcome),
        };
        Some(Finding {
            id: self.id,
            rule: self.rule,
            area: self.area,
            group,
            name: self.text.name,
            reason,
            about: self.text.about,
            evidence: self.evidence,
            outcome,
            bytes,
            files: items.iter().map(|item| item.tree.files).sum(),
            largest: parts(items),
            targets,
            guard: self.guard,
            action: self.action,
            reveal: self.reveal,
        })
    }
}

fn why_nothing(reason: Refusal) -> Phrase {
    match reason {
        Refusal::Protected => words::protected_inside(),
        Refusal::Detour => words::detour_inside(),
        Refusal::Unknown => words::unknown_inside(),
    }
}

fn what_stays(reason: Refusal) -> Phrase {
    match reason {
        Refusal::Protected => words::protected_left_out(),
        Refusal::Detour => words::detour_left_out(),
        Refusal::Unknown => words::unknown_left_out(),
    }
}

fn parts(mut items: Vec<Item>) -> Vec<Part> {
    match items.as_mut_slice() {
        // Without files it is an app, and its name is already in the headline.
        [only] if !only.tree.parts.is_empty() || only.tree.files == 0 => std::mem::take(&mut only.tree.parts),
        _ => {
            largest(items.into_iter().map(|item| Part { name: item.name, bytes: item.tree.bytes }).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;
    use crate::answers::Answers;
    use crate::testing::{MB, Pc};
    use crate::walk::measure;

    fn word() -> Phrase {
        Phrase::same("x")
    }

    /// The group that such a case ends in when it is about one harmless folder,
    /// and how much of it is offered.
    fn ends_as(best: Group, evidence: fn(Case) -> Case) -> Option<(Group, usize)> {
        let pc = Pc::new();
        pc.file("Local/Vendor/Cache/a", 2 * MB, 9);
        let stop = AtomicBool::new(false);
        let answers = Answers::default();
        let scan = Scan::new(&pc.host, pc.now, &stop, &|_| {}, &answers);
        let path = pc.path("Local/Vendor/Cache");
        let tree = measure(&scan, std::slice::from_ref(&path)).remove(0);
        let item = Item::new(&pc.path("Local"), path, tree);
        let text = Text { name: word(), about: word(), reason: word(), outcome: word() };
        let case = evidence(Case::new("test", Area::Temp, best, text));
        case.finding(&scan, vec![item]).map(|finding| (finding.group, finding.targets.len()))
    }

    #[test]
    fn everything_that_was_asked_for_has_to_be_there() {
        let proven: fn(Case) -> Case = |case| case.prove(Some(true), word(), word());
        for best in [Group::Junk, Group::Cache, Group::Review] {
            assert_eq!(ends_as(best, proven), Some((best, 1)));
        }
        let harmless: fn(Case) -> Case = |case| case.plus(word()).caveat(word());
        assert_eq!(ends_as(Group::Junk, harmless), Some((Group::Junk, 1)));
        let doubts: [fn(Case) -> Case; 4] = [
            |case| case.prove(Some(false), word(), word()),
            |case| case.prove(None, word(), word()),
            |case| case.minus(word()),
            // What is proven afterwards does not make up for it.
            |case| case.prove(None, word(), word()).prove(Some(true), word(), word()),
        ];
        for doubt in doubts {
            assert_eq!(ends_as(Group::Junk, doubt), Some((Group::Review, 1)));
            assert_eq!(ends_as(Group::Cache, doubt), Some((Group::Review, 1)));
            // This one is a claim about a person, so doubt means silence.
            assert_eq!(ends_as(Group::Unused, doubt), None);
        }
        assert_eq!(ends_as(Group::Unused, proven).map(|(group, _)| group), Some(Group::Unused));
    }

    #[test]
    fn a_case_that_is_closed_after_a_stop_says_nothing() {
        let pc = Pc::new();
        let stop = AtomicBool::new(false);
        let answers = Answers::default();
        let reported = AtomicUsize::new(0);
        let count = |_| {
            reported.fetch_add(1, Ordering::Relaxed);
        };
        let scan = Scan::new(&pc.host, pc.now, &stop, &count, &answers);
        let close = || {
            let item = Item::new(&pc.path("Local"), pc.path("Local/a"), Tree::known(2 * MB));
            let text = Text { name: word(), about: word(), reason: word(), outcome: word() };
            Case::new("test", Area::Temp, Group::Hold, text).close(&scan, vec![item]);
            reported.load(Ordering::Relaxed)
        };
        assert_eq!(close(), 1);
        stop.store(true, Ordering::Relaxed);
        assert_eq!(close(), 1);
    }

    #[test]
    fn what_has_to_wait_or_is_only_reported_is_not_offered() {
        let waits: fn(Case) -> Case = |case| case.wait_while(true, word(), word());
        for best in [Group::Junk, Group::Cache, Group::Review] {
            assert_eq!(ends_as(best, waits), Some((Group::Hold, 0)));
        }
        assert_eq!(
            ends_as(Group::Junk, |case| case.wait_while(false, word(), word())),
            Some((Group::Junk, 1))
        );
        assert_eq!(ends_as(Group::Hold, |case| case), Some((Group::Hold, 0)));
        assert_eq!(ends_as(Group::Review, |case| case.action(Action::Report)), Some((Group::Review, 0)));
    }
}
