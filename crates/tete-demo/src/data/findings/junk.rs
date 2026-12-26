//! Junk that passed every check.

use tete_core::{Area, Group, Guard, Phrase};

use super::{Spec, Way, yes};

pub(super) fn specs() -> Vec<Spec> {
    vec![nvidia_packages(), temporary_files(), crash_reports(), revit_journals()]
}

fn nvidia_packages() -> Spec {
    Spec {
        id: "nv",
        rule: "nvidia-packages",
        area: Area::Nvidia,
        group: Group::Junk,
        name: Phrase::new("Gói cập nhật NVIDIA cũ", "Old NVIDIA updates"),
        reason: Phrase::new("đã cài bản mới hơn", "newer one installed"),
        about: Phrase::new(
            "Driver NVIDIA App đã tải và cài xong.",
            "Graphics drivers NVIDIA App has downloaded and installed.",
        ),
        evidence: vec![
            yes("Bản đang chạy mới hơn các gói này", "Your current driver is newer"),
            yes("Tải về đã hơn 7 ngày", "Downloaded more than 7 days ago"),
            yes("NVIDIA App tải lại được", "NVIDIA App can download it again"),
        ],
        outcome: Phrase::new("Driver đang dùng không đổi.", "The driver you are using stays the same."),
        mib: 5820,
        files: 612,
        largest: &[("crd, driver", 5820)],
        folder: r"C:\ProgramData\NVIDIA Corporation\NVIDIA App\UpdateFramework",
        way: Way::Recycle(&[(r"ota-artifacts\grd", 3160, 330), (r"ota-artifacts\crd", 2660, 282)]),
        days: 16,
        guard: Guard { min_age_days: 7, no_installer: true, ..Guard::default() },
    }
}

fn temporary_files() -> Spec {
    Spec {
        id: "temp",
        rule: "temporary-files",
        area: Area::Temp,
        group: Group::Junk,
        name: Phrase::new("File tạm bỏ quên", "Leftover temporary files"),
        reason: Phrase::new("không đụng tới 7 ngày", "untouched for 7 days"),
        about: Phrase::new(
            "File các phần mềm bỏ lại sau khi chạy xong.",
            "Files that apps leave behind when they finish.",
        ),
        evidence: vec![
            yes("Tạo và sửa đều hơn 7 ngày trước", "Nothing new or changed in over 7 days"),
            yes("Không phần mềm nào đang dùng", "Not open in any app"),
        ],
        outcome: Phrase::new("Không có gì thay đổi khi bạn dùng máy.", "Nothing changes in everyday use."),
        mib: 3174,
        files: 2210,
        largest: &[("AcadTemp", 1210), ("wct*.tmp", 890)],
        folder: r"C:\Users\an\AppData\Local\Temp",
        way: Way::Recycle(&[
            ("AcadTemp", 1210, 96),
            ("wct4F2A.tmp", 540, 1),
            ("wct91C0.tmp", 350, 1),
            ("SketchUpTemp", 640, 1420),
            ("nsu7D3E.tmp", 434, 692),
        ]),
        days: 12,
        guard: Guard { min_age_days: 7, unreferenced: true, ..Guard::default() },
    }
}

fn crash_reports() -> Spec {
    Spec {
        id: "dump",
        rule: "crash-reports",
        area: Area::CrashReports,
        group: Group::Junk,
        name: Phrase::new("Báo cáo lỗi của ứng dụng", "App crash reports"),
        reason: Phrase::new("chỉ để gửi hãng", "only for app makers"),
        about: Phrase::new(
            "Ảnh chụp bộ nhớ khi một ứng dụng bị văng.",
            "A copy of an app's memory from the moment it crashed.",
        ),
        evidence: vec![
            yes("Ứng dụng không cần tới để chạy", "Apps don't need it to run"),
            yes("Cũ hơn 30 ngày", "More than 30 days old"),
        ],
        outcome: Phrase::new("Không có gì thay đổi khi bạn dùng máy.", "Nothing changes in everyday use."),
        mib: 1420,
        files: 38,
        largest: &[("Revit.exe.dmp", 980)],
        folder: r"C:\Users\an\AppData\Local",
        way: Way::Recycle(&[
            (r"CrashDumps\Revit.exe.dmp", 980, 1),
            (r"CrashDumps\acad.exe.dmp", 310, 1),
            (r"Microsoft\Windows\WER\ReportArchive", 130, 36),
        ]),
        days: 45,
        guard: Guard { min_age_days: 30, ..Guard::default() },
    }
}

fn revit_journals() -> Spec {
    Spec {
        id: "jrnl",
        rule: "revit-journals",
        area: Area::Autodesk,
        group: Group::Junk,
        name: Phrase::new("Nhật ký Revit cũ hơn 30 ngày", "Revit logs over 30 days old"),
        reason: Phrase::new("chỉ để chẩn đoán lỗi", "for troubleshooting"),
        about: Phrase::new(
            "Revit ghi lại từng phiên làm việc.",
            "The record Revit keeps of each work session.",
        ),
        evidence: vec![
            yes("Bản vẽ không nằm trong này", "Your drawings are not in here"),
            yes("Giữ lại nhật ký 30 ngày gần nhất", "Logs from the last 30 days are kept"),
        ],
        outcome: Phrase::new("Không ảnh hưởng bản vẽ.", "Your drawings are not affected."),
        mib: 226,
        files: 184,
        largest: &[("journal.0412.txt", 18)],
        folder: r"C:\Users\an\AppData\Local\Autodesk\Revit\Autodesk Revit 2027\Journals",
        way: Way::Recycle(&[("journal.0412.txt", 18, 1), ("journal.0398.txt", 15, 1), ("Archive", 193, 182)]),
        days: 31,
        guard: Guard { owners: vec!["revit.exe"], min_age_days: 30, ..Guard::default() },
    }
}
