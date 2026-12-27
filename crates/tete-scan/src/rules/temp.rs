//! Loose files in the user's temporary folder.

use std::path::{Path, PathBuf};

use tete_core::{Action, Area, Group, Guard, Phrase};

use super::{all, temp_folders};
use crate::case::{Case, Item, MOST_TARGETS, Text};
use crate::context::Scan;
use crate::kinds;
use crate::protect;
use crate::walk::{self, Tree};
use crate::when::Age;
use crate::words;

pub const MIN_DAYS: u32 = 7;

pub fn guard() -> Guard {
    Guard { min_age_days: MIN_DAYS, no_installer: true, unreferenced: true, ..Guard::default() }
}

pub fn run(scan: &Scan) {
    let Some(temp) = scan.folders.temp.clone() else {
        return;
    };
    let Some(reading) = walk::read(scan, &temp) else {
        return;
    };
    let mut loose = Vec::new();
    let mut folders = Vec::new();
    for entry in &reading.entries {
        let path = temp.join(&entry.name);
        if entry.is_folder() {
            folders.push(path);
        } else if entry.is_file() {
            loose.push(Item::new(&temp, path, Tree::of_file(entry)));
        }
    }

    let (old, mut recent): (Vec<_>, Vec<_>) =
        loose.into_iter().partition(|item| Age::of(item.tree.newest(), scan.now, MIN_DAYS).enough());
    let (personal, others): (Vec<_>, Vec<_>) =
        old.into_iter().partition(|item| protect::personal(&item.path));
    let (forgotten, unknown): (Vec<_>, Vec<_>) =
        others.into_iter().partition(|item| kinds::throwaway(&item.path));
    report_forgotten(scan, &temp, forgotten);
    report_personal(scan, &temp, personal);
    report_unknown(scan, &temp, unknown);

    recent.extend(temp_folders::run(scan, &temp, folders));
    report_recent(scan, &temp, recent);
}

/// Files that nothing needs right now, as far as anybody could tell.
struct Unneeded {
    files: Vec<Item>,
    /// There are more than were asked about.
    more: bool,
    free: Option<bool>,
    unreferenced: Option<bool>,
}

fn unneeded(scan: &Scan, temp: &Path, mut files: Vec<Item>) -> Unneeded {
    files.sort_by_key(|item| std::cmp::Reverse(item.tree.bytes));
    let more = files.len() > MOST_TARGETS;
    files.truncate(MOST_TARGETS);
    let paths: Vec<PathBuf> = files.iter().map(|item| item.path.clone()).collect();
    let mut free = Vec::new();
    let mut unreferenced = Vec::new();
    let files = files
        .into_iter()
        .zip(scan.free(&paths))
        .filter_map(|(item, open)| {
            let loose = scan.unreferenced(&item.path, temp);
            // Something that is needed is simply left out. What nobody could
            // tell stays in and holds the whole finding back.
            if open == Some(false) || loose == Some(false) {
                return None;
            }
            free.push(open);
            unreferenced.push(loose);
            Some(item)
        })
        .collect();
    Unneeded { files, more, free: all(free), unreferenced: all(unreferenced) }
}

/// Only kinds of files that are surely throwaway. Everything here comes ticked.
fn report_forgotten(scan: &Scan, temp: &Path, files: Vec<Item>) {
    let Unneeded { files, more, free, unreferenced } = unneeded(scan, temp, files);
    let installers = scan.installers_idle();
    Case::new(
        "win.temp.file",
        Area::Temp,
        Group::Junk,
        Text {
            name: Phrase::new("File tạm bỏ quên", "Leftover temporary files"),
            about: Phrase::new(
                "File các phần mềm bỏ lại sau khi chạy xong.",
                "Files that apps leave behind when they finish.",
            ),
            reason: Phrase::new("không đụng tới 7 ngày", "untouched for 7 days"),
            outcome: words::nothing_changes(),
        },
    )
    .plus(words::untouched(MIN_DAYS))
    .prove(free, words::not_in_use(), words::in_use())
    .prove(unreferenced, words::nothing_points_here(), words::something_points_here())
    .prove(installers, words::no_installer(), words::installer_running())
    .wait_while(installers == Some(false), words::installer_reason(), words::finish_installing())
    .guard(guard())
    .reveal(temp)
    .cut_short(more)
    .close(scan, files);
}

