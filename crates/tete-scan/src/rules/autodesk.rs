//! What Autodesk software downloads, logs and caches.

use std::path::{Path, PathBuf};

use tete_core::{Action, Area, Group, Guard, Phrase};

use super::{age_of, all, items, under};
use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::walk;
use crate::when::Age;
use crate::words;

const INSTALLER_DAYS: u32 = 7;
const JOURNAL_DAYS: u32 = 30;
const REVIT: [&str; 2] = ["revit.exe", "revitworker.exe"];

pub fn run(scan: &Scan) {
    if let Some(drive) = &scan.folders.system_drive {
        let autodesk = drive.join("Autodesk");
        report_packages(scan, &autodesk.join("WI"));
        report_updates(scan, &autodesk.join("Access"));
    }
    let releases = revit_releases(scan);
    report_journals(scan, &releases);
    report_model_caches(scan, &releases);
    report_languages(scan);
}

/// Leaves out what an installed program still points at.
fn without_sources(scan: &Scan, root: &Path, items: Vec<Item>) -> (Vec<Item>, Option<bool>) {
    let answers: Vec<Option<bool>> = items.iter().map(|item| scan.unreferenced(&item.path, root)).collect();
    let all_free = all(answers.iter().copied());
    let kept = items
        .into_iter()
        .zip(answers)
        .filter(|(_, answer)| *answer != Some(false))
        .map(|(item, _)| item)
        .collect();
    (kept, all_free)
}

/// The largest file tells more than a folder called `11789943740997960885`.
fn named_by_contents(item: Item) -> Item {
    match item.tree.parts.first().map(|part| part.name.clone()) {
        Some(name) if item.tree.parts.len() <= 2 && name.contains('.') => item.named(name),
        _ => {
            let name = words::short_guid(&item.name);
            item.named(name)
        }
    }
}

fn report_packages(scan: &Scan, root: &Path) {
    let text = Text {
        name: Phrase::new("Bộ cài Autodesk đã tải", "Autodesk install packages"),
        about: Phrase::new(
            "Gói Autodesk tải về khi cài phần mềm.",
            "Packages Autodesk downloaded to install its software.",
        ),
        reason: Phrase::new("cần khi sửa phần mềm", "repairs may need it"),
        outcome: Phrase::new(
            "Phần mềm Autodesk vẫn chạy. Muốn sửa hoặc cài thêm thì phải tải lại.",
            "Autodesk software still runs. To repair it, you would have to download this again.",
        ),
    };
    let needed = Phrase::new("Sửa hoặc cài thêm phần có thể cần tới", "May be needed to repair or add parts");
    report_downloads(scan, root, "win.autodesk.wi", text, needed);
}

fn report_updates(scan: &Scan, root: &Path) {
    let text = Text {
        name: Phrase::new("Bản cập nhật Autodesk đã tải", "Autodesk updates"),
        about: Phrase::new(
            "File cập nhật mà Autodesk Access tải về.",
            "Update files that Autodesk Access downloaded.",
        ),
        reason: Phrase::new("có thể cần khi gỡ", "uninstalling may need it"),
        outcome: Phrase::new(
            "Phần mềm vẫn chạy. Gỡ bản cập nhật có thể đòi lại file này.",
            "The software still runs. Removing an update may ask for these files.",
        ),
    };
    let needed =
        Phrase::new("Sửa hoặc gỡ bản cập nhật có thể cần tới", "May be needed to repair or remove an update");
    report_downloads(scan, root, "win.autodesk.access", text, needed);
}

fn report_downloads(scan: &Scan, root: &Path, rule: &'static str, text: Text, needed: Phrase) {
    let folders = walk::folders(scan, root);
    let (items, unreferenced) = without_sources(scan, root, items(scan, root, folders));
    let items: Vec<Item> = items.into_iter().map(named_by_contents).collect();
    let age = age_of(scan, &items, INSTALLER_DAYS);
    Case::new(rule, Area::Autodesk, Group::Review, text)
        .prove(
            unreferenced,
            words::nothing_points_here(),
            Phrase::new(
                "Autodesk còn trỏ tới một phần, phần đó được chừa ra",
                "Autodesk still points to part of it, which is left out",
            ),
        )
        .minus(needed)
        .wait_while(!age.enough(), words::waiting(age), words::then_your_call(INSTALLER_DAYS))
        .guard(Guard {
            min_age_days: INSTALLER_DAYS,
            no_installer: true,
            unreferenced: true,
            ..Guard::default()
        })
        .reveal(root)
        .close(scan, items);
}

