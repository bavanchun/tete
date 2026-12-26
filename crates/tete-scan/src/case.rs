//! Turning evidence into a finding.
//!
//! A case starts in the group its missing evidence deserves and is promoted
//! only when everything that was asked for is there.

use std::path::{Path, PathBuf};

use tete_core::{Action, Area, Companion, Evidence, Finding, Group, Guard, Part, Phrase};

use crate::context::Scan;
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
            let mut kept = Vec::new();
            for item in items.drain(..) {
                if targets.len() == MOST_TARGETS {
                    break;
                }
                let mut target = scan.target(&item.root, &item.path, &item.tree);
                if let Some(target) = &mut target {
                    target.companion = item.companion.clone();
                }
                if let Some(target) = target {
                    targets.push(target);
                    kept.push(item);
                } else if group == Group::Review {
                    kept.push(item);
                }
            }
            items = kept;
            if targets.is_empty() && !items.is_empty() {
                self.action = Action::Report;
                self.evidence.push(Evidence::no(words::protected_inside()));
            } else if targets.len() < items.len() {
                // The numbers have to say what would really be moved.
                items.retain(|item| targets.iter().any(|target| target.path == item.path));
                self.evidence.push(Evidence::no(words::protected_left_out()));
            }
        }

        let bytes: u64 = items.iter().map(|item| item.tree.bytes).sum();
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

fn parts(mut items: Vec<Item>) -> Vec<Part> {
    match items.as_mut_slice() {
        // Without files it is an app, and its name is already in the headline.
        [only] if !only.tree.parts.is_empty() || only.tree.files == 0 => std::mem::take(&mut only.tree.parts),
        _ => {
            largest(items.into_iter().map(|item| Part { name: item.name, bytes: item.tree.bytes }).collect())
        }
    }
}
