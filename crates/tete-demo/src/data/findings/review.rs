//! Things that could go, at a price the user has to weigh.

use tete_core::{Area, Group, Guard, Phrase};

use super::{Spec, Way, no, yes};

pub(super) fn specs() -> Vec<Spec> {
    vec![
        autodesk_installers(),
        repair_sources(),
        revit_backups(),
        used_installers(),
        duplicates(),
        leftovers(),
    ]
}

fn autodesk_installers() -> Spec {
    Spec {
        id: "adsk",
        rule: "autodesk-installers",
        area: Area::Autodesk,
        group: Group::Review,
        name: Phrase::new("Bộ cài Autodesk còn lại", "Leftover Autodesk installers"),
        reason: Phrase::new("cần khi sửa Revit", "Revit repairs need it"),
        about: Phrase::new(
            "File giải nén khi cài Revit 2027 và AutoCAD 2027.",
            "Files unpacked when Revit 2027 and AutoCAD 2027 were installed.",
        ),
        evidence: vec![
            yes("Revit và AutoCAD đã cài xong", "Revit and AutoCAD are installed"),
            no("Sửa hoặc cài thêm phần có thể cần tới", "May be needed to repair or add parts"),
        ],
        outcome: Phrase::new(
            "Revit, AutoCAD vẫn chạy. Muốn sửa hoặc cài thêm thì phải tải lại.",
            "Revit and AutoCAD still run. To repair them, you would have to download this again.",
        ),
        mib: 14753,
        files: 508,
        largest: &[("WI", 12390)],
        folder: r"C:\Autodesk",
        way: Way::Recycle(&[("WI", 12390, 442), ("Revit_2027_Setup", 2363, 66)]),
        days: 170,
        guard: Guard { no_installer: true, ..Guard::default() },
    }
}

fn repair_sources() -> Spec {
    Spec {
        id: "src",
        rule: "repair-sources",
        area: Area::Temp,
        group: Group::Review,
        name: Phrase::new("Nguồn tự sửa của Revit, CAD", "Revit and CAD repair files"),
        reason: Phrase::new("Revit cần để tự sửa", "Revit repairs need it"),
        about: Phrase::new(
            "Hai thư mục tạm mà Revit và AutoCAD ghi nhớ làm nguồn cài đặt.",
            "Two temporary folders that Revit and AutoCAD remember as their install source.",
        ),
        evidence: vec![
            yes("Revit và AutoCAD vẫn chạy khi thiếu nó", "Revit and AutoCAD run without it"),
            no("Revit và AutoCAD còn trỏ tới đây", "Revit and AutoCAD still point here"),
        ],
        outcome: Phrase::new(
            "Lần sau sửa hoặc cập nhật, Revit có thể đòi lại file gốc.",
            "The next repair or update may ask for the original files.",
        ),
        mib: 10800,
        files: 0,
        largest: &[("{1A2B3C4D…}, Revit", 7100), ("{5E6F7A8B…}, AutoCAD", 3700)],
        folder: r"C:\Users\an\AppData\Local\Temp",
        way: Way::Recycle(&[
            ("{1A2B3C4D-7E90-4F21-9B3C-5D6E7F8A9B0C}", 7100, 2300),
            ("{5E6F7A8B-1C2D-4E3F-8A9B-0C1D2E3F4A5B}", 3700, 1100),
        ]),
        days: 170,
        guard: Guard { no_installer: true, ..Guard::default() },
    }
}

fn revit_backups() -> Spec {
    Spec {
        id: "bak",
        rule: "revit-backups",
        area: Area::Autodesk,
        group: Group::Review,
        name: Phrase::new("Bản lưu cũ của Revit", "Old Revit backups"),
        reason: Phrase::new("bản chính mới hơn", "main file is newer"),
        about: Phrase::new(
            "Revit tự để lại .0001.rvt, .0002.rvt mỗi lần lưu.",
            "Each time you save, Revit leaves a copy such as .0001.rvt or .0002.rvt.",
        ),
        evidence: vec![
            yes("Bản chính còn đó và mới hơn", "The main file is there and newer"),
            yes("Đã mở thử bản chính, không lỗi", "The main file opened fine in a test"),
            no("Có thể bạn muốn quay lại bản cũ", "You may want an older version back"),
        ],
        outcome: Phrase::new("Bản chính giữ nguyên.", "The main file stays as it is."),
        mib: 4630,
        files: 38,
        largest: &[("Đồ án BTCT 2.0007.rvt", 188), ("Đồ án BTCT 2.0006.rvt", 186)],
        folder: r"D:\Đồ án\BTCT 2",
        way: Way::Recycle(&[
            ("Đồ án BTCT 2.0007.rvt", 188, 1),
            ("Đồ án BTCT 2.0006.rvt", 186, 1),
            ("Đồ án BTCT 2_backup", 4256, 36),
        ]),
        days: 2,
        guard: Guard { owners: vec!["revit.exe"], ..Guard::default() },
    }
}

