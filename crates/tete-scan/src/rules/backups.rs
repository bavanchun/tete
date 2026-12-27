//! Older copies that Revit and AutoCAD leave beside a drawing.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

use tete_core::{Area, Companion, Group, Guard, Phrase};

use super::user_files::UserFile;
use crate::case::{Case, Text};
use crate::context::Scan;
use crate::references::Key;
use crate::words;

const REVIT: [&str; 4] = ["rvt", "rfa", "rte", "rft"];
const REVIT_OWNERS: [&str; 2] = ["revit.exe", "revitworker.exe"];
const AUTOCAD_OWNERS: [&str; 3] = ["acad.exe", "acadlt.exe", "accoreconsole.exe"];
const NUMBER_LENGTH: usize = 4;

pub fn run(scan: &Scan) {
    let files = scan.user_files();
    let by_path = by_name(files);
    let with_newer_main = |main: fn(&UserFile) -> Option<PathBuf>| {
        files
            .iter()
            .filter_map(|file| {
                let main_file = (*by_path.get(&Key::new(&main(file)?))?)?;
                let not_older_than = newer_time(main_file, file)?;
                let companion = Companion::NewerMain { path: main_file.path.clone(), not_older_than };
                Some(file.item().with_companion(companion))
            })
            .collect::<Vec<_>>()
    };

    let revit_closed = scan.closed(&REVIT_OWNERS);
    Case::new(
        "win.revit.backup",
        Area::Autodesk,
        Group::Review,
        Text {
            name: Phrase::new("Bản lưu cũ của Revit", "Old Revit backups"),
            about: Phrase::new(
                "Revit tự để lại .0001.rvt, .0002.rvt mỗi lần lưu.",
                "Each time you save, Revit leaves a copy such as .0001.rvt or .0002.rvt.",
            ),
            reason: Phrase::new("bản chính mới hơn", "main file is newer"),
            outcome: Phrase::new("Bản chính giữ nguyên.", "The main file stays as it is."),
        },
    )
    .plus(main_is_newer())
    .minus(older_version())
    .prove(revit_closed, words::is_closed("Revit"), words::is_open("Revit"))
    .wait_while(
        revit_closed == Some(false),
        words::is_open("Revit"),
        Phrase::new("Đóng Revit rồi bấm R.", "Close Revit, then press R."),
    )
    .guard(Guard { owners: REVIT_OWNERS.to_vec(), ..Guard::default() })
    .close(scan, with_newer_main(revit_main));

    let autocad_closed = scan.closed(&AUTOCAD_OWNERS);
    Case::new(
        "win.autocad.backup",
        Area::Autodesk,
        Group::Review,
        Text {
            name: Phrase::new("Bản lưu .bak của AutoCAD", "AutoCAD .bak copies"),
            about: Phrase::new(
                "AutoCAD giữ lại bản trước mỗi lần lưu bản vẽ.",
                "AutoCAD keeps the previous version each time you save a drawing.",
            ),
            reason: Phrase::new("bản chính mới hơn", "main file is newer"),
            outcome: Phrase::new(
                "File .dwg giữ nguyên, nhưng hết đường cứu nếu nó hỏng.",
                "The .dwg stays, but there is no spare copy if it breaks.",
            ),
        },
    )
    .plus(main_is_newer())
    .minus(older_version())
    .prove(autocad_closed, words::is_closed("AutoCAD"), words::is_open("AutoCAD"))
    .wait_while(
        autocad_closed == Some(false),
        words::is_open("AutoCAD"),
        Phrase::new("Đóng AutoCAD rồi bấm R.", "Close AutoCAD, then press R."),
    )
    .guard(Guard { owners: AUTOCAD_OWNERS.to_vec(), ..Guard::default() })
    .close(scan, with_newer_main(autocad_main));
}

/// Finds a file by its name. `None` for a name that several files share: they
/// differ in how an accent is stored, and nobody can say which one is meant.
fn by_name(files: &[UserFile]) -> HashMap<Key, Option<&UserFile>> {
    let mut found = HashMap::new();
    for file in files {
        found.entry(Key::new(&file.path)).and_modify(|known| *known = None).or_insert(Some(file));
    }
    found
}

fn main_is_newer() -> Phrase {
    Phrase::new("Bản chính còn đó và mới hơn", "The main file is there and newer")
}

fn older_version() -> Phrase {
    Phrase::new("Có thể bạn muốn quay lại bản cũ", "You may want an older version back")
}

/// An empty main file is a failed save, and then the copy is all there is.
fn newer_time(main: &UserFile, copy: &UserFile) -> Option<SystemTime> {
    let (main_time, copy_time) = (main.entry.modified?, copy.entry.modified?);
    (main.entry.bytes > 0 && main_time >= copy_time).then_some(copy_time)
}

/// `Nhà.0007.rvt` belongs to `Nhà.rvt`.
fn revit_main(copy: &UserFile) -> Option<PathBuf> {
    if !copy.has_extension(&REVIT) {
        return None;
    }
    let stem = copy.path.file_stem()?.to_str()?;
    let (name, number) = stem.rsplit_once('.')?;
    let numbered =
        number.len() == NUMBER_LENGTH && number.chars().all(|c| c.is_ascii_digit()) && !name.is_empty();
    let extension = copy.path.extension()?.to_str()?;
    numbered.then(|| copy.path.with_file_name(format!("{name}.{extension}")))
}

fn autocad_main(copy: &UserFile) -> Option<PathBuf> {
    copy.has_extension(&["bak"]).then(|| copy.path.with_extension("dwg"))
}

