use chrono::{DateTime, Local};
use tete_core::{Lang, Phrase, Record, RecordKind, RecordState};

use super::{SYSTEM, items};
use crate::state::cleaning::{Cleaning, Stage, count_of};
use crate::state::overlay::Question;

pub const KEEP_APP: Phrase = Phrase::new("Giữ lại", "Keep it");
pub const OPEN_UNINSTALLER: Phrase = Phrase::new("Mở trình gỡ", "Open the uninstaller");
pub const GO_BACK: Phrase = Phrase::new("Quay lại", "Go back");
pub const OPEN_ANYWAY: Phrase = Phrase::new("Vẫn mở", "Open anyway");
pub const MOVE_TO_BIN: Phrase = Phrase::new("Chuyển vào Thùng rác", "Move to the Recycle Bin");
pub const LEAVE_THERE: Phrase = Phrase::new("Để đó", "Leave it there");
pub const PUT_BACK: Phrase = Phrase::new("Lấy lại", "Put back");
pub const DELETE: Phrase = Phrase::new("Xóa hẳn", "Delete for good");
pub const KEEP_THEM: Phrase = Phrase::new("Không xóa", "Keep them");
pub const DELETE_NOW: Phrase = Phrase::new("Xóa hẳn, không lấy lại", "Delete, no way back");
pub const TO_HEALTH: Phrase = Phrase::new("Về Sức khỏe", "Back to Health");
pub const STAY: Phrase = Phrase::new("Ở lại đây", "Stay here");
pub const CLOSE: Phrase = Phrase::new("Đóng", "Close");

pub const LOG: Phrase = Phrase::new("Nhật ký", "Log");
pub const LOG_EMPTY: Phrase = Phrase::new(
    "Chưa làm gì cả. Mọi thay đổi sẽ được ghi ở đây.",
    "Nothing done yet. Every change is written here.",
);
pub const UNDO_LINE: Phrase = Phrase::new("lấy lại dòng đang chọn", "undo the selected line");
pub const CLOSE_LOG: Phrase = Phrase::new("đóng", "close");

/// Stands for a cleaning whose findings are no longer known by name.
pub fn cleaned_on(at: DateTime<Local>) -> Phrase {
    Phrase::with(|l| {
        let (date, time) = (l.date(at), l.time(at));
        l.pick(format!("Lần dọn {date}, {time}"), format!("Cleared {date}, {time}"))
    })
}

pub fn title(l: Lang, cleaning: &Cleaning) -> String {
    match &cleaning.stage {
        Stage::Ask(findings) => {
            let items = items(l, findings.len() as u64);
            l.pick(format!("Chuyển {items} vào Thùng rác?"), format!("Move {items} to the Recycle Bin?"))
        }
        Stage::Running { stopping: false, .. } => {
            l.pick("Đang chuyển vào Thùng rác", "Moving to the Recycle Bin").to_owned()
        }
        Stage::Running { stopping: true, .. } => l.pick("Đang dừng lại", "Stopping").to_owned(),
        Stage::Moved(outcome) if outcome.record.is_none() => {
            l.pick("Chưa chuyển được mục nào", "Nothing could be moved").to_owned()
        }
        Stage::Moved(outcome) => {
            let size = l.size(outcome.bytes);
            l.pick(format!("{size} đang nằm trong Thùng rác"), format!("{size} is in the Recycle Bin"))
        }
        Stage::Undoing(_) => l.pick("Đang lấy lại", "Putting everything back").to_owned(),
        Stage::Sure { doomed, .. } => {
            let items = items(l, doomed.count);
            l.pick(format!("Xóa hẳn {items} này?"), format!("Delete {items} for good?"))
        }
        Stage::Purging { .. } => l.pick("Đang xóa hẳn", "Deleting for good").to_owned(),
        Stage::Purged { bytes: 0, .. } => {
            l.pick("Chưa xóa được mục nào", "Nothing could be deleted").to_owned()
        }
        Stage::Purged { bytes, .. } => {
            let size = l.size(*bytes);
            l.pick(format!("Đã xóa hẳn {size}"), format!("{size} deleted for good"))
        }
    }
}

