//! Driver packages that NVIDIA App has downloaded and unpacked.

use std::cmp::Ordering;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use tete_core::{Area, Group, Guard, Phrase};

use super::{age_of, all, items, under};
use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::when::Age;
use crate::{versions, walk, words};

const MIN_DAYS: u32 = 7;
const APP: [&str; 1] = ["nvidia app.exe"];
/// Game Ready and Studio drivers. Only for these is it known which installed
/// product a package belongs to.
const DRIVERS: [&str; 2] = ["grd", "crd"];
const UNPACKED: &str = "post-processing";
const ID_LENGTH: usize = 32;

struct Package {
    item: Item,
    /// The installed driver is this one or a newer one.
    installed: Option<bool>,
    queued: Option<bool>,
}

pub fn run(scan: &Scan) {
    let Some(data) = &scan.folders.program_data else {
        return;
    };
    let framework = under(data, "NVIDIA Corporation/NVIDIA App/UpdateFramework");
    let root = framework.join("ota-artifacts");
    let packages = packages(scan, &root, &framework.join("status"));
    let (done, pending): (Vec<_>, Vec<_>) = packages.into_iter().partition(|package| {
        package.queued == Some(false)
            && package.installed == Some(true)
            && Age::of(package.item.tree.newest(), scan.now, MIN_DAYS).enough()
    });
    report_done(scan, &root, done);
    report_pending(scan, &root, pending);
}

fn packages(scan: &Scan, root: &Path, status: &Path) -> Vec<Package> {
    let queue = Queue::read(scan, status);
    let driver = installed_driver(scan);
    let mut packages = Vec::new();
    for component in walk::folders(scan, root) {
        let name = words::file_name(&component);
        let downloads = ids(scan, &component);
        let unpacked = ids(scan, &component.join(UNPACKED));
        for folder in downloads.into_iter().chain(unpacked) {
            let id = words::file_name(&folder);
            let version = if DRIVERS.contains(&name.as_str()) {
                package_version(scan, &component.join(&id))
            } else {
                None
            };
            let installed = version
                .as_deref()
                .zip(driver.as_deref())
                .and_then(|(package, driver)| versions::compare(driver, package))
                .map(Ordering::is_ge);
            let queued = queue.as_ref().and_then(|queue| queue.holds(&name, &id));
            let label = match &version {
                Some(version) => format!("{name}, driver {version}"),
                None => name.clone(),
            };
            packages.extend(items(scan, root, vec![folder]).into_iter().map(|item| Package {
                item: item.named(label.clone()),
                installed,
                queued,
            }));
        }
    }
    packages
}

/// Folders named by the 32 hexadecimal digits of a task.
fn ids(scan: &Scan, folder: &Path) -> Vec<PathBuf> {
    walk::children(scan, folder, |entry| {
        let name = entry.text();
        entry.is_folder() && name.len() == ID_LENGTH && name.chars().all(|c| c.is_ascii_hexdigit())
    })
}

/// The work NVIDIA App has not forgotten yet.
struct Queue {
    text: String,
    /// The components whose lists are there. For any other, a missing entry
    /// means nothing.
    components: Vec<String>,
}

impl Queue {
    /// `None` if a list could not be read or is damaged.
    fn read(scan: &Scan, status: &Path) -> Option<Self> {
        let folders = walk::read(scan, status).filter(|reading| reading.whole)?;
        let mut queue = Self { text: String::new(), components: Vec::new() };
        for component in folders.entries.iter().filter(|entry| entry.is_folder()) {
            for list in ["download.json", "postprocessing.json"] {
                match fs::read_to_string(status.join(&component.name).join(list)) {
                    Ok(list) if is_whole_list(&list) => {
                        queue.text.push_str(&list.to_lowercase());
                        queue.components.push(component.text().to_lowercase());
                    }
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    _ => return None,
                }
            }
        }
        Some(queue)
    }

    fn holds(&self, component: &str, id: &str) -> Option<bool> {
        let listed = self.text.contains(&id.to_lowercase());
        (listed || self.components.contains(&component.to_lowercase())).then_some(listed)
    }
}

/// An empty list is `[]`. Anything that does not begin and end like a list is
/// cut off or in a form that is not known here.
fn is_whole_list(text: &str) -> bool {
    let text = text.trim_start_matches('\u{feff}').trim();
    text.len() > 1 && text.starts_with('[') && text.ends_with(']')
}

