//! Settings of apps that are gone.
//!
//! The only trail followed here: Windows saw a program start, the folder it
//! was installed in no longer exists, and nothing that is installed, comes from
//! the Microsoft Store or starts from another place carries its name.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tete_core::host::InstalledApp;
use tete_core::{Action, Area, Group, Guard, Phrase};

use super::items;
use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::references::within;
use crate::when::Age;
use crate::{walk, words};

const MIN_DAYS: u32 = 30;
const SHORTEST_NAME: usize = 4;

/// Makers with several products, and folder names that say nothing.
const SHARED: [&str; 40] = [
    "microsoft",
    "google",
    "adobe",
    "autodesk",
    "nvidia",
    "nvidiacorporation",
    "amd",
    "intel",
    "mozilla",
    "apple",
    "oracle",
    "java",
    "jetbrains",
    "valve",
    "epicgames",
    "ubisoft",
    "electronicarts",
    "eagames",
    "rockstargames",
    "riotgames",
    "blizzard",
    "lenovo",
    "asus",
    "acer",
    "dell",
    "logitech",
    "razer",
    "corsair",
    "realtek",
    "dolby",
    "samsung",
    "sony",
    "commonfiles",
    "windowsapps",
    "programs",
    "tools",
    "application",
    "package",
    "temp",
    "cache",
];

pub fn run(scan: &Scan) {
    let (Some(installed), Some(packages), Some(gone)) = (scan.installed(), store_packages(scan), gone(scan))
    else {
        return;
    };
    let names: Vec<&String> = gone
        .values()
        .filter(|name| !still_known(name, installed, &packages) && !still_started(scan, name))
        .collect();
    let mut found = Vec::new();
    for root in data_folders(scan) {
        let folders = names.iter().map(|name| root.join(name)).collect();
        found.extend(
            items(scan, &root, folders)
                .into_iter()
                .filter(|item| Age::of(item.tree.newest(), scan.now, MIN_DAYS).enough())
                .filter(|item| is_quiet(scan, item))
                .filter(|item| scan.unreferenced(&item.path, &root) == Some(true)),
        );
    }
    let (personal, settings): (Vec<_>, Vec<_>) = found.into_iter().partition(|item| item.tree.personal);
    report_settings(scan, settings);
    report_personal(scan, personal);
}

fn is_quiet(scan: &Scan, item: &Item) -> bool {
    let files: Option<Vec<PathBuf>> = item
        .tree
        .whole()
        .then(|| item.tree.entries.iter().map(|entry| item.path.join(&entry.path)).collect());
    scan.quiet(&item.path, files.as_deref()) == Some(true)
}

fn report_settings(scan: &Scan, found: Vec<Item>) {
    Case::new(
        "win.leftover",
        Area::Leftovers,
        Group::Review,
        Text {
            name: Phrase::new("Thư mục của ứng dụng đã gỡ", "Folders of uninstalled apps"),
            about: Phrase::new(
                "Thiết lập cũ của ứng dụng bạn đã gỡ.",
                "Old settings from apps you have uninstalled.",
            ),
            reason: Phrase::new("không còn trong máy", "no longer on this PC"),
            outcome: Phrase::new("Không ảnh hưởng ứng dụng khác.", "Other apps are not affected."),
        },
    )
    .plus(Phrase::new("Ứng dụng không còn trong danh sách cài", "No longer on the installed apps list"))
    .plus(words::untouched(MIN_DAYS))
    .plus(Phrase::new("Không thấy tài liệu nào bên trong", "No documents seen inside"))
    .minus(Phrase::new("Cài lại thì không còn thiết lập cũ", "Old settings are gone if you reinstall"))
    .guard(Guard { min_age_days: MIN_DAYS, no_installer: true, unreferenced: true, ..Guard::default() })
    .close(scan, found);
}

/// The program is gone, but what lies in its folder may still be somebody's
/// work. It is shown so that the user can look, and never offered.
fn report_personal(scan: &Scan, mut found: Vec<Item>) {
    found.sort_by_key(|item| std::cmp::Reverse(item.tree.bytes));
    let folder = found.first().map(|item| item.path.clone());
    let mut case = Case::new(
        "win.leftover.personal",
        Area::Leftovers,
        Group::Review,
        Text {
            name: Phrase::new("Tài liệu của ứng dụng đã gỡ", "Documents of uninstalled apps"),
            about: Phrase::new(
                "Thư mục ứng dụng đã gỡ để lại, bên trong có tài liệu, ảnh hoặc file nén.",
                "Folders left by uninstalled apps, with documents, pictures or archives inside.",
            ),
            reason: Phrase::new("có thể là của bạn", "may be yours"),
            outcome: Phrase::new(
                "Tê Tê không dọn mục này. Mở thư mục ra xem rồi tự quyết định.",
                "Tê Tê does not clear this. Open the folder, have a look and decide for yourself.",
            ),
        },
    )
    .minus(Phrase::new("Có tài liệu bên trong, có thể là của bạn", "Documents inside may be yours"))
    .action(Action::Report);
    if let Some(folder) = &folder {
        case = case.reveal(folder);
    }
    case.close(scan, found);
}