/// The sentence below the lane. `free` is the space on the system drive, with
/// its name.
pub fn remark(l: Lang, cleaning: &Cleaning, free: Option<(&str, u64)>) -> String {
    match &cleaning.stage {
        Stage::Ask(_) => l
            .pick(
                "Đổi ý thì bấm U để lấy lại. Ổ đĩa chỉ rộng ra sau khi bạn xóa hẳn.",
                "Press U to put it back. The drive only gains space once you delete it for good.",
            )
            .to_owned(),
        Stage::Running { stopping: false, .. } => {
            l.pick("Esc để dừng sau mục này.", "Esc stops after this item.").to_owned()
        }
        Stage::Running { stopping: true, .. } => {
            l.pick("Xong mục đang chuyển là dừng.", "It ends as soon as the current item is done.").to_owned()
        }
        Stage::Moved(outcome) if outcome.record.is_none() => l
            .pick(
                "Mọi thứ vẫn ở chỗ cũ, lý do ghi trên từng dòng.",
                "Everything is where it was. Each line says why.",
            )
            .to_owned(),
        Stage::Moved(outcome) => {
            let nothing_lost = l.pick(
                "Chưa mất gì cả. Ổ đĩa chỉ rộng ra khi bạn xóa hẳn.",
                "Nothing is lost yet. The drive gains space once you delete it for good.",
            );
            if outcome.kept.is_empty() {
                return nothing_lost.to_owned();
            }
            let kept = items(l, outcome.kept.len() as u64);
            l.pick(format!("{kept} giữ nguyên. {nothing_lost}"), format!("{kept} stayed. {nothing_lost}"))
        }
        Stage::Undoing(_) => {
            l.pick("Mọi thứ đang về chỗ cũ.", "Everything goes back to where it was.").to_owned()
        }
        Stage::Sure { .. } => l
            .pick(
                "Không lấy lại được nữa. File khác trong Thùng rác vẫn còn nguyên.",
                "This cannot be undone. Other files in the bin stay as they are.",
            )
            .to_owned(),
        Stage::Purging { .. } => l
            .pick("Chỉ xóa những gì Tê Tê đã chuyển vào.", "Only what Tê Tê moved there is deleted.")
            .to_owned(),
        Stage::Purged { failed, .. } => purged(l, *failed, free),
    }
}

fn purged(l: Lang, failed: u32, free: Option<(&str, u64)>) -> String {
    let mut parts = Vec::new();
    if failed > 0 {
        let items = items(l, u64::from(failed));
        parts.push(l.pick(
            format!("{items} chưa xóa xong, hãy xem lại Thùng rác."),
            format!("{items} could not be confirmed as deleted. Check the Recycle Bin."),
        ));
    }
    if let Some((drive, free)) = free {
        let free = l.gigabytes(free, 1);
        parts.push(
            l.pick(format!("{drive} còn trống {free} GB."), format!("{drive} now has {free} GB free.")),
        );
    }
    if parts.is_empty() {
        parts.push(l.pick("Ổ đĩa đã rộng ra.", "The drive gained the space.").to_owned());
    }
    parts.join(" ")
}

pub fn and_more(l: Lang, count: usize) -> String {
    l.pick(format!("và {count} mục nữa"), format!("and {count} more"))
}

pub fn question(l: Lang, question: &Question) -> (String, String) {
    match question {
        Question::Uninstall { name, .. } => (
            l.pick(format!("Gỡ {}?", name.get(l)), format!("Remove {}?", name.get(l))),
            l.pick(
                format!(
                    "Tê Tê mở trang gỡ ứng dụng của {SYSTEM}. Gỡ xong không hoàn tác được, muốn dùng lại phải cài lại."
                ),
                format!(
                    "Tê Tê opens the {SYSTEM} page that uninstalls apps. This cannot be undone: to use it again you would have to reinstall it."
                ),
            ),
        ),
        Question::OpenOlder { old, new, .. } => (
            l.pick(
                format!("Mở file Revit {old} bằng Revit {new}?"),
                format!("Open a Revit {old} file in Revit {new}?"),
            ),
            l.pick(
                format!(
                    "Mở để xem thì không sao. Nhưng nếu bấm lưu, file sẽ lên bản {new} và máy dùng Revit {old} không mở lại được. Làm nhóm thì nên giữ một bản sao."
                ),
                format!(
                    "Looking is fine. But if you save, the file becomes {new} and Revit {old} can no longer open it. For group work, keep a copy."
                ),
            ),
        ),
    }
}

pub fn record(l: Lang, record: &Record) -> String {
    match &record.kind {
        RecordKind::Recycled { bytes, .. } => {
            let (items, size) = (items(l, count_of(record)), l.size(*bytes));
            l.pick(
                format!("Chuyển {items} vào Thùng rác, {size}"),
                format!("Moved {items} to the Recycle Bin, {size}"),
            )
        }
        RecordKind::Purged { items: count, bytes } => {
            let (items, size) = (items(l, u64::from(*count)), l.size(*bytes));
            l.pick(format!("Xóa hẳn {items}, {size}"), format!("Deleted {items} for good, {size}"))
        }
        RecordKind::Startup { name, enabled: true, .. } => {
            l.pick(format!("Bật {name} khi mở máy"), format!("Let {name} start with the PC"))
        }
        RecordKind::Startup { name, enabled: false, .. } => {
            l.pick(format!("Tắt {name} khi mở máy"), format!("Stopped {name} from starting with the PC"))
        }
        RecordKind::Pinned { name, pinned: true } => l.pick(format!("Ghim {name}"), format!("Pinned {name}")),
        RecordKind::Pinned { name, pinned: false } => {
            l.pick(format!("Bỏ ghim {name}"), format!("Unpinned {name}"))
        }
    }
}

pub const fn record_state(record: &Record) -> Phrase {
    match (record.state, &record.kind) {
        (RecordState::Open, _) => Phrase::new("lấy lại được", "can be undone"),
        (RecordState::Undone, _) => Phrase::new("đã lấy lại", "undone"),
        (RecordState::Final, RecordKind::Recycled { .. }) => Phrase::new("đã rời Thùng rác", "left the bin"),
        (RecordState::Final, RecordKind::Purged { .. }) => Phrase::new("đã xóa hẳn", "deleted for good"),
        (RecordState::Final, _) => Phrase::new("không đổi được nữa", "final"),
    }
}
