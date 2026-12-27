//! Folders in the user's temporary folder. A folder there may belong to a tool
//! that is in the middle of its work, or be the install source of a program.

use std::path::{Path, PathBuf};

use tete_core::{Area, Group, Guard, Phrase};

use super::temp::{MIN_DAYS, guard};
use super::{age_of, all, idle, items, under};
use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::walk;
use crate::when::Age;
use crate::words;

/// Reports what is known, and hands back what is still too new to say.
pub fn run(scan: &Scan, temp: &Path, folders: Vec<PathBuf>) -> Vec<Item> {
    let mut sources = Vec::new();
    let mut bootstrap = Vec::new();
    let mut downloads = Vec::new();
    let mut rollback = Vec::new();
    let mut scraps = Vec::new();
    let mut others = Vec::new();
    let mut recent = Vec::new();

    for item in items(scan, temp, folders) {
        if item.tree.files == 0 {
            continue;
        }
        if scan.unreferenced(&item.path, temp) == Some(false) {
            // What something else needs as well is simply left out, a tool
            // that a shortcut opens for example.
            if scan.only_for_repairs(&item.path) == Some(true) {
                sources.push(item);
            }
        } else if is_autodesk_bootstrap(&item) {
            bootstrap.push(item);
        } else if item.name.eq_ignore_ascii_case("odis_download_dest") {
            downloads.push(item);
        } else if item.name.eq_ignore_ascii_case("AdAppMgrRollBackBackup") {
            rollback.push(item);
        } else if !Age::of(item.tree.newest(), scan.now, MIN_DAYS).enough() {
            recent.push(item);
        } else if is_scrap(&item.name) && !item.tree.personal && !item.tree.unknown {
            // The name says who made the folder, not what was put into it
            // later.
            scraps.push(item);
        } else {
            others.push(item);
        }
    }

    report_sources(scan, temp, sources);
    report_bootstrap(scan, temp, bootstrap);
    report_downloads(scan, temp, downloads);
    report_rollback(scan, temp, rollback);
    report_scraps(scan, temp, scraps);
    report_others(scan, temp, others);
    recent
}

/// Which program was unpacked here, judging by the folders of its packages.
fn unpacked_program(folder: &Path, scan: &Scan) -> Option<&'static str> {
    walk::folders(scan, &folder.join("x64")).iter().find_map(|package| {
        let name = words::file_name(package).to_lowercase();
        if name == "rvt" {
            Some("Revit")
        } else if name.starts_with("acad") {
            Some("AutoCAD")
        } else {
            None
        }
    })
}