/// Nobody can say what these are, so nobody can say that they are junk.
fn report_unknown(scan: &Scan, temp: &Path, files: Vec<Item>) {
    let Unneeded { files, more, free, unreferenced } = unneeded(scan, temp, files);
    let installers = scan.installers_idle();
    Case::new(
        "win.temp.unknown",
        Area::Temp,
        Group::Review,
        Text {
            name: Phrase::new("File lạ trong thư mục tạm", "Unfamiliar temporary files"),
            about: Phrase::new(
                "File nằm lẻ trong thư mục tạm, không thuộc loại nào chắc chắn là đồ bỏ.",
                "Loose files in the temporary folder, of no kind that is surely throwaway.",
            ),
            reason: Phrase::new("chưa rõ là file gì", "kind not known"),
            outcome: look_first(),
        },
    )
    .plus(words::untouched(MIN_DAYS))
    .minus(Phrase::new("Có thể là dữ liệu của bạn", "May be data of yours"))
    .prove(free, words::not_in_use(), words::in_use())
    .prove(unreferenced, words::nothing_points_here(), words::something_points_here())
    .prove(installers, words::no_installer(), words::installer_running())
    .wait_while(installers == Some(false), words::installer_reason(), words::finish_installing())
    .guard(guard())
    .reveal(temp)
    .cut_short(more)
    .close(scan, files);
}

fn look_first() -> Phrase {
    Phrase::new(
        "Bạn mất các file này. Mở xem trước khi bỏ.",
        "These files are gone from the folder. Have a look before you clear them.",
    )
}

/// A document in the temporary folder may be a rescue copy, or a file that was
/// opened straight from a mail or an archive and edited there.
fn report_personal(scan: &Scan, temp: &Path, mut files: Vec<Item>) {
    let mut unreferenced = Vec::new();
    files.retain(|item| {
        let loose = scan.unreferenced(&item.path, temp);
        if loose != Some(false) {
            unreferenced.push(loose);
        }
        loose != Some(false)
    });
    let installers = scan.installers_idle();
    Case::new(
        "win.temp.personal",
        Area::Temp,
        Group::Review,
        Text {
            name: Phrase::new("Tài liệu trong thư mục tạm", "Documents among temporary files"),
            about: Phrase::new(
                "Tài liệu, ảnh, file nén nằm lẫn trong thư mục tạm.",
                "Documents, pictures and archives left in the temporary folder.",
            ),
            reason: Phrase::new("có thể là của bạn", "may be yours"),
            outcome: look_first(),
        },
    )
    .plus(words::untouched(MIN_DAYS))
    .minus(Phrase::new(
        "Có thể là bản cứu hoặc file bạn từng mở thẳng",
        "May be rescue copies or files you opened directly",
    ))
    .prove(all(unreferenced), words::nothing_points_here(), words::something_points_here())
    .prove(installers, words::no_installer(), words::installer_running())
    .wait_while(installers == Some(false), words::installer_reason(), words::finish_installing())
    .guard(guard())
    .reveal(temp)
    .close(scan, files);
}