/// `…\Autodesk\Revit\Autodesk Revit 2027` for every release that was used.
fn revit_releases(scan: &Scan) -> Vec<PathBuf> {
    let Some(local) = &scan.folders.local_data else {
        return Vec::new();
    };
    walk::children(scan, &under(local, "Autodesk/Revit"), |entry| {
        entry.is_folder() && entry.text().starts_with("Autodesk Revit ")
    })
}

/// `journal.0012.txt` and the logs of its helpers. Anything else in the
/// folder stays: models have been found there.
fn is_journal(name: &str) -> bool {
    let Some(rest) = name.to_lowercase().strip_prefix("journal.").map(str::to_owned) else {
        return false;
    };
    let Some((number, kind)) = rest.split_once('.') else {
        return false;
    };
    let numbered = number.len() >= 4 && number.chars().all(|c| c.is_ascii_digit());
    let helper = kind.strip_suffix(".log").is_some_and(|helper| {
        helper.strip_prefix("worker").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    });
    numbered && (kind == "txt" || helper)
}

fn report_journals(scan: &Scan, releases: &[PathBuf]) {
    let mut old = Vec::new();
    for release in releases {
        let folder = release.join("Journals");
        let files = walk::children(scan, &folder, |entry| {
            entry.is_file()
                && is_journal(&entry.text())
                && Age::of(entry.newest(), scan.now, JOURNAL_DAYS).enough()
        });
        old.extend(items(scan, &folder, files));
    }
    let closed = scan.closed(&REVIT);
    Case::new(
        "win.revit.journal",
        Area::Autodesk,
        Group::Junk,
        Text {
            name: Phrase::new("Nhật ký Revit cũ hơn 30 ngày", "Revit logs over 30 days old"),
            about: Phrase::new(
                "Revit ghi lại từng phiên làm việc.",
                "The record Revit keeps of each work session.",
            ),
            reason: Phrase::new("chỉ để chẩn đoán lỗi", "for troubleshooting"),
            outcome: Phrase::new("Không ảnh hưởng bản vẽ.", "Your drawings are not affected."),
        },
    )
    .plus(Phrase::new("Bản vẽ không nằm trong này", "Your drawings are not in here"))
    .plus(Phrase::new("Giữ lại nhật ký 30 ngày gần nhất", "Logs from the last 30 days are kept"))
    .prove(closed, words::is_closed("Revit"), words::is_open("Revit"))
    .wait_while(
        closed == Some(false),
        words::is_open("Revit"),
        Phrase::new("Đóng Revit rồi bấm R.", "Close Revit, then press R."),
    )
    .guard(Guard { owners: REVIT.to_vec(), min_age_days: JOURNAL_DAYS, ..Guard::default() })
    .close(scan, old);
}

fn report_model_caches(scan: &Scan, releases: &[PathBuf]) {
    let mut caches = Vec::new();
    for release in releases {
        let folder = release.join("CollaborationCache");
        caches.extend(items(scan, &folder, walk::folders(scan, &folder)));
    }
    if let Some(local) = &scan.folders.local_data {
        let revit = under(local, "Autodesk/Revit");
        caches.extend(items(scan, &revit, vec![revit.join("PacCache")]));
    }
    let programs = [REVIT[0], REVIT[1], "revitaccelerator.exe"];
    let closed = scan.closed(&programs);
    Case::new(
        "win.revit.cache",
        Area::Autodesk,
        Group::Review,
        Text {
            name: Phrase::new("Bộ nhớ đệm của Revit", "Revit cache"),
            about: Phrase::new(
                "Phần model Revit giữ để mở nhanh.",
                "Parts of your models Revit keeps so they open faster.",
            ),
            reason: Phrase::new("có thể chưa đồng bộ", "may not be synced"),
            outcome: Phrase::new(
                "Model trên Autodesk Docs phải tải lại. Phần chưa đồng bộ sẽ mất.",
                "Models on Autodesk Docs download again. Unsynced changes would be lost.",
            ),
        },
    )
    .prove(closed, words::is_closed("Revit"), words::is_open("Revit"))
    .minus(Phrase::new("Có thể chứa phần chưa đồng bộ", "May hold changes not yet synced"))
    .wait_while(
        closed == Some(false),
        words::is_open("Revit"),
        Phrase::new("Đồng bộ rồi đóng Revit, sau đó bấm R.", "Sync, close Revit, then press R."),
    )
    .guard(Guard { owners: programs.to_vec(), ..Guard::default() })
    .close(scan, caches);
}