fn report_sources(scan: &Scan, temp: &Path, items: Vec<Item>) {
    let mut programs = Vec::new();
    let mut all_known = true;
    let items: Vec<Item> = items
        .into_iter()
        .map(|item| {
            let name = words::short_guid(&item.name);
            match unpacked_program(&item.path, scan) {
                Some(program) => {
                    if !programs.contains(&program) {
                        programs.push(program);
                    }
                    item.named(format!("{name}, {program}"))
                }
                None => {
                    // A few files of a small tool do not change the headline.
                    all_known &= item.tree.bytes < crate::case::WORTH_SHOWING;
                    item.named(name)
                }
            }
        })
        .collect();
    programs.sort_unstable();
    programs.reverse();
    let autodesk = all_known && !programs.is_empty();
    let age = age_of(scan, &items, MIN_DAYS);

    let text = if autodesk {
        let list = programs.join(", ");
        Text {
            name: Phrase::new("Nguồn tự sửa của Revit, CAD", "Revit and CAD repair files"),
            about: {
                let list = list.clone();
                Phrase::with(move |lang| {
                    lang.pick(
                        format!("Thư mục tạm mà {list} ghi nhớ làm nguồn cài đặt."),
                        format!("Temporary folders that {list} still list as their install source."),
                    )
                })
            },
            reason: Phrase::with(|lang| {
                let first = programs.first().copied().unwrap_or_default();
                lang.pick(format!("{first} cần để tự sửa"), format!("{first} repairs need it"))
            }),
            outcome: Phrase::with(move |lang| {
                lang.pick(
                    format!("Lần sau sửa hoặc cập nhật, {list} có thể đòi lại file gốc."),
                    format!("The next repair or update of {list} may ask for the original files."),
                )
            }),
        }
    } else {
        Text {
            name: Phrase::new("Nguồn cài đặt trong thư mục tạm", "Install sources in Temp"),
            about: Phrase::new(
                "Thư mục tạm mà phần mềm đã cài còn ghi nhớ làm nguồn cài đặt.",
                "Temporary folders that installed apps still list as their install source.",
            ),
            reason: Phrase::new("phần mềm cần để tự sửa", "app repairs need it"),
            outcome: Phrase::new(
                "Lần sau sửa hoặc cập nhật, phần mềm có thể đòi lại file gốc.",
                "The next repair or update may ask for the original files.",
            ),
        }
    };
    let reason = text.reason.clone();
    Case::new("win.temp.source", Area::Temp, Group::Review, text)
        .plus(Phrase::new("Phần mềm vẫn chạy khi thiếu nó", "The apps run without it"))
        .minus(words::something_points_here())
        .minus(Phrase::new(
            "Thiếu nó, sửa hoặc cập nhật có thể lỗi",
            "Repairs or updates may fail without it",
        ))
        .wait_while(
            !age.enough(),
            reason,
            Phrase::new(
                "Tê Tê không coi đây là rác, dù nó nằm trong thư mục tạm.",
                "Tê Tê does not count this as junk, even though it sits in a temporary folder.",
            ),
        )
        .guard(Guard {
            min_age_days: MIN_DAYS,
            no_installer: true,
            only_for_repairs: true,
            ..Guard::default()
        })
        .reveal(temp)
        .close(scan, items);
}

/// The small starter that the Autodesk web installer unpacks: `7z` and eight
/// hexadecimal digits, with the installer service inside. Everything in there
/// comes out of the starter itself, pictures of its window included.
fn is_autodesk_bootstrap(item: &Item) -> bool {
    let hex = item
        .name
        .strip_prefix("7z")
        .is_some_and(|rest| rest.len() == 8 && rest.chars().all(|c| c.is_ascii_hexdigit()));
    hex && walk::is_folder(&item.path.join("ODIS")) && walk::is_file(&item.path.join("Setup.exe"))
}

/// Its only task is to install the installer service, so that service being
/// at work proves it is done.
fn autodesk_service_installed(scan: &Scan) -> Option<bool> {
    let metadata = under(scan.folders.program_data.as_deref()?, "Autodesk/ODIS/metadata");
    Some(!walk::folders(scan, &metadata).is_empty())
}

fn report_bootstrap(scan: &Scan, temp: &Path, items: Vec<Item>) {
    let age = age_of(scan, &items, MIN_DAYS);
    let installers = scan.installers_idle();
    let quiet = all(items.iter().map(|item| idle(scan, &item.path)));
    let unreferenced = all(items.iter().map(|item| scan.unreferenced(&item.path, temp)));
    Case::new(
        "win.autodesk.bootstrap",
        Area::Temp,
        Group::Junk,
        Text {
            name: Phrase::new("Phần mồi của bộ cài Autodesk", "Autodesk setup starter"),
            about: Phrase::new(
                "Bộ cài tải từ web giải nén phần này để khởi động, rồi bỏ lại.",
                "The web installer unpacks this to get going, then leaves it behind.",
            ),
            reason: Phrase::new("bộ cài đã chạy xong", "the installer is done"),
            outcome: words::nothing_changes(),
        },
    )
    .prove(
        autodesk_service_installed(scan),
        Phrase::new("Bộ cài đã chạy xong phần này", "Setup has finished this step"),
        Phrase::new("Chưa chắc bộ cài đã chạy xong", "Not certain setup has finished"),
    )
    .prove(Some(age.enough()), words::untouched(MIN_DAYS), words::too_new(MIN_DAYS))
    .prove(quiet, words::not_in_use(), words::in_use())
    .prove(unreferenced, words::nothing_points_here(), words::something_points_here())
    .prove(installers, words::no_installer(), words::installer_running())
    .wait_while(!age.enough(), words::waiting(age), words::then_junk(MIN_DAYS))
    .wait_while(installers == Some(false), words::installer_reason(), words::finish_installing())
    .guard(guard())
    .reveal(temp)
    .close(scan, items);
}

