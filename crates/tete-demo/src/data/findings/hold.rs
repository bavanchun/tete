//! What is left alone, and why.

use tete_core::{Area, Group, Guard, Phrase};

use super::{Spec, Way, no, yes};

pub(super) fn specs() -> Vec<Spec> {
    vec![windows_update(), brave_cache(), revit_cache()]
}

fn windows_update() -> Spec {
    Spec {
        id: "wu",
        rule: "windows-update",
        area: Area::WindowsUpdate,
        group: Group::Hold,
        name: Phrase::new("File của Windows Update", "Windows Update files"),
        reason: Phrase::new("Windows tự dọn", "Windows cleans it up"),
        about: Phrase::new("Bản cập nhật Windows đã tải về.", "Windows updates that have been downloaded."),
        evidence: vec![no("Thuộc thư mục Windows, Tê Tê để yên", "In the Windows folder, so left alone")],
        outcome: Phrase::new(
            "Windows tự dọn khi không cần nữa.",
            "Windows cleans it up when it's no longer needed.",
        ),
        mib: 4120,
        files: 88,
        largest: &[],
        folder: r"C:\Windows\SoftwareDistribution\Download",
        way: Way::Leave,
        days: 6,
        guard: Guard::default(),
    }
}

fn brave_cache() -> Spec {
    Spec {
        id: "brave",
        rule: "browser-cache",
        area: Area::Browsers,
        group: Group::Hold,
        name: Phrase::new("Bộ nhớ đệm của Brave", "Brave cache"),
        reason: Phrase::new("Brave đang mở", "Brave is open"),
        about: Phrase::new(
            "Hình ảnh và mã trang web Brave lưu lại.",
            "Images and web page code Brave keeps.",
        ),
        evidence: vec![
            yes("Brave tự tạo lại khi cần", "Brave rebuilds it when needed"),
            no("Brave đang mở, dọn lúc này dễ lỗi", "Cleaning with Brave open may go wrong"),
        ],
        outcome: Phrase::new(
            "Đóng Brave rồi bấm R, mục này sẽ sang nhóm Bộ nhớ đệm.",
            "Close Brave, then press R and this moves to Caches.",
        ),
        mib: 2140,
        files: 9120,
        largest: &[("Cache_Data", 1800)],
        folder: r"C:\Users\an\AppData\Local\BraveSoftware\Brave-Browser\User Data\Default\Cache",
        way: Way::Leave,
        days: 0,
        guard: Guard { owners: vec!["brave.exe"], ..Guard::default() },
    }
}

fn revit_cache() -> Spec {
    Spec {
        id: "rvt",
        rule: "revit-cache",
        area: Area::Autodesk,
        group: Group::Hold,
        name: Phrase::new("Bộ nhớ đệm của Revit", "Revit cache"),
        reason: Phrase::new("Revit đang mở", "Revit is open"),
        about: Phrase::new(
            "Phần model Revit giữ để mở nhanh.",
            "Parts of your models Revit keeps so they open faster.",
        ),
        evidence: vec![
            no("Revit đang mở", "Revit is open"),
            no("Có thể chứa phần chưa đồng bộ", "May hold changes not yet synced"),
        ],
        outcome: Phrase::new("Đồng bộ rồi đóng Revit, sau đó bấm R.", "Sync, close Revit, then press R."),
        mib: 1380,
        files: 240,
        largest: &[],
        folder: r"C:\Users\an\AppData\Local\Autodesk\Revit\Autodesk Revit 2027\CollaborationCache",
        way: Way::Leave,
        days: 0,
        guard: Guard { owners: vec!["revit.exe"], ..Guard::default() },
    }
}
