//! What Windows keeps after an app has crashed.

use std::path::{Path, PathBuf};

use tete_core::{Action, Area, Group, Guard, Phrase};

use super::{all, idle, items, under};
use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::when::Age;
use crate::{walk, words};

const MIN_DAYS: u32 = 30;
const DUMPS: &str = "CrashDumps";
const REPORTS: [&str; 2] = ["Microsoft/Windows/WER/ReportArchive", "Microsoft/Windows/WER/ReportQueue"];

pub fn run(scan: &Scan) {
    let Some(local) = &scan.folders.local_data else {
        return;
    };
    let dumps = local.join(DUMPS);
    let files = walk::children(scan, &dumps, |entry| {
        entry.is_file()
            && Path::new(&entry.name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("dmp"))
    });
    let mut reports = items(scan, &dumps, files);
    for place in REPORTS {
        let root = under(local, place);
        reports.extend(items(scan, &root, walk::folders(scan, &root)));
    }
    let (old, recent): (Vec<_>, Vec<_>) =
        reports.into_iter().partition(|item| Age::of(item.tree.newest(), scan.now, MIN_DAYS).enough());
    report_old(scan, &dumps, old);
    report_recent(scan, &dumps, recent);
}

fn free(scan: &Scan, item: &Item) -> Option<bool> {
    if item.path.is_dir() {
        idle(scan, &item.path)
    } else {
        let file: [PathBuf; 1] = [item.path.clone()];
        all(scan.free(&file))
    }
}

fn report_old(scan: &Scan, folder: &Path, items: Vec<Item>) {
    let free = all(items.iter().map(|item| free(scan, item)));
    let unreferenced = all(items.iter().map(|item| scan.unreferenced(&item.path, &item.root)));
    Case::new(
        "win.crashdump",
        Area::CrashReports,
        Group::Junk,
        Text {
            name: Phrase::new("Báo cáo lỗi của ứng dụng", "App crash reports"),
            about: about(),
            reason: Phrase::new("chỉ để gửi hãng", "only for app makers"),
            outcome: words::nothing_changes(),
        },
    )
    .plus(Phrase::new("Ứng dụng không cần tới để chạy", "Apps don't need it to run"))
    .plus(Phrase::new("Cũ hơn 30 ngày", "More than 30 days old"))
    .prove(free, words::not_in_use(), words::in_use())
    .prove(unreferenced, words::nothing_points_here(), words::something_points_here())
    .guard(Guard { min_age_days: MIN_DAYS, unreferenced: true, ..Guard::default() })
    .reveal(folder)
    .close(scan, items);
}

fn report_recent(scan: &Scan, folder: &Path, items: Vec<Item>) {
    Case::new(
        "win.crashdump.recent",
        Area::CrashReports,
        Group::Hold,
        Text {
            name: Phrase::new("Báo cáo lỗi còn mới", "Recent crash reports"),
            about: about(),
            reason: Phrase::new("chưa đủ 30 ngày", "less than 30 days old"),
            outcome: Phrase::new(
                "Còn có ích nếu bạn cần tìm nguyên nhân lỗi. Đủ 30 ngày mới tính là rác.",
                "Still useful for finding out what went wrong. Counts as junk after 30 days.",
            ),
        },
    )
    .minus(words::too_new(MIN_DAYS))
    .action(Action::Report)
    .reveal(folder)
    .close(scan, items);
}

fn about() -> Phrase {
    Phrase::new(
        "Ảnh chụp bộ nhớ khi một ứng dụng bị văng.",
        "A copy of an app's memory from the moment it crashed.",
    )
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::testing::{MB, Pc};

    #[test]
    fn old_dumps_go_and_new_ones_wait() {
        let pc = Pc::new();
        pc.file("Local/CrashDumps/app.exe.1.dmp", 5 * MB, 31);
        pc.file("Local/CrashDumps/app.exe.2.dmp", 7 * MB, 29);
        pc.file("Local/CrashDumps/ghi chú.docx", 9 * MB, 60);
        let wer = "Local/Microsoft/Windows/WER/ReportArchive/AppCrash_1";
        pc.file(&format!("{wer}/Report.wer"), MB, 60);
        let found = pc.scan(Area::CrashReports);
        let old = found.rule("win.crashdump");
        assert_eq!(old.group, Group::Junk);
        assert_eq!(old.bytes, 6 * MB);
        assert_eq!(old.targets.len(), 2);
        let recent = found.rule("win.crashdump.recent");
        assert_eq!((recent.group, recent.bytes), (Group::Hold, 7 * MB));
    }

    #[test]
    fn a_dump_that_is_being_written_is_not_junk() {
        let mut pc = Pc::new();
        pc.file("Local/CrashDumps/app.exe.1.dmp", 5 * MB, 31);
        pc.hold("Local/CrashDumps/app.exe.1.dmp");
        let found = pc.scan(Area::CrashReports);
        assert_eq!(found.rule("win.crashdump").group, Group::Review);
    }

    #[test]
    fn a_report_that_is_open_or_needed_is_not_junk() {
        const REPORT: &str = "Local/Microsoft/Windows/WER/ReportArchive/AppCrash_1/Report.wer";
        type Doubt = fn(&mut Pc);
        let doubts: [Doubt; 4] = [
            |pc| pc.hold(REPORT),
            |pc| pc.point_at(REPORT),
            |pc| pc.host.references = None,
            |pc| pc.host.knows_open_files = false,
        ];
        for (index, doubt) in doubts.into_iter().enumerate() {
            let mut pc = Pc::new();
            pc.file(REPORT, 2 * MB, 60);
            let junk = pc.scan(Area::CrashReports).rule("win.crashdump");
            assert_eq!(junk.group, Group::Junk);
            assert_eq!((junk.guard.min_age_days, junk.guard.unreferenced), (30, true));
            doubt(&mut pc);
            let found = pc.scan(Area::CrashReports).rule("win.crashdump");
            assert_eq!(found.group, Group::Review, "{index}");
        }
    }
}