fn report_downloads(scan: &Scan, temp: &Path, items: Vec<Item>) {
    let age = age_of(scan, &items, MIN_DAYS);
    Case::new(
        "win.autodesk.odis_download",
        Area::Temp,
        Group::Review,
        Text {
            name: Phrase::new("File tải tạm của Autodesk", "Autodesk download scraps"),
            about: Phrase::new(
                "Thư mục odis_download_dest trong thư mục tạm.",
                "The odis_download_dest folder among the temporary files.",
            ),
            reason: Phrase::new("hãng không nói rõ", "unexplained by Autodesk"),
            outcome: Phrase::new(
                "Lần sau cài hoặc cập nhật, Autodesk có thể phải tải lại.",
                "Autodesk may have to download it again for the next install or update.",
            ),
        },
    )
    .prove(
        all(items.iter().map(|item| scan.unreferenced(&item.path, temp))),
        words::nothing_points_here(),
        words::something_points_here(),
    )
    .minus(Phrase::new("Autodesk không nói rõ thư mục này", "Autodesk does not explain this folder"))
    .wait_while(!age.enough(), words::waiting(age), words::then_your_call(MIN_DAYS))
    .guard(guard())
    .reveal(temp)
    .close(scan, items);
}

fn report_rollback(scan: &Scan, temp: &Path, items: Vec<Item>) {
    let age = age_of(scan, &items, MIN_DAYS);
    Case::new(
        "win.autodesk.rollback",
        Area::Temp,
        Group::Review,
        Text {
            name: Phrase::new("Bản dự phòng của Autodesk App", "Autodesk App Manager backup"),
            about: Phrase::new(
                "Bản cũ được giữ lại khi Autodesk App Manager cập nhật.",
                "The old version kept while Autodesk App Manager updated itself.",
            ),
            reason: Phrase::new("có thể để quay lui", "may be for rolling back"),
            outcome: Phrase::new(
                "Autodesk App Manager không quay lại bản cũ được nữa.",
                "Autodesk App Manager can no longer go back to the old version.",
            ),
        },
    )
    .minus(Phrase::new(
        "Tên thư mục cho thấy đây là bản để quay lui",
        "Its name says it is kept for rolling back",
    ))
    .wait_while(!age.enough(), words::waiting(age), words::then_your_call(MIN_DAYS))
    .guard(guard())
    .reveal(temp)
    .close(scan, items);
}

