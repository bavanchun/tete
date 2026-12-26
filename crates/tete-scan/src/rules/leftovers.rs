//! Settings of apps that are gone.
//!
//! The only trail followed here: Windows saw a program start, the folder it
//! was installed in no longer exists, and nothing installed carries its name.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use tete_core::host::InstalledApp;
use tete_core::{Area, Group, Guard, Phrase};

use super::{all, items};
use crate::case::{Case, Text};
use crate::context::Scan;
use crate::references::within;
use crate::when::Age;
use crate::words;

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
    let (Some(installed), Some(gone)) = (scan.installed(), gone(scan)) else {
        return;
    };
    let mut found = Vec::new();
    for root in data_folders(scan) {
        let folders =
            gone.values().filter(|name| !still_known(name, installed)).map(|name| root.join(name)).collect();
        found.extend(
            items(scan, &root, folders)
                .into_iter()
                .filter(|item| Age::of(item.tree.newest(), scan.now, MIN_DAYS).enough())
                .filter(|item| scan.quiet(&item.path) == Some(true))
                .filter(|item| scan.unreferenced(&item.path, &root) == Some(true)),
        );
    }
    let no_documents = all(found.iter().map(|item| Some(!item.tree.personal)));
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
    .prove(
        no_documents,
        Phrase::new("Không thấy tài liệu nào bên trong", "No documents seen inside"),
        Phrase::new("Có tài liệu bên trong, có thể là của bạn", "Documents inside may be yours"),
    )
    .minus(Phrase::new("Cài lại thì không còn thiết lập cũ", "Old settings are gone if you reinstall"))
    .guard(Guard { min_age_days: MIN_DAYS, no_installer: true, unreferenced: true, ..Guard::default() })
    .close(scan, found);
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
                && is_missing(&folder)
                && plain.chars().count() >= SHORTEST_NAME
                && !SHARED.contains(&plain.as_str())
            {
                names.insert(plain, name.to_string_lossy().into_owned());
            }
        }
    }
    Some(names)
}

/// Really gone, not merely out of reach.
fn is_missing(folder: &Path) -> bool {
    fs::symlink_metadata(folder).is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

fn plain(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Does anything installed, hidden entries included, sound like this?
fn still_known(name: &str, installed: &[InstalledApp]) -> bool {
    let name = plain(name);
    let similar = |other: &str| {
        let other = plain(other);
        other.contains(&name) || (other.chars().count() >= SHORTEST_NAME && name.contains(&other))
    };
    installed.iter().any(|app| {
        similar(&app.name)
            || similar(&app.publisher)
            || app
                .location
                .as_deref()
                .is_some_and(|location| location.iter().any(|part| similar(&part.to_string_lossy())))
    })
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
    fn a_folder_with_a_sign_in_is_only_reported() {
        let pc = removed("Trình Vẽ");
        pc.file("Roaming/Trình Vẽ/Local Storage/x", MB, 60);
        let found = pc.scan(Area::Leftovers).rule(RULE);
        assert!(!found.selectable());
    }
}
