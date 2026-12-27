//! Installers that self-updating apps keep in `<app>-updater`.
//!
//! The specification allows a cache here, but only while the app is closed.
//! Which program that is differs per app and cannot be written into a `Guard`,
//! so the user decides.

use std::path::Path;

use tete_core::{Area, Group, Guard, Phrase};

use super::{age_of, items};
use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::when::Age;
use crate::{product, versions, walk, words};

const SUFFIX: &str = "-updater";
const MIN_DAYS: u32 = 7;

pub fn run(scan: &Scan) {
    let Some(local) = scan.folders.local_data.clone() else {
        return;
    };
    let folders = walk::children(scan, &local, |entry| {
        entry.is_folder() && entry.text().to_lowercase().ends_with(SUFFIX)
    });
    for item in items(scan, &local, folders) {
        report(scan, &local, item);
    }
}

fn report(scan: &Scan, local: &Path, item: Item) {
    let Some(package) = product::of_file(scan, &item.path.join("installer.exe")) else {
        return;
    };
    let installed = scan.installed().map(|installed| versions::covered_by(&package, installed).is_some());
    let app = package.name;
    let folder = item.path.clone();
    let items = vec![item];
    let age: Age = age_of(scan, &items, MIN_DAYS);
    Case::new(
        "win.app.updater",
        Area::Temp,
        Group::Review,
        Text {
            name: Phrase::with(|lang| {
                lang.pick(format!("Bản cập nhật {app} đã tải"), format!("Downloaded {app} update"))
            }),
            about: Phrase::with(|lang| {
                lang.pick(
                    format!("Bộ cài mà {app} tự tải về để cập nhật."),
                    format!("The installer {app} downloaded to update itself."),
                )
            }),
            reason: Phrase::new("app tự tải lại được", "can be downloaded again"),
            outcome: Phrase::with(|lang| {
                lang.pick(
                    format!("{app} vẫn chạy. Lần cập nhật sau có thể tải nhiều hơn."),
                    format!("{app} still runs. Its next update may download more."),
                )
            }),
        },
    )
    .about_one(&words::file_name(&folder))
    .prove(
        installed,
        Phrase::new("Đã cài đúng bản này hoặc mới hơn", "This version or a newer one is installed"),
        Phrase::new("Chưa thấy bản này được cài", "This version does not seem to be installed"),
    )
    .wait_while(!age.enough(), words::waiting(age), words::then_your_call(MIN_DAYS))
    .guard(Guard { min_age_days: MIN_DAYS, no_installer: true, ..Guard::default() })
    .reveal(local)
    .close(scan, items);
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::product::program;
    use crate::testing::{MB, Pc};

    fn updater(age: i64) -> Pc {
        let mut pc = Pc::new();
        let installer = program("Sổ tay", "2.1.0", 3 * MB as usize);
        pc.data("Local/sotay-updater/installer.exe", &installer, age);
        pc.install("Sổ tay", "2.1.0", None);
        pc
    }

    #[test]
    fn an_installed_update_is_offered_after_a_week() {
        let found = updater(8).scan(Area::Temp).rule("win.app.updater");
        assert_eq!(found.group, Group::Review);
        assert!(found.selectable());
        assert!(found.evidence[0].supports);
        assert_eq!((found.guard.min_age_days, found.guard.no_installer), (7, true));
        let found = updater(2).scan(Area::Temp).rule("win.app.updater");
        assert_eq!(found.group, Group::Hold);
    }

    #[test]
    fn an_update_that_is_still_waiting_says_so() {
        let mut pc = updater(8);
        pc.host.installed = Some(Vec::new());
        pc.install("Sổ tay", "2.0.9", None);
        let found = pc.scan(Area::Temp).rule("win.app.updater");
        assert!(!found.evidence[0].supports);
    }
}