fn data_folders(scan: &Scan) -> Vec<PathBuf> {
    let folders = &scan.folders;
    [&folders.local_data, &folders.roaming_data].into_iter().flatten().cloned().collect()
}

/// Folder names of programs that were started once and are gone now, by their
/// plain spelling.
fn gone(scan: &Scan) -> Option<BTreeMap<String, String>> {
    let mut roots = scan.folders.programs.clone();
    roots.extend(scan.folders.local_data.as_ref().map(|local| local.join("Programs")));
    roots.retain(|root| root.is_dir());
    let mut names = BTreeMap::new();
    for launch in scan.launches()? {
        for root in roots.iter().filter(|root| within(&launch.path, root)) {
            let Some(name) = launch.path.iter().nth(root.iter().count()) else {
                continue;
            };
            let folder = root.join(name);
            let plain = plain(&name.to_string_lossy());
            if launch.path != folder
                && walk::is_missing(&folder)
                && plain.chars().count() >= SHORTEST_NAME
                && !SHARED.contains(&plain.as_str())
            {
                names.insert(plain, name.to_string_lossy().into_owned());
            }
        }
    }
    Some(names)
}

fn plain(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn similar(name: &str, other: &str) -> bool {
    let other = plain(other);
    other.contains(name) || (other.chars().count() >= SHORTEST_NAME && name.contains(&other))
}

/// Apps from the Microsoft Store are not on the list of installed programs, but
/// each has a folder here. `None` if it cannot be read.
fn store_packages(scan: &Scan) -> Option<Vec<String>> {
    let folder = scan.folders.local_data.as_ref()?.join("Packages");
    if walk::is_missing(&folder) {
        return Some(Vec::new());
    }
    let reading = walk::read(scan, &folder).filter(|reading| reading.whole)?;
    Some(reading.entries.iter().map(walk::Entry::text).collect())
}

/// Does anything installed, hidden entries included, sound like this?
fn still_known(name: &str, installed: &[InstalledApp], packages: &[String]) -> bool {
    let name = plain(name);
    let similar = |other: &str| similar(&name, other);
    packages.iter().any(|package| similar(package))
        || installed.iter().any(|app| {
            similar(&app.name)
                || similar(&app.publisher)
                || app
                    .location
                    .as_deref()
                    .is_some_and(|location| location.iter().any(|part| similar(&part.to_string_lossy())))
        })
}

/// Does a program that sounds like this run, or has one been started from a
/// place that still exists? It may have moved, or need no installation. Not
/// knowing what runs counts as yes.
fn still_started(scan: &Scan, name: &str) -> bool {
    let name = plain(name);
    let sounds_like = |program: &Path| {
        program.file_stem().is_some_and(|stem| similar(&name, &stem.to_string_lossy()))
            || program.iter().any(|part| plain(&part.to_string_lossy()).contains(&name))
    };
    let (Some(processes), Some(launches)) = (scan.processes(), scan.launches()) else {
        return true;
    };
    processes.iter().any(|process| sounds_like(process.path.as_deref().unwrap_or(Path::new(&process.name))))
        || launches.iter().any(|launch| sounds_like(&launch.path) && !walk::is_missing(&launch.path))
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::testing::{MB, Pc};

    const RULE: &str = "win.leftover";

    fn removed(name: &str) -> Pc {
        let mut pc = Pc::new();
        pc.folder("Programs");
        pc.launched(&format!("Programs/{name}/bin/app.exe"), 90);
        pc.file(&format!("Roaming/{name}/config.db"), 3 * MB, 60);
        pc
    }

    #[test]
    fn settings_of_a_removed_app_are_offered() {
        let found = removed("Trình Vẽ").scan(Area::Leftovers).rule(RULE);
        assert_eq!(found.group, Group::Review);
        assert_eq!(found.targets.len(), 1);
        assert!(found.targets[0].path.ends_with("Trình Vẽ"));
    }

    #[test]
    fn an_app_that_may_still_be_there_is_left_alone() {
        let mut pc = removed("Trình Vẽ");
        pc.install("Bộ Trình Vẽ 3", "1", None);
        assert!(pc.scan(Area::Leftovers).none(RULE));

        let pc = removed("Trình Vẽ");
        pc.folder("Programs/Trình Vẽ");
        assert!(pc.scan(Area::Leftovers).none(RULE));

        let mut pc = removed("Trình Vẽ");
        pc.host.installed = None;
        assert!(pc.scan(Area::Leftovers).none(RULE));

        let mut pc = removed("Trình Vẽ");
        pc.host.launches = None;
        assert!(pc.scan(Area::Leftovers).none(RULE));
    }

    #[test]
    fn names_of_makers_and_fresh_folders_do_not_count() {
        assert!(removed("Microsoft").scan(Area::Leftovers).none(RULE));
        let pc = removed("Trình Vẽ");
        pc.file("Roaming/Trình Vẽ/log.txt", MB, 3);
        assert!(pc.scan(Area::Leftovers).none(RULE));
    }

    #[test]
    fn a_maker_a_place_or_a_short_name_keeps_the_folder() {
        assert!(removed("Vẽ3").scan(Area::Leftovers).none(RULE));

        let mut pc = removed("Trình Vẽ");
        pc.install("Khác", "1", Some("Other/Trình Vẽ/bin"));
        assert!(pc.scan(Area::Leftovers).none(RULE));

        let mut pc = removed("Trình Vẽ");
        pc.install("Khác", "1", None);
        assert!(pc.scan(Area::Leftovers).rule(RULE).selectable());
        pc.host.installed.as_mut().unwrap()[0].publisher = "Trình Vẽ JSC".into();
        assert!(pc.scan(Area::Leftovers).none(RULE));
    }

    #[test]
    fn a_folder_that_something_points_at_or_may_point_at_stays() {
        let mut pc = removed("Trình Vẽ");
        pc.host.references = None;
        assert!(pc.scan(Area::Leftovers).none(RULE));

        let mut pc = removed("Trình Vẽ");
        pc.point_at("Roaming/Khác/config.db");
        let found = pc.scan(Area::Leftovers).rule(RULE);
        assert!(found.guard.unreferenced && found.guard.no_installer);
        assert_eq!(found.guard.min_age_days, 30);
        pc.point_at("Roaming/Trình Vẽ/config.db");
        assert!(pc.scan(Area::Leftovers).none(RULE));
    }

    #[test]
    fn a_folder_with_a_sign_in_is_only_reported() {
        let pc = removed("Trình Vẽ");
        pc.file("Roaming/Trình Vẽ/Local Storage/x", MB, 60);
        let found = pc.scan(Area::Leftovers).rule(RULE);
        assert!(!found.selectable());
    }

    #[test]
    fn an_app_from_the_store_counts_as_installed() {
        let pc = removed("Trình Vẽ");
        pc.folder("Local/Packages/12345Hãng.TrìnhVẽ_abc123");
        assert!(pc.scan(Area::Leftovers).none(RULE));

        let pc = removed("Trình Vẽ");
        pc.folder("Local/Packages/12345Hãng.SổTay_abc123");
        assert_eq!(pc.scan(Area::Leftovers).rule(RULE).targets.len(), 1);
        let _locked = pc.lock("Local/Packages");
        assert!(pc.scan(Area::Leftovers).none(RULE));
    }

    #[test]
    fn an_app_that_starts_from_another_place_is_not_gone() {
        for program in ["Other/Trình Vẽ/app.exe", "Other/Tiện ích/trình-vẽ.exe"] {
            let mut pc = removed("Trình Vẽ");
            pc.launched(program, 40);
            assert_eq!(pc.scan(Area::Leftovers).rule(RULE).targets.len(), 1, "{program} is gone too");
            pc.file(program, 1, 90);
            assert!(pc.scan(Area::Leftovers).none(RULE), "{program}");

            let mut pc = removed("Trình Vẽ");
            pc.run(program);
            assert!(pc.scan(Area::Leftovers).none(RULE), "{program}");
        }
    }

    #[test]
    fn a_program_without_a_known_place_may_run_from_the_folder() {
        let mut pc = removed("Trình Vẽ");
        pc.file("Roaming/Trình Vẽ/bin/Helper.exe", MB, 60);
        pc.run_somewhere("other.exe");
        assert_eq!(pc.scan(Area::Leftovers).rule(RULE).targets.len(), 1);
        pc.run_somewhere("helper.exe");
        assert!(pc.scan(Area::Leftovers).none(RULE));
    }

    #[test]
    fn a_folder_with_documents_is_shown_but_never_offered() {
        let mut pc = removed("Trình Vẽ");
        pc.launched("Programs/Sổ Tay/notes.exe", 90);
        pc.file("Roaming/Sổ Tay/Hợp đồng.docx", 2 * MB, 60);
        let found = pc.scan(Area::Leftovers);
        let offered = found.rule(RULE);
        assert_eq!(offered.targets.len(), 1);
        assert!(offered.targets[0].path.ends_with("Trình Vẽ"));
        let kept = found.rule("win.leftover.personal");
        assert_eq!((kept.group, kept.bytes), (Group::Review, 2 * MB));
        assert!(!kept.selectable());
    }
}