/// Working folders whose makers name them like this and remove them when done:
/// Chromium downloads, and the self-unpacking parts of NSIS, Inno Setup,
/// IExpress and PyInstaller.
fn is_scrap(name: &str) -> bool {
    let lower = name.to_lowercase();
    let digits = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    let two_numbers = |text: &str| text.split_once('_').is_some_and(|(a, b)| digits(a) && digits(b));
    let chromium = ["edge_bits_", "chrome_bits_", "scoped_dir"]
        .iter()
        .any(|start| lower.strip_prefix(start).is_some_and(two_numbers));
    let nsis = lower.strip_prefix("ns").and_then(|rest| rest.strip_suffix(".tmp")).is_some_and(|rest| {
        rest.len() >= 4
            && rest.starts_with(|c: char| c.is_ascii_lowercase())
            && rest[1..].chars().all(|c| c.is_ascii_hexdigit())
    });
    let inno = lower
        .strip_prefix("is-")
        .and_then(|rest| rest.strip_suffix(".tmp"))
        .is_some_and(|rest| rest.len() == 5 && rest.chars().all(|c| c.is_ascii_alphanumeric()));
    let iexpress = lower
        .strip_prefix("ixp")
        .and_then(|rest| rest.strip_suffix(".tmp"))
        .is_some_and(|rest| rest.len() == 3 && digits(rest));
    let pyinstaller = lower.strip_prefix("_mei").is_some_and(digits);
    chromium || nsis || inno || iexpress || pyinstaller
}

fn report_scraps(scan: &Scan, temp: &Path, items: Vec<Item>) {
    let (items, quiet) = left_alone(scan, items);
    let installers = scan.installers_idle();
    let unreferenced = all(items.iter().map(|item| scan.unreferenced(&item.path, temp)));
    Case::new(
        "win.temp.scraps",
        Area::Temp,
        Group::Junk,
        Text {
            name: Phrase::new("Thư mục nháp của bộ cài", "Scratch folders of installers"),
            about: Phrase::new(
                "Chỗ nháp mà bộ cài và trình duyệt tạo ra rồi quên xóa.",
                "Working folders that installers and browsers forgot to remove.",
            ),
            reason: Phrase::new("không đụng tới 7 ngày", "untouched for 7 days"),
            outcome: words::nothing_changes(),
        },
    )
    .plus(Phrase::new("Tên đúng kiểu thư mục nháp đã biết", "Named like known scratch folders"))
    .plus(words::untouched(MIN_DAYS))
    .prove(quiet, words::not_in_use(), words::in_use())
    .prove(unreferenced, words::nothing_points_here(), words::something_points_here())
    .prove(installers, words::no_installer(), words::installer_running())
    .wait_while(installers == Some(false), words::installer_reason(), words::finish_installing())
    .guard(guard())
    .reveal(temp)
    .close(scan, items);
}

/// Leaves out folders that are being used right now.
fn left_alone(scan: &Scan, items: Vec<Item>) -> (Vec<Item>, Option<bool>) {
    let answers: Vec<Option<bool>> = items.iter().map(|item| idle(scan, &item.path)).collect();
    let quiet = all(answers.iter().copied().filter(|answer| *answer != Some(false)));
    let kept = items
        .into_iter()
        .zip(answers)
        .filter(|(_, answer)| *answer != Some(false))
        .map(|(item, _)| item)
        .collect();
    (kept, quiet)
}

