use tete_core::{Drawing, DrawingKind, Lang, Phrase};

use super::files;

pub const HINT: Phrase =
    Phrase::new("Gõ tên, thư mục, revit hoặc 2024", "Type a name, a folder, revit or 2024");
pub const YOURS: Phrase = Phrase::new("Của bạn", "Yours");
pub const SAMPLES: Phrase = Phrase::new("File mẫu", "Samples");
pub const SAVED_IN: Phrase = Phrase::new("lưu bằng", "saved in");
pub const MODIFIED: Phrase = Phrase::new("ngày sửa", "modified");
pub const LOOKING: Phrase = Phrase::new("Đang tìm bản vẽ trên máy…", "Looking for drawings on this PC…");
pub const NONE_OF_YOURS: Phrase = Phrase::new(
    "Chưa thấy bản vẽ nào của bạn trên máy này. Bấm R để tìm lại.",
    "No drawings of yours on this PC yet. Press R to look again.",
);
pub const NO_SAMPLES: Phrase =
    Phrase::new("Không thấy file mẫu nào của Autodesk trên máy này.", "No Autodesk sample files on this PC.");
pub const ONLY_SAMPLES: Phrase = Phrase::new(
    "Chưa thấy bản vẽ của bạn, đây là file mẫu của Autodesk",
    "None of yours yet, so these are Autodesk samples",
);
pub const NO_PREVIEW: Phrase = Phrase::new("Không có ảnh xem trước", "No preview");
pub const READING: Phrase = Phrase::new("Đang đọc ảnh xem trước…", "Reading the preview…");
pub const RELEASE: Phrase = Phrase::new("Lưu bằng", "Saved in");
pub const SIZE: Phrase = Phrase::new("Dung lượng", "Size");
pub const FOLDER: Phrase = Phrase::new("Thư mục", "Folder");
pub const BACKUPS: Phrase = Phrase::new("Bản lưu cũ", "Backups");
pub const UNKNOWN: Phrase = Phrase::new("không rõ", "unknown");
pub const EMPTY_SHEET: Phrase =
    Phrase::new("Chọn một bản vẽ để xem trước.", "Pick a drawing to see it here.");

pub fn count(l: Lang, shown: usize, searching: bool) -> String {
    let files = files(l, shown as u64);
    if searching { format!("{files}, {}", l.pick("đang tìm", "looking")) } else { files }
}

pub fn no_match(l: Lang, query: &str) -> String {
    l.pick(
        format!("Không có bản vẽ nào khớp với “{query}”. Esc để xóa ô tìm."),
        format!("No drawing matches “{query}”. Esc clears the search."),
    )
}

pub const fn kind(kind: DrawingKind) -> &'static str {
    match kind {
        DrawingKind::Revit => "RVT",
        DrawingKind::AutoCad => "DWG",
    }
}

/// For the column in the list.
pub fn release(l: Lang, file: &Drawing) -> String {
    match (file.kind, file.release) {
        (_, None) => UNKNOWN.get(l).to_owned(),
        (DrawingKind::Revit, Some(year)) => format!("Revit {year}"),
        (DrawingKind::AutoCad, Some(year)) => format!("CAD {year}"),
    }
}

pub fn long_release(l: Lang, file: &Drawing) -> String {
    match (file.kind, file.release) {
        (DrawingKind::AutoCad, Some(year)) => {
            l.pick(format!("định dạng AutoCAD {year}"), format!("AutoCAD format {year}"))
        }
        _ => release(l, file),
    }
}

pub fn backups(l: Lang, count: u32) -> String {
    l.pick(
        format!("{count} bản, xem ở mục Dọn dẹp"),
        if count == 1 { "1 copy, see Cleanup".to_owned() } else { format!("{count} copies, see Cleanup") },
    )
}

pub fn outgrown(l: Lang, old: u16, new: u16) -> String {
    l.pick(
        format!("Lưu bằng Revit {new} thì bản {old} không mở lại được."),
        format!("Once saved in Revit {new} it will not open in {old} again."),
    )
}