/// Is this file a spare copy of another one, going by its name?
pub fn is_backup(file: &UserFile) -> bool {
    revit_main(file).is_some() || file.has_extension(&["bak"])
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Companion, Group};

    use crate::testing::{MB, Pc};

    #[test]
    fn a_numbered_copy_beside_a_newer_model_is_offered() {
        let pc = Pc::new();
        pc.file("home/Documents/Đồ án/Nhà 5 tầng.rvt", 9 * MB, 1);
        pc.file("home/Documents/Đồ án/Nhà 5 tầng.0007.rvt", 8 * MB, 3);
        let found = pc.scan(Area::Autodesk).rule("win.revit.backup");
        assert_eq!(found.group, Group::Review);
        assert_eq!(found.targets.len(), 1);
        assert!(found.targets[0].path.ends_with("Nhà 5 tầng.0007.rvt"));
        // The cleaner looks at the model again before it moves the copy.
        let model = pc.path("home/Documents/Đồ án/Nhà 5 tầng.rvt");
        let Some(Companion::NewerMain { path, .. }) = &found.targets[0].companion else {
            panic!("no model to look at");
        };
        assert_eq!(path, &model);
    }

    #[test]
    fn a_copy_that_may_be_all_there_is_stays() {
        let pc = Pc::new();
        // No model beside it.
        pc.file("home/Documents/a/Nhà.0007.rvt", 8 * MB, 3);
        // The model is older than the copy.
        pc.file("home/Documents/b/Nhà.rvt", 8 * MB, 9);
        pc.file("home/Documents/b/Nhà.0007.rvt", 8 * MB, 3);
        // The model is empty.
        pc.file("home/Documents/c/Nhà.rvt", 0, 1);
        pc.file("home/Documents/c/Nhà.0007.rvt", 8 * MB, 3);
        // A year, not a number of a copy.
        pc.file("home/Documents/d/Nhà.rvt", 8 * MB, 1);
        pc.file("home/Documents/d/Nhà 2024.rvt", 8 * MB, 3);
        // Revit restores from this folder.
        pc.file("home/Documents/e_backup/Nhà.rvt", 8 * MB, 1);
        pc.file("home/Documents/e_backup/Nhà.0001.rvt", 8 * MB, 3);
        assert!(pc.scan(Area::Autodesk).none("win.revit.backup"));
    }

    #[test]
    fn a_bak_needs_its_drawing() {
        let pc = Pc::new();
        pc.file("home/Desktop/Móng.dwg", 2 * MB, 1);
        pc.file("home/Desktop/Móng.bak", 2 * MB, 2);
        pc.file("home/Desktop/Dầm.bak", 2 * MB, 2);
        let found = pc.scan(Area::Autodesk).rule("win.autocad.backup");
        assert_eq!(found.targets.len(), 1);
    }

    /// Two files whose names look the same. Which of them the copy came from
    /// cannot be told. A disk that keeps only one of them has nothing to ask.
    #[test]
    fn a_copy_with_two_possible_mains_stays() {
        let pc = Pc::new();
        pc.file("home/Desktop/M\u{f3}ng.dwg", 2 * MB, 1);
        pc.file("home/Desktop/M\u{f3}ng.bak", 2 * MB, 2);
        pc.file("home/Documents/Nh\u{e0}.rvt", 2 * MB, 1);
        pc.file("home/Documents/Nh\u{e0}.0007.rvt", 2 * MB, 3);
        let found = pc.scan(Area::Autodesk);
        assert!(found.rule("win.autocad.backup").selectable() && found.rule("win.revit.backup").selectable());

        pc.file("home/Desktop/Mo\u{301}ng.dwg", 3 * MB, 1);
        pc.file("home/Documents/Nha\u{300}.rvt", 3 * MB, 1);
        if std::fs::read_dir(pc.path("home/Desktop")).unwrap().count() == 3 {
            let found = pc.scan(Area::Autodesk);
            assert!(found.none("win.autocad.backup") && found.none("win.revit.backup"));
        }
    }

    #[test]
    fn revit_and_autocad_must_be_closed_for_their_backups() {
        let mut pc = Pc::new();
        pc.file("home/Documents/Nhà.rvt", 2 * MB, 1);
        pc.file("home/Documents/Nhà.0007.rvt", 2 * MB, 3);
        pc.file("home/Desktop/Móng.dwg", 2 * MB, 1);
        pc.file("home/Desktop/Móng.bak", 2 * MB, 2);
        let closed = pc.scan(Area::Autodesk);
        assert!(closed.rule("win.revit.backup").guard.owners.contains(&"revit.exe"));
        assert!(closed.rule("win.autocad.backup").guard.owners.contains(&"acad.exe"));

        let running = pc.host.processes.take();
        let unknown = pc.scan(Area::Autodesk);
        for rule in ["win.revit.backup", "win.autocad.backup"] {
            let found = unknown.rule(rule);
            assert_eq!(found.group, Group::Review);
            assert!(found.evidence.iter().any(|e| !e.supports && e.text.en.starts_with("Could not check")));
        }
        pc.host.processes = running;

        pc.run("Programs/Autodesk/Revit 2027/Revit.exe");
        pc.run("Programs/Autodesk/AutoCAD/acad.exe");
        let open = pc.scan(Area::Autodesk);
        assert_eq!(open.rule("win.revit.backup").group, Group::Hold);
        assert_eq!(open.rule("win.autocad.backup").group, Group::Hold);
        assert!(open.rule("win.revit.backup").targets.is_empty());
        assert!(open.rule("win.autocad.backup").targets.is_empty());
    }
}
