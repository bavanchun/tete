//! Short messages above the key hints.

use tete_core::Phrase;

use super::{SYSTEM, items};

pub const NOTHING_MOVED: Phrase = Phrase::new("Đã dừng, chưa chuyển mục nào", "Stopped. Nothing was moved");
pub const NOTHING_TO_UNDO: Phrase = Phrase::new("Chưa có gì để lấy lại", "Nothing to undo yet");
pub const UNDOING: Phrase = Phrase::new("Đang lấy lại…", "Undoing…");
pub const STILL: Phrase = Phrase::new("Cảnh đứng yên", "Scenery is still");
pub const MOVING: Phrase = Phrase::new("Cảnh chuyển động lại", "Scenery is moving again");
pub const CHECKING: Phrase = Phrase::new("Đang xem lại máy", "Checking the PC again");
pub const GOING_ON: Phrase = Phrase::new("Đang xem tiếp", "Going on with the check");
pub const ALREADY_CHECKING: Phrase = Phrase::new("Tê Tê đang xem máy rồi", "Already checking the PC");
pub const PRESS_Q: Phrase = Phrase::new("Bấm Q để thoát", "Press Q to quit");
pub const WAIT: Phrase = Phrase::new(
    "Đợi xem xong rồi dọn, hoặc bấm Esc để dừng xem",
    "Wait for the check to finish, or press Esc to stop it",
);
pub const NOTHING_TICKED: Phrase = Phrase::new("Chưa đánh dấu mục nào để dọn", "Nothing is ticked yet");
pub const GROUP_ON_HOLD: Phrase =
    Phrase::new("Nhóm này Tê Tê không đụng tới", "Tê Tê leaves this group alone");
pub const ONE_BY_ONE: Phrase = Phrase::new("Nhóm này phải chọn từng mục một", "Tick these one at a time");
pub const GROUP_EMPTY: Phrase =
    Phrase::new("Nhóm này không có gì để đánh dấu", "Nothing to tick in this group");
pub const APPS_ONE_BY_ONE: Phrase =
    Phrase::new("Ứng dụng thì gỡ từng cái, bấm Enter", "Apps are uninstalled one at a time, press Enter");
pub const NOT_IN_PLACE: Phrase = Phrase::new("Mục này đã dọn rồi", "This one has been cleared already");
pub const BIN_EMPTY: Phrase =
    Phrase::new("Thùng rác của Tê Tê đang trống", "Nothing of ours is in the Recycle Bin");
pub const NO_FOLDER: Phrase =
    Phrase::new("Mục này không nằm trong một thư mục riêng", "This one has no folder of its own");
pub const OPENING_FOLDER: Phrase = Phrase::new("Đang mở thư mục", "Opening the folder");

pub fn system_page() -> Phrase {
    Phrase::with(|l| l.pick(format!("Đã mở trang cài đặt của {SYSTEM}"), format!("Opened {SYSTEM} settings")))
}

/// Why a finding on hold cannot be ticked.
pub fn on_hold(name: &Phrase, reason: &Phrase) -> Phrase {
    Phrase::with(|l| format!("{}: {}", name.get(l), reason.get(l)))
}

pub fn moved(count: usize, bytes: u64) -> Phrase {
    Phrase::with(|l| {
        let (items, size) = (items(l, count as u64), l.size(bytes));
        l.pick(
            format!("Đã chuyển {items} vào Thùng rác, {size}. U để lấy lại"),
            format!("Moved {items} to the Recycle Bin, {size}. U to put back"),
        )
    })
}

pub fn restored(count: u32, lost: u32) -> Phrase {
    Phrase::with(|l| {
        let (back, lost_items) = (items(l, u64::from(count)), items(l, u64::from(lost)));
        match (count, lost) {
            (_, 0) => l.pick(format!("Đã lấy lại {back}"), format!("Put back {back}")),
            (0, _) => l
                .pick("Không còn gì trong Thùng rác để lấy lại", "Nothing left in the bin to put back")
                .to_owned(),
            _ => l.pick(
                format!("Đã lấy lại {back}, {lost_items} không còn trong Thùng rác. R để xem lại máy"),
                format!("Put back {back}, {lost_items} no longer in the bin. R to check again"),
            ),
        }
    })
}

pub fn purged(bytes: u64) -> Phrase {
    Phrase::with(|l| {
        let size = l.size(bytes);
        l.pick(format!("Đã xóa hẳn {size}"), format!("Deleted {size} for good"))
    })
}

pub fn startup_undone(name: &str) -> Phrase {
    Phrase::with(|l| l.pick(format!("{name} đã về như cũ"), format!("{name} is back as it was")))
}

pub fn pin_undone(name: &str, pinned: bool) -> Phrase {
    Phrase::with(|l| {
        if pinned {
            l.pick(format!("Đã ghim lại {name}"), format!("{name} is pinned again"))
        } else {
            l.pick(format!("Đã bỏ ghim {name}"), format!("{name} is unpinned"))
        }
    })
}

pub fn same_name(name: &str) -> Phrase {
    Phrase::with(|l| {
        l.pick(
            format!("Có nhiều mục tên {name}. Bấm P trên mục muốn đổi"),
            format!("Several entries are named {name}. Press P on the one you mean"),
        )
    })
}

pub fn switched(name: &str, on: bool) -> Phrase {
    Phrase::with(|l| {
        let (vi, en) = if on { ("bật", "on") } else { ("tắt", "off") };
        l.pick(
            format!("Đã {vi} {name}, áp dụng từ lần mở máy sau. U để hoàn tác"),
            format!("{name} is {en} from the next start. U to undo"),
        )
    })
}

pub fn pin_protects(name: &str) -> Phrase {
    Phrase::with(|l| {
        l.pick(
            format!("{name} đang được ghim. Bấm P để bỏ ghim trước"),
            format!("{name} is pinned. Press P to unpin it first"),
        )
    })
}

pub fn pinned(name: &str, pinned: bool) -> Phrase {
    Phrase::with(|l| {
        if pinned {
            l.pick(
                format!("Đã ghim {name}, sẽ không tắt nhầm được"),
                format!("{name} is pinned and cannot be turned off by mistake"),
            )
        } else {
            l.pick(format!("Đã bỏ ghim {name}. U để hoàn tác"), format!("{name} is unpinned. U to undo"))
        }
    })
}

pub fn switched_elsewhere(name: &str) -> Phrase {
    Phrase::with(|l| {
        l.pick(
            format!("{name} thuộc cả máy. Đã mở trang của {SYSTEM} để bạn bật tắt"),
            format!("{name} belongs to the whole PC. Opened the {SYSTEM} page that switches it"),
        )
    })
}

pub fn opening(name: &str) -> Phrase {
    Phrase::with(|l| l.pick(format!("Đang mở {name}"), format!("Opening {name}")))
}
