//! Looking for drawings in the places people keep them.

mod folder;
mod queue;
mod skip;

use std::cmp::Reverse;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use tete_core::Drawing;

use folder::Place;

/// Where to look.
#[derive(Debug, Clone)]
pub struct Root {
    pub path: PathBuf,
    /// Shown instead of the full path, e.g. "Downloads".
    pub label: Option<String>,
    /// Marks folders that hold Autodesk's own files.
    pub sample: bool,
}

/// Walks the roots and hands over what it found in batches, newest first within
/// a batch. Returns when done or stopped.
///
/// A root given here is always read, even one inside a folder that is skipped on
/// the way through, such as Program Files. A folder covered by two roots is read
/// once, under the deeper one.
pub fn find(roots: &[Root], stop: &AtomicBool, emit: &mut dyn FnMut(Vec<Drawing>)) {
    let mut taken = HashSet::new();
    let mut places: Vec<Place> = roots
        .iter()
        .filter_map(|root| {
            // A root that cannot be resolved cannot be read either.
            let real = fs::canonicalize(&root.path).ok()?;
            taken.insert(real.clone()).then(|| Place::of(root, real))
        })
        .collect();
    // The queue takes from the end, and the first root should come first.
    places.reverse();
    queue::run(
        places,
        stop,
        |place| folder::read(&place, &taken, stop),
        |mut batch: Vec<Drawing>| {
            batch.sort_by_key(|drawing| Reverse(drawing.modified));
            emit(batch);
        },
    );
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, SystemTime};

    use tete_core::DrawingKind;

    use super::*;
    use crate::fixtures::{self, Folder};

    fn root(path: &Path, label: &str) -> Root {
        Root { path: path.to_owned(), label: Some(label.to_owned()), sample: false }
    }

    fn found(roots: &[Root]) -> Vec<Drawing> {
        let mut all = Vec::new();
        find(roots, &AtomicBool::new(false), &mut |batch| all.extend(batch));
        all.sort_by(|a, b| a.path.cmp(&b.path));
        all
    }

    fn names(drawings: &[Drawing]) -> Vec<&str> {
        let mut names: Vec<&str> = drawings.iter().map(|d| d.name.as_str()).collect();
        names.sort_unstable();
        names
    }

    fn in_folder(parts: &[&str]) -> String {
        parts.iter().collect::<PathBuf>().display().to_string()
    }

    #[test]
    fn describes_what_it_finds() {
        let tmp = Folder::new();
        let dwg = fixtures::dwg("AC1032", &[]);
        tmp.write("Đồ án/Khung trục 3 - bố trí thép.DWG", &dwg);
        let rvt = fixtures::rvt(&fixtures::file_info("Format: 2027"), None);
        tmp.write("Nhà 5 tầng.rvt", &rvt);
        tmp.write("ghi chú.txt", b"x");
        tmp.write("Cửa sổ.rfa", b"x");

        let all = found(&[root(tmp.path(), "Downloads")]);

        assert_eq!(names(&all), ["Khung trục 3 - bố trí thép.DWG", "Nhà 5 tầng.rvt"]);
        let (house, frame) = (&all[0], &all[1]);
        assert_eq!(house.kind, DrawingKind::Revit);
        assert_eq!(house.release, Some(2027));
        assert_eq!(house.folder, "Downloads");
        assert_eq!(house.bytes, rvt.len() as u64);
        assert_eq!(frame.kind, DrawingKind::AutoCad);
        assert_eq!(frame.release, Some(2018));
        assert_eq!(frame.folder, in_folder(&["Downloads", "Đồ án"]));
        assert!(!frame.sample);
    }

    #[test]
    fn a_root_without_a_label_shows_the_plain_path() {
        let tmp = Folder::new();
        tmp.write("a/b.dwg", b"x");
        let all = found(&[Root { path: tmp.path().to_owned(), label: None, sample: true }]);
        assert_eq!(all[0].folder, tmp.path().join("a").display().to_string());
        assert!(all[0].sample);
    }

    #[test]
    fn damaged_and_empty_files_are_still_listed() {
        let tmp = Folder::new();
        tmp.write("trống.dwg", b"");
        tmp.write("đổi tên.dwg", b"just some text");
        tmp.write("hỏng.rvt", b"just some text");
        let all = found(&[root(tmp.path(), "D")]);
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|d| d.release.is_none()));
    }

    #[test]
    fn numbered_copies_are_counted_on_their_model() {
        let tmp = Folder::new();
        for name in [
            "Nhà.rvt",
            "nhà.0001.rvt",
            "Nhà.0002.RVT",
            "Cầu.0001.rvt",
            "Cầu.0002.rvt",
            "Bản.2024.dwg",
            "Trường.12.rvt",
        ] {
            tmp.write(name, b"x");
        }
        let all = found(&[root(tmp.path(), "D")]);
        assert_eq!(names(&all), ["Bản.2024.dwg", "Cầu.0001.rvt", "Cầu.0002.rvt", "Nhà.rvt", "Trường.12.rvt"]);
        let counts: Vec<u32> = all.iter().map(|d| d.backups).collect();
        assert_eq!(counts.iter().sum::<u32>(), 2);
        assert!(all.iter().any(|d| d.name == "Nhà.rvt" && d.backups == 2));
    }

    #[test]
    fn some_folders_are_not_entered() {
        let tmp = Folder::new();
        for skipped in ["node_modules", ".git", "AppData", "$Recycle.Bin", "Trung tâm_backup"] {
            tmp.write(&format!("{skipped}/bỏ.dwg"), b"x");
        }
        tmp.write("Trung tâm.rvt", b"x");
        // Not Revit's: there is no model of that name beside it.
        tmp.write("Đồ án_backup/giữ.dwg", b"x");
        // Only the system's own at the top of a drive.
        tmp.write("Windows/cửa sổ.dwg", b"x");
        let all = found(&[root(tmp.path(), "D")]);
        assert_eq!(names(&all), ["Trung tâm.rvt", "cửa sổ.dwg", "giữ.dwg"]);
    }

    #[test]
    fn a_skipped_folder_given_as_a_root_is_read() {
        let tmp = Folder::new();
        tmp.write("AppData/mẫu.dwg", b"x");
        let all = found(&[root(&tmp.path().join("AppData"), "Mẫu")]);
        assert_eq!(names(&all), ["mẫu.dwg"]);
    }

    #[test]
    fn overlapping_and_repeated_roots_list_each_file_once() {
        let tmp = Folder::new();
        tmp.write("ngoài.dwg", b"x");
        tmp.write("Downloads/trong.dwg", b"x");
        let inner = tmp.path().join("Downloads");
        let dotted = inner.join("..").join("Downloads");
        for roots in
            [[root(tmp.path(), "D"), root(&inner, "Tải về")], [root(&inner, "Tải về"), root(tmp.path(), "D")]]
        {
            let mut roots = roots.to_vec();
            roots.push(root(&dotted, "lặp"));
            roots.push(root(tmp.path(), "lặp"));
            let all = found(&roots);
            assert_eq!(names(&all), ["ngoài.dwg", "trong.dwg"]);
            let inside = all.iter().find(|d| d.name == "trong.dwg").unwrap();
            assert_eq!(inside.folder, "Tải về");
        }
    }

    #[cfg(windows)]
    #[test]
    fn links_are_not_followed() {
        let tmp = Folder::new();
        tmp.write("thật/a.dwg", b"x");
        tmp.write("nơi khác/b.dwg", b"x");
        let link = tmp.path().join("thật").join("lối tắt");
        // A junction needs no special rights, unlike a symbolic link.
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(tmp.path().join("nơi khác"))
            .output()
            .unwrap();
        assert!(made.status.success());
        let all = found(&[root(&tmp.path().join("thật"), "D")]);
        assert_eq!(names(&all), ["a.dwg"]);
    }

    #[test]
    fn a_batch_has_the_newest_first() {
        let tmp = Folder::new();
        for (name, age) in [("cũ.dwg", 300), ("mới.dwg", 1), ("vừa.dwg", 60)] {
            let path = tmp.write(name, b"x");
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(age)).unwrap();
        }
        let mut batches = Vec::new();
        find(&[root(tmp.path(), "D")], &AtomicBool::new(false), &mut |batch| batches.push(batch));
        let order: Vec<&str> = batches[0].iter().map(|d| d.name.as_str()).collect();
        assert_eq!(order, ["mới.dwg", "vừa.dwg", "cũ.dwg"]);
    }

    #[test]
    fn stopping_ends_the_search() {
        let tmp = Folder::new();
        for i in 0..40 {
            tmp.write(&format!("{i}/a.dwg"), b"x");
        }
        let stopped = AtomicBool::new(true);
        find(&[root(tmp.path(), "D")], &stopped, &mut |_| panic!("nothing should be handed over"));

        let stop = AtomicBool::new(false);
        let mut batches = 0;
        find(&[root(tmp.path(), "D")], &stop, &mut |_| {
            batches += 1;
            stop.store(true, Ordering::Relaxed);
        });
        assert_eq!(batches, 1);
    }

    #[test]
    fn a_missing_root_is_ignored() {
        let tmp = Folder::new();
        tmp.write("a.dwg", b"x");
        let missing = tmp.path().join("không có");
        let all = found(&[root(&missing, "X"), root(tmp.path(), "D")]);
        assert_eq!(names(&all), ["a.dwg"]);
        assert!(found(&[]).is_empty());
    }
}
