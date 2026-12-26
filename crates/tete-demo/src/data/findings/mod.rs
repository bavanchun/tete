//! What a scan finds, taken from the approved prototype.

mod cache;
mod hold;
mod junk;
mod review;
mod unused;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local};
use tete_core::{Action, Area, Evidence, Finding, Group, Guard, Identity, Part, Phrase, Target};

use super::mib;

/// Some program holds this one open, so it stays where it is.
const HELD_OPEN: &str = "temp";

/// A finding and what happens when someone tries to move it.
#[derive(Debug, Clone)]
pub struct Case {
    pub finding: Finding,
    pub in_use: bool,
}

/// Every finding, in the order a scan meets them.
pub fn all(now: DateTime<Local>) -> Vec<Case> {
    let specs = [junk::specs(), cache::specs(), review::specs(), unused::specs(now), hold::specs()];
    let mut cases: Vec<Case> = specs.into_iter().flatten().map(|spec| spec.case(now.into())).collect();
    cases.sort_by_key(|case| case.finding.area);
    number(&mut cases);
    cases
}

/// Gives every file on the invented disks an identity of its own.
fn number(cases: &mut [Case]) {
    let targets = cases.iter_mut().flat_map(|case| &mut case.finding.targets);
    for (file, target) in (1..).zip(targets) {
        let volume = if target.path.to_string_lossy().starts_with('D') { 2 } else { 1 };
        target.identity = Identity { volume, file };
    }
}

/// What one finding is made of.
struct Spec {
    id: &'static str,
    rule: &'static str,
    area: Area,
    group: Group,
    name: Phrase,
    reason: Phrase,
    about: Phrase,
    evidence: Vec<Evidence>,
    outcome: Phrase,
    mib: u64,
    files: u64,
    /// The large things inside, in MiB.
    largest: &'static [(&'static str, u64)],
    /// Where the rule works, which is also what gets revealed.
    folder: &'static str,
    way: Way,
    /// How long ago anything in it last changed.
    days: u64,
    guard: Guard,
}

/// How a finding can be got rid of.
enum Way {
    /// To the Recycle Bin: what would move, with its MiB and number of files.
    Recycle(&'static [(&'static str, u64, u64)]),
    /// With the system's uninstaller.
    Uninstall,
    /// Not at all.
    Leave,
}

impl Spec {
    fn case(self, now: SystemTime) -> Case {
        let newest = now - Duration::from_secs(self.days * 86_400);
        let (action, targets) = match self.way {
            Way::Recycle(items) => (Action::Recycle, targets(self.folder, items, newest)),
            Way::Uninstall => (Action::OpenUri("ms-settings:appsfeatures"), Vec::new()),
            Way::Leave => (Action::Report, Vec::new()),
        };
        let largest = self.largest.iter();
        let finding = Finding {
            id: self.id.to_owned(),
            rule: self.rule,
            area: self.area,
            group: self.group,
            name: self.name,
            reason: self.reason,
            about: self.about,
            evidence: self.evidence,
            outcome: self.outcome,
            bytes: mib(self.mib),
            files: self.files,
            largest: largest.map(|&(name, n)| Part { name: name.to_owned(), bytes: mib(n) }).collect(),
            targets,
            guard: self.guard,
            action,
            reveal: Some(PathBuf::from(self.folder)),
        };
        Case { in_use: finding.id == HELD_OPEN, finding }
    }
}

fn targets(folder: &str, items: &[(&str, u64, u64)], newest: SystemTime) -> Vec<Target> {
    let target = |&(name, n, files): &(&str, u64, u64)| Target {
        path: PathBuf::from(folder).join(name),
        root: PathBuf::from(folder),
        identity: Identity { volume: 0, file: 0 },
        bytes: mib(n),
        files,
        newest,
        entries: Vec::new(),
        companion: None,
    };
    items.iter().map(target).collect()
}

fn yes(vi: &'static str, en: &'static str) -> Evidence {
    Evidence::yes(Phrase::new(vi, en))
}

fn no(vi: &'static str, en: &'static str) -> Evidence {
    Evidence::no(Phrase::new(vi, en))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn findings() -> Vec<Finding> {
        all(Local::now()).into_iter().map(|case| case.finding).collect()
    }

    #[test]
    fn ids_and_identities_are_unique() {
        let all = findings();
        let ids: HashSet<&str> = all.iter().map(|finding| finding.id.as_str()).collect();
        assert_eq!(ids.len(), all.len());
        let targets: Vec<&Target> = all.iter().flat_map(|finding| &finding.targets).collect();
        let files: HashSet<Identity> = targets.iter().map(|target| target.identity).collect();
        let paths: HashSet<&PathBuf> = targets.iter().map(|target| &target.path).collect();
        assert_eq!((files.len(), paths.len()), (targets.len(), targets.len()));
    }

    #[test]
    fn only_what_can_be_recycled_has_targets() {
        for finding in findings() {
            assert_eq!(finding.selectable(), !finding.targets.is_empty(), "{}", finding.id);
            assert!(finding.group.removable() || finding.action == Action::Report, "{}", finding.id);
            assert!(finding.group != Group::Junk || finding.selectable(), "{}", finding.id);
        }
    }

    #[test]
    fn targets_add_up_to_their_finding() {
        for finding in findings().into_iter().filter(Finding::selectable) {
            let bytes: u64 = finding.targets.iter().map(|target| target.bytes).sum();
            assert_eq!(bytes, finding.bytes, "{}", finding.id);
            if finding.files > 0 {
                let files: u64 = finding.targets.iter().map(|target| target.files).sum();
                assert_eq!(files, finding.files, "{}", finding.id);
            }
            assert!(finding.largest.iter().map(|part| part.bytes).sum::<u64>() <= finding.bytes);
            assert!(finding.targets.iter().all(|target| target.path.starts_with(&target.root)));
        }
    }

    #[test]
    fn groups_weigh_what_the_prototype_says() {
        let weight =
            |group| findings().iter().filter(|f| f.group == group).map(|f| f.bytes).sum::<u64>() / mib(1);
        assert_eq!(Group::ALL.map(weight), [10_640, 3_224, 38_413, 134_410, 7_640]);
    }

    #[test]
    fn reasons_fit_the_list() {
        for finding in findings() {
            for reason in [&finding.reason.vi, &finding.reason.en] {
                assert!(reason.chars().count() <= 24, "{}: {reason}", finding.id);
            }
        }
    }

    #[test]
    fn findings_follow_the_order_of_the_scan() {
        let areas: Vec<Area> = findings().iter().map(|finding| finding.area).collect();
        assert!(areas.is_sorted());
    }
}