fn report_languages(scan: &Scan) {
    let Some(data) = &scan.folders.program_data else {
        return;
    };
    let releases = walk::children(scan, &data.join("Autodesk"), |entry| {
        entry.is_folder() && entry.text().starts_with("RVT ")
    });
    for release in releases {
        report_languages_of(scan, &release);
    }
}

fn report_languages_of(scan: &Scan, release: &Path) {
    let year = words::file_name(release).replacen("RVT ", "", 1);
    let mut found = Vec::new();
    let mut has_english = false;
    for kind in ["Libraries", "Family Templates", "Templates"] {
        let root = release.join(kind);
        let folders = walk::folders(scan, &root);
        let (english, others): (Vec<_>, Vec<_>) =
            folders.into_iter().partition(|folder| words::file_name(folder).starts_with("English"));
        has_english |= !english.is_empty();
        found.extend(items(scan, &root, others));
    }
    if !has_english {
        return;
    }
    let languages = by_language(found);
    let count = languages.len();
    Case::new(
        "win.revit.language",
        Area::Autodesk,
        Group::Review,
        Text {
            name: Phrase::with(|lang| {
                lang.pick(
                    format!("Thư viện Revit {count} ngôn ngữ"),
                    format!("Revit content, {count} languages"),
                )
            }),
            about: Phrase::with(|lang| {
                lang.pick(
                    format!("Family và mẫu Revit {year} không phải tiếng Anh."),
                    format!("Revit {year} families and templates in languages other than English."),
                )
            }),
            reason: Phrase::new("gỡ bằng bộ cài Revit", "use Revit setup"),
            outcome: Phrase::new(
                "Bộ tiếng Anh giữ nguyên. Cần thì cài thêm lại được.",
                "The English set stays. You can add the others again later.",
            ),
        },
    )
    .about_one(&year)
    .plus(Phrase::new(
        "Bộ tiếng Anh vẫn còn và không tính vào đây",
        "The English set is there and not counted here",
    ))
    .minus(Phrase::new("Revit còn ghi nhớ từng thư mục này", "Revit still remembers these folders"))
    .action(Action::OpenUri("ms-settings:appsfeatures"))
    .reveal(release)
    .close(scan, languages);
}