fn report_recent(scan: &Scan, temp: &Path, items: Vec<Item>) {
    Case::new(
        "win.temp.recent",
        Area::Temp,
        Group::Hold,
        Text {
            name: Phrase::new("Đồ tạm còn mới", "Recent temporary files"),
            about: Phrase::new(
                "File và thư mục tạm có thay đổi trong 7 ngày qua.",
                "Temporary files and folders that changed in the last 7 days.",
            ),
            reason: Phrase::new("chưa đủ 7 ngày", "less than 7 days old"),
            outcome: Phrase::new(
                "Tê Tê xem lại khi chúng đã nằm yên 7 ngày.",
                "Tê Tê looks again once they have been left alone for 7 days.",
            ),
        },
    )
    .minus(Phrase::new("Phần mềm có thể còn đang dùng", "Apps may still be using them"))
    .action(Action::Report)
    .reveal(temp)
    .close(scan, items);
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::case::MOST_TARGETS;
    use crate::testing::{MB, Pc};

    #[test]
    fn an_old_file_goes_and_a_new_one_stays() {
        let pc = Pc::new();
        pc.file("Temp/wct1.tmp", 3 * MB, 8);
        pc.file("Temp/wct2.tmp", 5 * MB, 6);
        let found = pc.scan(Area::Temp);
        let junk = found.rule("win.temp.file");
        assert_eq!(junk.group, Group::Junk);
        assert_eq!(junk.bytes, 3 * MB);
        assert_eq!(junk.targets.len(), 1);
        assert!(junk.targets[0].path.ends_with("wct1.tmp"));
        assert_eq!(found.rule("win.temp.recent").bytes, 5 * MB);
    }

    #[test]
    fn a_vietnamese_name_is_handled_like_any_other() {
        let pc = Pc::new();
        pc.file("Temp/Nhật ký tạm – bản 2.tmp", 2 * MB, 30);
        let found = pc.scan(Area::Temp);
        assert_eq!(found.rule("win.temp.file").targets.len(), 1);
    }

    #[test]
    fn a_file_from_the_future_stays() {
        let pc = Pc::new();
        pc.file("Temp/odd.tmp", 3 * MB, -400);
        let found = pc.scan(Area::Temp);
        assert!(found.none("win.temp.file"));
        assert_eq!(found.rule("win.temp.recent").group, Group::Hold);
    }

    #[test]
    fn open_or_referenced_files_are_left_out() {
        let mut pc = Pc::new();
        pc.file("Temp/a.tmp", 2 * MB, 30);
        pc.file("Temp/b.tmp", 4 * MB, 30);
        pc.file("Temp/c.tmp", 8 * MB, 30);
        pc.hold("Temp/b.tmp");
        pc.point_at("Temp/c.tmp");
        assert_eq!(pc.scan(Area::Temp).rule("win.temp.file").bytes, 2 * MB);
    }

    #[test]
    fn not_knowing_keeps_it_out_of_junk() {
        type Forget = fn(&mut Pc);
        let gaps: [Forget; 3] = [
            |pc| pc.host.references = None,
            |pc| pc.host.installer_busy = None,
            |pc| pc.host.knows_open_files = false,
        ];
        for forget in gaps {
            let mut pc = Pc::new();
            pc.file("Temp/a.tmp", 2 * MB, 30);
            forget(&mut pc);
            let found = pc.scan(Area::Temp);
            assert_eq!(found.rule("win.temp.file").group, Group::Review);
        }
    }

    #[test]
    fn a_running_installer_holds_everything_back() {
        let mut pc = Pc::new();
        pc.file("Temp/a.tmp", 2 * MB, 30);
        pc.host.installer_busy = Some(true);
        assert_eq!(pc.scan(Area::Temp).rule("win.temp.file").group, Group::Hold);
    }

    #[test]
    fn rescue_copies_are_for_the_user_to_judge() {
        let pc = Pc::new();
        pc.file("Temp/~WRD0001.tmp", 2 * MB, 30);
        pc.file("Temp/Bản vẽ.sv$", 2 * MB, 30);
        let found = pc.scan(Area::Temp);
        assert!(found.none("win.temp.file"));
        assert_eq!(found.rule("win.temp.personal").group, Group::Review);
        assert_eq!(found.rule("win.temp.personal").files, 2);
    }

    #[test]
    fn only_kinds_that_are_surely_throwaway_are_junk() {
        for name in ["wct1.tmp", "SETUP.LOG", "boot.etl", "app.exe.4242.dmp", "a.mdmp", "a.hdmp"] {
            let pc = Pc::new();
            pc.file(&format!("Temp/{name}"), 2 * MB, 30);
            let found = pc.scan(Area::Temp);
            assert_eq!(found.rule("win.temp.file").group, Group::Junk, "{name}");
            assert!(found.none("win.temp.unknown"), "{name}");
        }
        for name in [
            "điểm.csv",
            "ghi chú.txt",
            "passwords.kdbx",
            "key.pem",
            "model.dwfx",
            "scan.tif",
            "setup.exe",
            "data.json",
            "no extension",
            ".tmp",
            "tmp",
            "a.log.xyz",
            // Written beside the real one, and perhaps all that is left of it.
            "passwords.kdbx.tmp",
            "Đồ án.docx.tmp",
        ] {
            let pc = Pc::new();
            pc.file(&format!("Temp/{name}"), 2 * MB, 30);
            let found = pc.scan(Area::Temp);
            assert!(found.none("win.temp.file"), "{name}");
            let unknown = found.rule("win.temp.unknown");
            assert_eq!((unknown.group, unknown.targets.len()), (Group::Review, 1), "{name}");
            assert_eq!(unknown.guard, super::guard(), "{name}");
        }
    }

    #[test]
    fn unknown_files_do_not_hide_among_junk() {
        let pc = Pc::new();
        pc.file("Temp/a.tmp", 2 * MB, 30);
        pc.file("Temp/b.csv", 4 * MB, 30);
        pc.file("Temp/c.pdf", 8 * MB, 30);
        pc.file("Temp/d.csv", 16 * MB, 3);
        let found = pc.scan(Area::Temp);
        for (rule, bytes) in
            [("win.temp.file", 2), ("win.temp.unknown", 4), ("win.temp.personal", 8), ("win.temp.recent", 16)]
        {
            assert_eq!(found.rule(rule).bytes, bytes * MB, "{rule}");
        }
    }

    #[test]
    fn unknown_files_that_something_needs_are_left_out() {
        let mut pc = Pc::new();
        for (name, size) in [("a.dat", 2), ("b.dat", 4), ("c.dat", 8)] {
            pc.file(&format!("Temp/{name}"), size * MB, 30);
        }
        pc.hold("Temp/b.dat");
        pc.point_at("Temp/c.dat");
        assert_eq!(pc.scan(Area::Temp).rule("win.temp.unknown").bytes, 2 * MB);
        pc.host.installer_busy = Some(true);
        assert_eq!(pc.scan(Area::Temp).rule("win.temp.unknown").group, Group::Hold);
    }

    #[test]
    fn documents_wait_for_installers_and_stay_when_something_needs_them() {
        let mut pc = Pc::new();
        pc.file("Temp/a.zip", 2 * MB, 30);
        pc.file("Temp/b.zip", 4 * MB, 30);
        pc.point_at("Temp/b.zip");
        let found = pc.scan(Area::Temp).rule("win.temp.personal");
        assert!(found.guard.no_installer && found.guard.unreferenced);
        assert_eq!(found.bytes, 2 * MB);
        pc.host.installer_busy = Some(true);
        assert_eq!(pc.scan(Area::Temp).rule("win.temp.personal").group, Group::Hold);
    }

    #[test]
    fn a_list_that_was_cut_short_says_so() {
        let pc = Pc::new();
        for index in 0..=MOST_TARGETS {
            pc.file(&format!("Temp/{index}.tmp"), 4096, 30);
            pc.file(&format!("Temp/{index}.zip"), 4096, 30);
            pc.file(&format!("Temp/{index}.dat"), 4096, 30);
        }
        let found = pc.scan(Area::Temp);
        for (rule, group) in [
            ("win.temp.file", Group::Junk),
            ("win.temp.personal", Group::Review),
            ("win.temp.unknown", Group::Review),
        ] {
            let cut = found.rule(rule);
            assert_eq!((cut.group, cut.targets.len()), (group, MOST_TARGETS));
            let says = |text: &str| cut.evidence.iter().any(|evidence| evidence.text.vi.contains(text));
            assert!(says("quét lại"), "{rule}");
            assert!(!says("chừa ra"), "{rule}");
        }
    }
}