/// `621.47-notebook-….exe` in the download folder gives the version away.
fn package_version(scan: &Scan, download: &Path) -> Option<String> {
    walk::read(scan, download)?.entries.iter().find_map(|entry| {
        let name = entry.text();
        let (version, _) = name.split_once('-')?;
        let numeric = version.contains('.')
            && version.split('.').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
        (numeric && name.to_lowercase().ends_with(".exe")).then(|| version.to_owned())
    })
}

fn installed_driver(scan: &Scan) -> Option<String> {
    scan.installed()?
        .iter()
        .find(|app| app.name.starts_with("NVIDIA Graphics Driver"))
        .map(|app| app.version.clone())
}

fn guard() -> Guard {
    Guard {
        owners: APP.to_vec(),
        min_age_days: MIN_DAYS,
        no_installer: true,
        unreferenced: true,
        ..Guard::default()
    }
}

fn report_done(scan: &Scan, root: &Path, packages: Vec<Package>) {
    let items: Vec<Item> = packages.into_iter().map(|package| package.item).collect();
    let closed = scan.closed(&APP);
    let installers = scan.installers_idle();
    let unreferenced = all(items.iter().map(|item| scan.unreferenced(&item.path, root)));
    Case::new(
        "win.nvidia.ota",
        Area::Nvidia,
        Group::Junk,
        Text {
            name: Phrase::new("Gói cập nhật NVIDIA cũ", "Old NVIDIA updates"),
            about: Phrase::new(
                "Driver NVIDIA App đã tải và cài xong.",
                "Graphics drivers NVIDIA App has downloaded and installed.",
            ),
            reason: Phrase::new("đã cài xong", "already installed"),
            outcome: Phrase::new("Driver đang dùng không đổi.", "The driver you are using stays the same."),
        },
    )
    .plus(Phrase::new(
        "Bản đang chạy bằng hoặc mới hơn các gói này",
        "Your current driver is the same or newer",
    ))
    .plus(Phrase::new("Không còn trong hàng đợi của NVIDIA App", "No longer in NVIDIA App's queue"))
    .plus(words::untouched(MIN_DAYS))
    .prove(closed, words::is_closed("NVIDIA App"), words::is_open("NVIDIA App"))
    .prove(unreferenced, words::nothing_points_here(), words::something_points_here())
    .prove(installers, words::no_installer(), words::installer_running())
    .wait_while(
        closed == Some(false),
        words::is_open("NVIDIA App"),
        Phrase::new("Đóng NVIDIA App rồi bấm R.", "Close NVIDIA App, then press R."),
    )
    .wait_while(installers == Some(false), words::installer_reason(), words::finish_installing())
    .guard(guard())
    .reveal(root)
    .close(scan, items);
}