/// One entry per language instead of three.
fn by_language(items: Vec<Item>) -> Vec<Item> {
    let mut merged: Vec<Item> = Vec::new();
    for item in items {
        match merged.iter_mut().find(|other| other.name == item.name) {
            Some(other) => other.tree.include(&item.tree),
            None => merged.push(item),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use tete_core::{Action, Area, Group};

    use super::is_journal;
    use crate::testing::{MB, Pc};

    fn packages(age: i64) -> Pc {
        let pc = Pc::new();
        pc.file("Drive/Autodesk/WI/101/pkg.a.tar", 5 * MB, age);
        pc.file("Drive/Autodesk/WI/102/Update.exe", 7 * MB, age);
        pc
    }

    #[test]
    fn install_packages_are_offered_but_never_ticked() {
        let found = packages(30).scan(Area::Autodesk).rule("win.autodesk.wi");
        assert_eq!(found.group, Group::Review);
        assert_eq!(found.targets.len(), 2);
        assert_eq!(found.largest[0].name, "Update.exe");
        assert!(found.guard.unreferenced && found.guard.no_installer);
        assert_eq!(found.guard.min_age_days, 7);
    }

    #[test]
    fn new_packages_wait() {
        let found = packages(1).scan(Area::Autodesk).rule("win.autodesk.wi");
        assert_eq!(found.group, Group::Hold);
        assert!(found.reason.vi.starts_with("chờ tới "));
        assert!(found.targets.is_empty());
    }

    #[test]
    fn a_license_manager_among_the_packages_stays() {
        let pc = packages(30);
        pc.file("Drive/Autodesk/WI/Network License Manager/x", 9 * MB, 30);
        let found = pc.scan(Area::Autodesk).rule("win.autodesk.wi");
        assert_eq!(found.targets.len(), 2);
        assert_eq!(found.bytes, 12 * MB);
    }

    #[test]
    fn an_update_that_is_an_install_source_is_left_out() {
        let mut pc = Pc::new();
        pc.file("Drive/Autodesk/Access/{A}/x64/CER/cer.msi", 5 * MB, 30);
        pc.file("Drive/Autodesk/Access/{B}/Update.exe", 7 * MB, 30);
        pc.point_at("Drive/Autodesk/Access/{A}/x64/CER");
        let found = pc.scan(Area::Autodesk).rule("win.autodesk.access");
        assert_eq!(found.bytes, 7 * MB);
        assert_eq!(found.group, Group::Review);
    }

    const REVIT: &str = "Local/Autodesk/Revit/Autodesk Revit 2027";

    #[test]
    fn old_journals_are_junk_and_everything_beside_them_is_not() {
        let pc = Pc::new();
        pc.file(&format!("{REVIT}/Journals/journal.0001.txt"), 2 * MB, 40);
        pc.file(&format!("{REVIT}/Journals/journal.0001.worker1.log"), MB, 40);
        pc.file(&format!("{REVIT}/Journals/journal.0002.txt"), 2 * MB, 20);
        pc.file(&format!("{REVIT}/Journals/Nhà.rvt"), 9 * MB, 40);
        let found = pc.scan(Area::Autodesk).rule("win.revit.journal");
        assert_eq!(found.group, Group::Junk);
        assert_eq!(found.bytes, 3 * MB);
        assert_eq!(found.targets.len(), 2);
    }

    #[test]
    fn revit_has_to_be_closed_for_its_journals_and_caches() {
        let mut pc = Pc::new();
        pc.file(&format!("{REVIT}/Journals/journal.0001.txt"), 2 * MB, 40);
        pc.file(&format!("{REVIT}/CollaborationCache/A1/x.rvt"), 5 * MB, 40);
        let found = pc.scan(Area::Autodesk);
        assert_eq!(found.rule("win.revit.cache").group, Group::Review);
        assert_eq!(
            found.rule("win.revit.cache").guard.owners,
            ["revit.exe", "revitworker.exe", "revitaccelerator.exe"]
        );
        let guard = found.rule("win.revit.journal").guard;
        assert_eq!((guard.owners, guard.min_age_days), (vec!["revit.exe", "revitworker.exe"], 30));
        pc.run("Programs/Autodesk/Revit 2027/Revit.exe");
        let found = pc.scan(Area::Autodesk);
        assert_eq!(found.rule("win.revit.journal").group, Group::Hold);
        assert_eq!(found.rule("win.revit.cache").group, Group::Hold);
    }

    #[test]
    fn not_knowing_whether_revit_runs_keeps_its_journals_out_of_junk() {
        let mut pc = Pc::new();
        pc.file(&format!("{REVIT}/Journals/journal.0001.txt"), 2 * MB, 40);
        assert_eq!(pc.scan(Area::Autodesk).rule("win.revit.journal").group, Group::Junk);
        pc.host.processes = None;
        assert_eq!(pc.scan(Area::Autodesk).rule("win.revit.journal").group, Group::Review);
    }

    #[test]
    fn only_journals_look_like_journals() {
        assert!(is_journal("journal.0003.txt"));
        assert!(is_journal("Journal.0003.worker12.log"));
        for name in [
            "journal.0003.rvt",
            "journal.txt",
            "journal.0003.worker1.rvt",
            "nhật ký.0003.txt",
            "journal.0003.worker.log",
        ] {
            assert!(!is_journal(name), "{name}");
        }
    }

    #[test]
    fn languages_are_counted_only_beside_english_and_removed_by_setup() {
        let pc = Pc::new();
        let data = "ProgramData/Autodesk/RVT 2027";
        pc.file(&format!("{data}/Libraries/German/a.rfa"), 3 * MB, 1);
        pc.file(&format!("{data}/Templates/German/a.rte"), 2 * MB, 1);
        assert!(pc.scan(Area::Autodesk).none("win.revit.language"));
        pc.file(&format!("{data}/Libraries/English/a.rfa"), 3 * MB, 1);
        let found = pc.scan(Area::Autodesk).rule("win.revit.language");
        assert_eq!(found.bytes, 5 * MB);
        assert_eq!(found.largest.len(), 1);
        assert_eq!(found.action, Action::OpenUri("ms-settings:appsfeatures"));
        assert!(!found.selectable());
    }
}
