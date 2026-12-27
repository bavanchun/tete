//! Installers in Downloads whose program is already installed.

use std::path::PathBuf;

use tete_core::{Area, Group, Guard, Phrase};

use super::user_files::UserFile;
use super::{age_of, all};
use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::references::within;
use crate::when::Age;
use crate::{pool, product, versions, words};

const MIN_DAYS: u32 = 14;

pub fn run(scan: &Scan) {
    let (old, recent): (Vec<_>, Vec<_>) = installed(scan)
        .into_iter()
        .map(UserFile::item)
        .partition(|item| Age::of(item.tree.newest(), scan.now, MIN_DAYS).enough());
    report("win.installer.download", scan, old);
    report("win.installer.recent", scan, recent);
}

/// Installers that would only install what is there already. An `.exe` may
/// just as well be the program itself, so this is never more than a hint.
pub fn installed<'a>(scan: &'a Scan) -> Vec<&'a UserFile> {
    let (Some(downloads), Some(apps)) = (&scan.folders.downloads, scan.installed()) else {
        return Vec::new();
    };
    let files: Vec<&UserFile> = scan
        .user_files()
        .iter()
        .filter(|file| file.has_extension(&["exe", "msi"]) && within(&file.path, downloads))
        .collect();
    let covered = pool::each(scan.stop, &files, &|file: &&UserFile| {
        product::of_file(scan, &file.path)
            .is_some_and(|product| versions::covered_by(&product, apps).is_some())
    });
    files
        .into_iter()
        .zip(covered)
        .filter_map(|(file, covered)| (covered == Some(true)).then_some(file))
        .collect()
}

fn report(rule: &'static str, scan: &Scan, mut items: Vec<Item>) {
    let mut unreferenced = Vec::new();
    // An app that repairs itself from here is no reason to stop asking about
    // the other files.
    items.retain(|item| {
        let loose = scan.unreferenced(&item.path, &item.root);
        if loose != Some(false) {
            unreferenced.push(loose);
        }
        loose != Some(false)
    });
    let age = age_of(scan, &items, MIN_DAYS);
    let folder: Option<PathBuf> = scan.folders.downloads.clone();
    let mut case = Case::new(
        rule,
        Area::Downloads,
        Group::Review,
        Text {
            name: Phrase::new("Bộ cài trong Downloads", "Installers in Downloads"),
            about: Phrase::new(
                "File .exe và .msi của phần mềm đang có trên máy.",
                ".exe and .msi files of apps that are already on this PC.",
            ),
            reason: Phrase::new("phần mềm đã cài rồi", "already installed"),
            outcome: Phrase::new("Phần mềm đã cài vẫn chạy.", "The installed apps still run."),
        },
    )
    .plus(Phrase::new("Đã cài đúng bản này hoặc mới hơn", "The same or a newer version is installed"))
    .prove(all(unreferenced), words::nothing_points_here(), words::something_points_here())
    .minus(Phrase::new("Muốn cài lại phải tải lại", "Reinstalling means downloading again"))
    .wait_while(!age.enough(), words::waiting(age), words::then_your_call(MIN_DAYS))
    .guard(Guard { min_age_days: MIN_DAYS, no_installer: true, unreferenced: true, ..Guard::default() });
    if let Some(folder) = &folder {
        case = case.reveal(folder);
    }
    case.close(scan, items);
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::product::program;
    use crate::testing::{MB, Pc};

    fn downloaded(version: &str, age: i64) -> Pc {
        let mut pc = Pc::new();
        let setup = program("Trình vẽ Setup", version, 3 * MB as usize);
        pc.data("home/Downloads/Bộ cài/trinh-ve.exe", &setup, age);
        pc.file("home/Downloads/khong-ro.exe", 5 * MB, age);
        pc.install("Trình vẽ (64-bit)", "2.5", None);
        pc
    }

    #[test]
    fn an_installer_of_something_installed_is_offered() {
        let found = downloaded("2.4.9", 15).scan(Area::Downloads);
        let finding = found.rule("win.installer.download");
        assert_eq!(finding.group, Group::Review);
        assert_eq!(finding.bytes, 3 * MB);
        assert!(finding.guard.unreferenced);
    }

    #[test]
    fn a_newer_installer_may_still_be_waiting() {
        let found = downloaded("2.6", 15).scan(Area::Downloads);
        assert!(found.none("win.installer.download"));
    }

    #[test]
    fn a_fresh_download_waits_two_weeks() {
        let found = downloaded("2.5", 13).scan(Area::Downloads);
        assert!(found.none("win.installer.download"));
        assert_eq!(found.rule("win.installer.recent").group, Group::Hold);
    }

    #[test]
    fn an_installer_that_something_points_at_is_left_out() {
        let mut pc = downloaded("2.5", 15);
        let other = program("Trình vẽ Setup", "2.4", 2 * MB as usize);
        pc.data("home/Downloads/khác/trinh-ve.exe", &other, 15);
        pc.point_at("home/Downloads/Bộ cài");
        let finding = pc.scan(Area::Downloads).rule("win.installer.download");
        assert_eq!((finding.targets.len(), finding.bytes), (1, 2 * MB));
        assert!(finding.targets[0].path.ends_with("khác/trinh-ve.exe"));
        assert!(finding.guard.unreferenced);

        pc.point_at("home/Downloads/khác/trinh-ve.exe");
        assert!(pc.scan(Area::Downloads).none("win.installer.download"));
    }

    #[test]
    fn not_knowing_what_points_here_keeps_the_question_open() {
        let mut pc = downloaded("2.5", 15);
        pc.host.references = None;
        let finding = pc.scan(Area::Downloads).rule("win.installer.download");
        assert!(finding.guard.unreferenced);
        assert!(finding.evidence.iter().any(|e| !e.supports && e.text.en.starts_with("Could not check")));
    }

    #[test]
    fn without_the_list_of_apps_nothing_is_said() {
        let mut pc = downloaded("2.5", 15);
        pc.host.installed = None;
        assert!(pc.scan(Area::Downloads).none("win.installer.download"));
    }

    #[test]
    fn an_installer_in_the_cloud_is_not_opened() {
        let mut pc = downloaded("2.4.9", 15);
        pc.keep_in_the_cloud("home/Downloads/Bộ cài/trinh-ve.exe");
        assert!(pc.scan(Area::Downloads).none("win.installer.download"));
    }
}