fn report_pending(scan: &Scan, root: &Path, packages: Vec<Package>) {
    if packages.is_empty() {
        return;
    }
    let installed = all(packages.iter().map(|package| package.installed));
    let unqueued = all(packages.iter().map(|package| package.queued.map(|queued| !queued)));
    let items: Vec<Item> = packages.into_iter().map(|package| package.item).collect();
    let age = age_of(scan, &items, MIN_DAYS);
    Case::new(
        "win.nvidia.pending",
        Area::Nvidia,
        Group::Review,
        Text {
            name: Phrase::new("Gói cập nhật NVIDIA App", "Downloaded NVIDIA updates"),
            about: Phrase::new("Driver NVIDIA App đã tải về.", "Graphics drivers NVIDIA App has downloaded."),
            reason: words::not_proven(),
            outcome: Phrase::new(
                "NVIDIA App có thể phải tải lại.",
                "NVIDIA App may have to download it again.",
            ),
        },
    )
    .prove(
        installed,
        Phrase::new("Driver trong gói đã được cài", "The driver inside is installed"),
        Phrase::new(
            "Driver trong gói mới hơn bản đang cài",
            "The driver inside is newer than the installed one",
        ),
    )
    .prove(
        unqueued,
        Phrase::new("Không còn trong hàng đợi của NVIDIA App", "No longer in NVIDIA App's queue"),
        Phrase::new("NVIDIA App vẫn ghi là việc đang làm", "NVIDIA App still lists it as pending"),
    )
    .wait_while(
        unqueued == Some(false),
        Phrase::new("còn trong hàng đợi", "still in a queue"),
        Phrase::new(
            "Đủ 7 ngày và hết hàng đợi thì mới tính là rác.",
            "It counts as junk after 7 days, once the queue is clear.",
        ),
    )
    .wait_while(!age.enough(), words::waiting(age), words::then_junk(MIN_DAYS))
    .guard(guard())
    .reveal(root)
    .close(scan, items);
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::testing::{MB, Pc};

    const BASE: &str = "ProgramData/NVIDIA Corporation/NVIDIA App/UpdateFramework";
    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn driver(version: &str, age: i64, queue: &str) -> Pc {
        let mut pc = Pc::new();
        let grd = format!("{BASE}/ota-artifacts/grd");
        pc.file(&format!("{grd}/{ID}/{version}-desktop-whql.exe"), 5 * MB, age);
        pc.file(&format!("{grd}/post-processing/{ID}/setup.exe"), 3 * MB, age);
        pc.data(&format!("{BASE}/status/grd/download.json"), queue.as_bytes(), 0);
        pc.install("NVIDIA Graphics Driver 610.20", "610.20", None);
        pc
    }

    #[test]
    fn an_installed_and_forgotten_package_is_junk() {
        for version in ["610.20", "599.7"] {
            let found = driver(version, 8, "[]").scan(Area::Nvidia);
            let junk = found.rule("win.nvidia.ota");
            assert_eq!(junk.group, Group::Junk, "{version}");
            assert_eq!(junk.bytes, 8 * MB);
            assert!(found.none("win.nvidia.pending"));
        }
    }

    #[test]
    fn a_queued_new_or_newer_package_is_not() {
        let queued = format!(r#"[{{"taskId":"{}"}}]"#, ID.to_uppercase());
        for (pc, group) in [
            (driver("610.20", 8, &queued), Group::Hold),
            (driver("610.20", 2, "[]"), Group::Hold),
            (driver("620.10", 8, "[]"), Group::Review),
        ] {
            let found = pc.scan(Area::Nvidia);
            assert!(found.none("win.nvidia.ota"));
            assert_eq!(found.rule("win.nvidia.pending").group, group);
        }
    }

    #[test]
    fn without_the_queue_or_the_driver_nothing_is_junk() {
        let pc = driver("610.20", 8, "[]");
        std::fs::remove_dir_all(pc.path(&format!("{BASE}/status"))).unwrap();
        assert!(pc.scan(Area::Nvidia).none("win.nvidia.ota"));
        let mut pc = driver("610.20", 8, "[]");
        pc.host.installed = None;
        assert!(pc.scan(Area::Nvidia).none("win.nvidia.ota"));
    }

    #[test]
    fn a_package_needs_every_proof() {
        type Doubt = fn(&mut Pc);
        let doubts: [(Doubt, Group); 5] = [
            (|pc| pc.host.processes = None, Group::Review),
            (|pc| pc.host.references = None, Group::Review),
            (|pc| pc.point_at(&format!("{BASE}/ota-artifacts/grd/{ID}")), Group::Review),
            (|pc| pc.host.installer_busy = None, Group::Review),
            (|pc| pc.host.installer_busy = Some(true), Group::Hold),
        ];
        for (index, (doubt, group)) in doubts.into_iter().enumerate() {
            let mut pc = driver("610.20", 8, "[]");
            let junk = pc.scan(Area::Nvidia).rule("win.nvidia.ota");
            assert_eq!((junk.group, junk.guard), (Group::Junk, super::guard()));
            doubt(&mut pc);
            assert_eq!(pc.scan(Area::Nvidia).rule("win.nvidia.ota").group, group, "{index}");
        }
        let guard = super::guard();
        assert_eq!((guard.owners, guard.min_age_days), (super::APP.to_vec(), 7));
        assert!(guard.no_installer && guard.unreferenced);
    }

    #[test]
    fn an_open_app_holds_it() {
        let mut pc = driver("610.20", 8, "[]");
        pc.run("Programs/NVIDIA Corporation/NVIDIA App/NVIDIA App.exe");
        let found = pc.scan(Area::Nvidia);
        assert_eq!(found.rule("win.nvidia.ota").group, Group::Hold);
    }

    #[test]
    fn a_queue_that_is_missing_or_damaged_is_not_an_empty_one() {
        let pc = driver("610.20", 8, "[]");
        std::fs::remove_file(pc.path(&format!("{BASE}/status/grd/download.json"))).unwrap();
        pc.data(&format!("{BASE}/status/grd/queue-v2.json"), b"[]", 0);
        pc.data(&format!("{BASE}/status/nvapp/download.json"), b"[]", 0);
        let found = pc.scan(Area::Nvidia);
        assert!(found.none("win.nvidia.ota"));
        assert_eq!(found.rule("win.nvidia.pending").group, Group::Review);

        for damaged in ["", r#"[{"taskId":"01234"#] {
            let found = driver("610.20", 8, damaged).scan(Area::Nvidia);
            assert!(found.none("win.nvidia.ota"), "{damaged}");
        }
    }
}