fn report_others(scan: &Scan, temp: &Path, items: Vec<Item>) {
    let (items, quiet) = left_alone(scan, items);
    Case::new(
        "win.temp.folder",
        Area::Temp,
        Group::Review,
        Text {
            name: Phrase::new("Thư mục tạm cũ", "Old temporary folders"),
            about: Phrase::new(
                "Thư mục phần mềm tạo trong thư mục tạm và lâu rồi không đụng tới.",
                "Folders that apps made among the temporary files and have not touched since.",
            ),
            reason: Phrase::new("chưa rõ của ai", "owner unknown"),
            outcome: Phrase::new(
                "Phần mềm tạo ra nó có thể phải làm lại từ đầu.",
                "The app that made it may have to start over.",
            ),
        },
    )
    .plus(words::untouched(MIN_DAYS))
    .prove(quiet, words::not_in_use(), words::in_use())
    .minus(Phrase::new("Không rõ phần mềm nào tạo ra", "Not clear which app made it"))
    .guard(guard())
    .reveal(temp)
    .close(scan, items);
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use super::{guard, is_scrap};
    use crate::testing::{MB, Pc};
    use crate::words;

    const SOURCE: &str = "Temp/{01234567-89AB-CDEF-0123-456789ABCDEF}";

    #[test]
    fn an_install_source_is_never_junk() {
        let mut pc = Pc::new();
        pc.file(&format!("{SOURCE}/x64/RVT/RVT.msi"), 9 * MB, 90);
        pc.repairs_from(&format!("{SOURCE}/x64/RVT"));
        let found = pc.scan(Area::Temp);
        let source = found.rule("win.temp.source");
        assert_eq!(source.group, Group::Review);
        assert_eq!(source.reason.vi, "Revit cần để tự sửa");
        assert!(source.selectable());
        assert!(!source.guard.unreferenced && source.guard.only_for_repairs);
        assert!(found.none("win.temp.folder"));
    }

    #[test]
    fn the_same_folder_without_a_pointer_is_an_old_folder() {
        let pc = Pc::new();
        pc.file(&format!("{SOURCE}/x64/RVT/RVT.msi"), 9 * MB, 90);
        let found = pc.scan(Area::Temp);
        assert!(found.none("win.temp.source"));
        assert_eq!(found.rule("win.temp.folder").group, Group::Review);
    }

    #[test]
    fn a_new_install_source_waits() {
        let mut pc = Pc::new();
        pc.file(&format!("{SOURCE}/x64/RVT/RVT.msi"), 9 * MB, 1);
        pc.repairs_from(&format!("{SOURCE}/x64/RVT"));
        let source = pc.scan(Area::Temp).rule("win.temp.source");
        assert_eq!(source.group, Group::Hold);
        assert!(source.targets.is_empty());
    }

    #[test]
    fn a_folder_that_more_than_repairs_need_is_not_offered() {
        let mut pc = Pc::new();
        pc.file(&format!("{SOURCE}/x64/RVT/RVT.msi"), 9 * MB, 90);
        pc.file("Temp/công cụ/run.exe", 9 * MB, 90);
        // One shortcut starts to work in the first folder, one runs the other.
        pc.point_at(&format!("{SOURCE}/x64"));
        pc.point_at("Temp/công cụ/run.exe");
        // That an app came from here as well changes nothing.
        pc.repairs_from(SOURCE);
        let found = pc.scan(Area::Temp);
        assert!(!found.findings.iter().any(tete_core::Finding::selectable), "{:?}", found.findings);
    }

    fn bootstrap(age: i64) -> Pc {
        let pc = Pc::new();
        pc.file("Temp/7z0A1B2C3D/ODIS/tool.exe", 3 * MB, age);
        pc.file("Temp/7z0A1B2C3D/Setup.exe", MB, age);
        pc.file("ProgramData/Autodesk/ODIS/metadata/{A}/bundleManifest.xml", 10, age);
        pc
    }

    #[test]
    fn a_finished_starter_is_junk_after_a_week() {
        let found = bootstrap(8).scan(Area::Temp);
        assert_eq!(found.rule("win.autodesk.bootstrap").group, Group::Junk);
        let found = bootstrap(2).scan(Area::Temp);
        assert_eq!(found.rule("win.autodesk.bootstrap").group, Group::Hold);
    }

    #[test]
    fn an_open_file_inside_keeps_the_starter_out_of_junk() {
        let mut pc = bootstrap(8);
        pc.hold("Temp/7z0A1B2C3D/ODIS/tool.exe");
        let found = pc.scan(Area::Temp);
        assert_eq!(found.rule("win.autodesk.bootstrap").group, Group::Review);
    }

    type Doubt = fn(&mut Pc);

    #[test]
    fn a_starter_needs_every_proof() {
        const FILE: &str = "Temp/7z0A1B2C3D/ODIS/tool.exe";
        let doubts: [(Doubt, Group); 5] = [
            (|pc| pc.host.references = None, Group::Review),
            (|pc| pc.host.knows_open_files = false, Group::Review),
            (|pc| pc.host.installer_busy = None, Group::Review),
            (|pc| pc.host.installer_busy = Some(true), Group::Hold),
            (
                |pc| std::fs::remove_dir_all(pc.path("ProgramData/Autodesk/ODIS/metadata")).unwrap(),
                Group::Review,
            ),
        ];
        for (index, (doubt, group)) in doubts.into_iter().enumerate() {
            let mut pc = bootstrap(8);
            let junk = pc.scan(Area::Temp).rule("win.autodesk.bootstrap");
            assert_eq!((junk.group, junk.guard), (Group::Junk, guard()));
            doubt(&mut pc);
            let found = pc.scan(Area::Temp).rule("win.autodesk.bootstrap");
            assert_eq!(found.group, group, "{index}");
        }
        let mut pc = bootstrap(8);
        pc.point_at(FILE);
        assert!(pc.scan(Area::Temp).none("win.autodesk.bootstrap"));
    }

    #[test]
    fn the_cleaner_asks_again_about_everything_in_temp() {
        let guard = guard();
        assert_eq!(guard.min_age_days, 7);
        assert!(guard.no_installer && guard.unreferenced);
        let mut pc = Pc::new();
        pc.file(&format!("{SOURCE}/x64/RVT/RVT.msi"), 9 * MB, 90);
        pc.repairs_from(SOURCE);
        let source = pc.scan(Area::Temp).rule("win.temp.source").guard;
        assert_eq!(source.min_age_days, 7);
        assert!(source.no_installer && source.only_for_repairs);
    }

    #[test]
    fn what_autodesk_leaves_in_temp_is_for_the_user_to_judge_after_a_week() {
        for (rule, folder) in [
            ("win.autodesk.odis_download", "odis_download_dest"),
            ("win.autodesk.rollback", "AdAppMgrRollBackBackup"),
        ] {
            let file = format!("Temp/{folder}/x.bin");
            let mut pc = Pc::new();
            pc.file(&file, 2 * MB, 8);
            let found = pc.scan(Area::Temp).rule(rule);
            assert_eq!((found.group, found.targets.len()), (Group::Review, 1), "{rule}");
            assert_eq!(found.guard, guard(), "{rule}");
            pc.point_at(&file);
            assert!(pc.scan(Area::Temp).none(rule), "{rule}");

            let pc = Pc::new();
            pc.file(&file, 2 * MB, 6);
            let found = pc.scan(Area::Temp).rule(rule);
            assert_eq!((found.group, found.targets.len()), (Group::Hold, 0), "{rule}");
        }
    }

    #[test]
    fn scraps_need_every_proof() {
        let doubts: [(Doubt, Group); 4] = [
            (|pc| pc.host.references = None, Group::Review),
            (|pc| pc.host.knows_open_files = false, Group::Review),
            (|pc| pc.host.installer_busy = None, Group::Review),
            (|pc| pc.host.installer_busy = Some(true), Group::Hold),
        ];
        for (index, (doubt, group)) in doubts.into_iter().enumerate() {
            let mut pc = Pc::new();
            pc.file("Temp/nsw6F50.tmp/plugin.dll", 2 * MB, 8);
            let junk = pc.scan(Area::Temp).rule("win.temp.scraps");
            assert_eq!((junk.group, junk.guard), (Group::Junk, guard()));
            doubt(&mut pc);
            assert_eq!(pc.scan(Area::Temp).rule("win.temp.scraps").group, group, "{index}");
        }
    }

    #[test]
    fn a_folder_that_changed_this_week_is_only_counted() {
        let pc = Pc::new();
        pc.file("Temp/nsw6F50.tmp/plugin.dll", 2 * MB, 6);
        pc.file("Temp/công việc/a.dat", 2 * MB, 6);
        let found = pc.scan(Area::Temp);
        assert!(found.none("win.temp.scraps") && found.none("win.temp.folder"));
        assert_eq!(found.rule("win.temp.recent").bytes, 4 * MB);

        let pc = Pc::new();
        pc.file("Temp/công việc/a.dat", 2 * MB, 8);
        let old = pc.scan(Area::Temp).rule("win.temp.folder");
        assert_eq!((old.targets.len(), old.guard), (1, guard()));
    }

    #[test]
    fn a_folder_with_too_many_files_to_ask_about_is_not_junk() {
        let pc = Pc::new();
        pc.file("Temp/nsw6F50.tmp/plugin.dll", 2 * MB, 30);
        for index in 1..2_000 {
            pc.file(&format!("Temp/nsw6F50.tmp/{index}.dll"), 0, 30);
        }
        assert_eq!(pc.scan(Area::Temp).rule("win.temp.scraps").group, Group::Junk);
        pc.file("Temp/nsw6F50.tmp/2000.dll", 0, 30);
        assert_eq!(pc.scan(Area::Temp).rule("win.temp.scraps").group, Group::Review);
    }

    #[test]
    fn a_file_opened_from_an_archive_is_not_a_starter() {
        let pc = Pc::new();
        pc.file("Temp/7zO0A1B2C3D/Báo cáo.docx", 3 * MB, 30);
        let found = pc.scan(Area::Temp);
        assert!(found.none("win.autodesk.bootstrap"));
        assert_eq!(found.rule("win.temp.folder").group, Group::Review);
    }

    #[test]
    fn only_known_patterns_are_scraps() {
        for name in [
            "edge_BITS_1300_1153205877",
            "scoped_dir9848_489207215",
            "nsw6F50.tmp",
            "is-A1B2C.tmp",
            "IXP000.TMP",
            "_MEI12345",
        ] {
            assert!(is_scrap(name), "{name}");
        }
        for name in [
            "edge_BITS_",
            "scoped_dir",
            "nsw.tmp",
            "news6F50.tmp",
            "is-đồ án.tmp",
            "nsđ1234.tmp",
            "_MEIđ",
            "1BB9.tmp",
        ] {
            assert!(!is_scrap(name), "{name}");
        }
    }

    #[test]
    fn scraps_with_a_document_inside_are_not_junk() {
        let pc = Pc::new();
        pc.file("Temp/nsw6F50.tmp/plugin.dll", 2 * MB, 30);
        pc.file("Temp/nsw6F51.tmp/Hợp đồng.pdf", 2 * MB, 30);
        let found = pc.scan(Area::Temp);
        assert_eq!(found.rule("win.temp.scraps").targets.len(), 1);
        assert_eq!(found.rule("win.temp.folder").targets.len(), 1);
    }

    #[test]
    fn scraps_with_something_unknown_inside_are_not_junk() {
        for name in ["passwords.kdbx", "key.pem", "điểm.csv", "scan.tif", "sub/notes.txt", "no extension"]
        {
            let pc = Pc::new();
            pc.file("Temp/nsw6F50.tmp/plugin.dll", 2 * MB, 30);
            pc.file(&format!("Temp/scoped_dir12_34/{name}"), 2 * MB, 30);
            pc.file("Temp/scoped_dir12_34/plugin.dll", 2 * MB, 30);
            let found = pc.scan(Area::Temp);
            let scraps = found.rule("win.temp.scraps");
            assert_eq!((scraps.group, scraps.bytes), (Group::Junk, 2 * MB), "{name}");
            let folder = found.rule("win.temp.folder");
            assert_eq!((folder.group, folder.bytes), (Group::Review, 4 * MB), "{name}");
        }
    }

    #[test]
    fn scraps_of_program_parts_and_throwaway_files_are_junk() {
        let pc = Pc::new();
        for name in
            ["Setup.exe", "app.msi", "data1.cab", "lib/x.pyd", "x.ocx", "a.crx3", "install.log", "1.tmp"]
        {
            pc.file(&format!("Temp/nsw6F50.tmp/{name}"), MB, 30);
        }
        let found = pc.scan(Area::Temp);
        assert_eq!(found.rule("win.temp.scraps").group, Group::Junk);
        assert!(found.none("win.temp.folder"));
    }

    #[test]
    fn a_program_running_from_a_folder_keeps_it() {
        let mut pc = Pc::new();
        pc.file("Temp/nsw6F50.tmp/tool.exe", 2 * MB, 30);
        pc.run("Temp/nsw6F50.tmp/tool.exe");
        assert!(pc.scan(Area::Temp).none("win.temp.scraps"));
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_not_junk() {
        let pc = Pc::new();
        pc.file("Temp/nsw6F50.tmp/tool.dll", 2 * MB, 30);
        pc.file("Temp/nsw6F50.tmp/hidden/x.dll", 2 * MB, 30);
        let _locked = pc.lock("Temp/nsw6F50.tmp/hidden");
        let found = pc.scan(Area::Temp);
        assert_eq!(found.rule("win.temp.scraps").group, Group::Review);
        assert!(!found.rule("win.temp.scraps").selectable());
        assert!(found.summary.skipped > 0);
    }

    #[test]
    fn a_link_inside_is_neither_followed_nor_counted() {
        let pc = Pc::new();
        pc.file("elsewhere/big.bin", 50 * MB, 30);
        pc.file("Temp/nsw6F50.tmp/tool.dll", 2 * MB, 30);
        pc.link("Temp/nsw6F50.tmp/way", "elsewhere");
        let found = pc.scan(Area::Temp);
        let scraps = found.rule("win.temp.scraps");
        assert_eq!(scraps.bytes, 2 * MB);
        assert_eq!(scraps.group, Group::Review);
    }

    #[test]
    fn a_folder_with_a_repository_inside_is_never_a_target() {
        let pc = Pc::new();
        pc.file("Temp/work/.git/objects/pack", 9 * MB, 90);
        let found = pc.scan(Area::Temp);
        assert!(!found.rule("win.temp.folder").selectable());
    }

    #[test]
    fn a_program_whose_place_is_unknown_keeps_a_folder_with_its_name() {
        let mut pc = Pc::new();
        pc.file("Temp/nsw6F50.tmp/bin/Tool.exe", 2 * MB, 30);
        pc.run_somewhere("other.exe");
        assert_eq!(pc.scan(Area::Temp).rule("win.temp.scraps").group, Group::Junk);
        pc.run_somewhere("tool.exe");
        assert!(pc.scan(Area::Temp).none("win.temp.scraps"));
    }

    #[test]
    fn what_was_left_out_is_named_for_what_it_is() {
        let pc = Pc::new();
        pc.file("Temp/nsw6F50.tmp/tool.dll", 2 * MB, 30);
        pc.file("Temp/nsw6F51.tmp/.git/x.dll", 2 * MB, 30);
        let scraps = pc.scan(Area::Temp).rule("win.temp.scraps");
        assert_eq!((scraps.group, scraps.bytes), (Group::Junk, 2 * MB));
        let left_out = words::protected_left_out();
        assert!(scraps.evidence.iter().any(|evidence| evidence.text == left_out));

        let pc = Pc::new();
        pc.file("Temp/nsw6F50.tmp/tool.dll", 2 * MB, 30);
        pc.file("Temp/nsw6F51.tmp/hidden/x.dll", 2 * MB, 30);
        pc.file("Temp/nsw6F51.tmp/y.dll", 2 * MB, 30);
        let _locked = pc.lock("Temp/nsw6F51.tmp/hidden");
        let scraps = pc.scan(Area::Temp).rule("win.temp.scraps");
        assert_eq!((scraps.group, scraps.bytes), (Group::Review, 2 * MB));
        assert!(!scraps.evidence.iter().any(|evidence| evidence.text == left_out));
    }
}