fn used_installers() -> Spec {
    Spec {
        id: "inst",
        rule: "used-installers",
        area: Area::Downloads,
        group: Group::Review,
        name: Phrase::new("Bộ cài trong Downloads", "Installers in Downloads"),
        reason: Phrase::new("phần mềm đã cài rồi", "already installed"),
        about: Phrase::new(
            "File .exe và .msi đã chạy xong.",
            ".exe and .msi files that have already been run.",
        ),
        evidence: vec![
            yes("Phần mềm tương ứng đang có trên máy", "The apps they install are on this PC"),
            no("Muốn cài lại phải tải lại", "Reinstalling means downloading again"),
        ],
        outcome: Phrase::new("Phần mềm đã cài vẫn chạy.", "The installed apps still run."),
        mib: 6310,
        files: 11,
        largest: &[("SketchUp-2027.exe", 1240), ("ETABS_22.exe", 980)],
        folder: r"C:\Users\an\Downloads",
        way: Way::Recycle(&[
            ("SketchUp-2027.exe", 1240, 1),
            ("ETABS_22.exe", 980, 1),
            ("Revit_Content_2027.exe", 1650, 1),
            ("AutoCAD_2027_Setup.exe", 1120, 1),
            ("Lumion_Student.exe", 760, 1),
            ("SAP2000_v26.exe", 310, 1),
            ("NVIDIA_App.exe", 110, 1),
            ("ZaloSetup.exe", 82, 1),
            ("ChromeSetup.msi", 32, 1),
            ("7zip.msi", 16, 1),
            ("UniKeySetup.exe", 10, 1),
        ]),
        days: 60,
        guard: Guard { min_age_days: 7, no_installer: true, ..Guard::default() },
    }
}

fn duplicates() -> Spec {
    Spec {
        id: "dup",
        rule: "duplicate-files",
        area: Area::Duplicates,
        group: Group::Review,
        name: Phrase::new("File trùng nhau", "Duplicate files"),
        reason: Phrase::new("giống hệt nhau", "exact copies"),
        about: Phrase::new("Cùng một file nằm ở nhiều nơi.", "The same file, saved in more than one place."),
        evidence: vec![
            yes("Nội dung giống hệt nhau", "The contents are exactly the same"),
            yes("Luôn giữ lại một bản", "One copy is always kept"),
            no("Bạn nên xem giữ bản nào", "Check which copy you want to keep"),
        ],
        outcome: Phrase::new("Còn đúng một bản.", "Exactly one copy is left."),
        mib: 1180,
        files: 23,
        largest: &[("Bài giảng tuần 4.mp4", 420)],
        folder: r"C:\Users\an",
        way: Way::Recycle(&[
            (r"Downloads\Bài giảng tuần 4.mp4", 420, 1),
            (r"Downloads\Ảnh công trường", 610, 20),
            (r"Documents\TCVN", 150, 2),
        ]),
        days: 25,
        guard: Guard::default(),
    }
}

fn leftovers() -> Spec {
    Spec {
        id: "gone",
        rule: "app-leftovers",
        area: Area::Leftovers,
        group: Group::Review,
        name: Phrase::new("Thư mục của ứng dụng đã gỡ", "Folders of uninstalled apps"),
        reason: Phrase::new("không còn trong máy", "no longer on this PC"),
        about: Phrase::new(
            "Thiết lập cũ của ứng dụng bạn đã gỡ.",
            "Old settings from apps you have uninstalled.",
        ),
        evidence: vec![
            yes("Ứng dụng không còn trong danh sách cài", "No longer on the installed apps list"),
            no("Cài lại thì không còn thiết lập cũ", "Old settings are gone if you reinstall"),
        ],
        outcome: Phrase::new("Không ảnh hưởng ứng dụng khác.", "Other apps are not affected."),
        mib: 740,
        files: 96,
        largest: &[("Garena", 410)],
        folder: r"C:\Users\an\AppData",
        way: Way::Recycle(&[(r"Local\Garena", 410, 58), (r"Roaming\Zoom", 330, 38)]),
        days: 90,
        guard: Guard { unreferenced: true, ..Guard::default() },
    }
}
