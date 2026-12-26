//! Older copies that Revit and AutoCAD leave beside a drawing.

use std::collections::HashMap;
use std::path::PathBuf;

use tete_core::{Area, Group, Phrase};

use super::user_files::UserFile;
use crate::case::{Case, Text};
use crate::context::Scan;
use crate::references::Key;

const REVIT: [&str; 4] = ["rvt", "rfa", "rte", "rft"];
const NUMBER_LENGTH: usize = 4;

pub fn run(scan: &Scan) {
    let files = scan.user_files();
    let by_path: HashMap<Key, &UserFile> = files.iter().map(|file| (Key::new(&file.path), file)).collect();
    let with_newer_main = |main: fn(&UserFile) -> Option<PathBuf>| {
        files
            .iter()
            .filter(|file| {
                main(file)
                    .and_then(|path| by_path.get(&Key::new(&path)))
                    .is_some_and(|main| is_newer(main, file))
            })
            .map(UserFile::item)
            .collect::<Vec<_>>()
    };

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
    .close(scan, with_newer_main(revit_main));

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
    .close(scan, with_newer_main(autocad_main));
}

fn main_is_newer() -> Phrase {
    Phrase::new("Bản chính còn đó và mới hơn", "The main file is there and newer")
}

fn older_version() -> Phrase {
    Phrase::new("Có thể bạn muốn quay lại bản cũ", "You may want an older version back")
}

/// An empty main file is a failed save, and then the copy is all there is.
fn is_newer(main: &UserFile, copy: &UserFile) -> bool {
    main.entry.bytes > 0
        && match (main.entry.modified, copy.entry.modified) {
            (Some(main), Some(copy)) => main >= copy,
            _ => false,
        }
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
    use tete_core::{Area, Group};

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
}
