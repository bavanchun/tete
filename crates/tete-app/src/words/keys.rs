//! Hints at the foot of the screen and the list of all keys.

use tete_core::{Lang, Phrase};

use super::{SYSTEM, items};

pub const MOVE: Phrase = Phrase::new("chọn", "move");
pub const OPEN: Phrase = Phrase::new("xem", "open");
pub const GO_ON: Phrase = Phrase::new("xem tiếp", "go on");
pub const LOG: Phrase = Phrase::new("nhật ký", "log");
pub const KEYS: Phrase = Phrase::new("phím tắt", "keys");
pub const QUIT: Phrase = Phrase::new("thoát", "quit");
pub const STOP: Phrase = Phrase::new("dừng xem", "stop checking");
pub const TICK: Phrase = Phrase::new("đánh dấu", "tick");
pub const TICK_GROUP: Phrase = Phrase::new("chọn cả nhóm", "tick the group");
pub const SHOW_THEM: Phrase = Phrase::new("mở ra", "show them");
pub const TICK_CACHES: Phrase = Phrase::new("chọn cả bộ nhớ đệm", "tick caches too");
pub const UNTICK_ALL: Phrase = Phrase::new("bỏ chọn hết", "untick all");
pub const FOLD: Phrase = Phrase::new("gập, mở", "fold");
pub const FOLDER: Phrase = Phrase::new("mở thư mục", "open folder");
pub const TURN_ON: Phrase = Phrase::new("bật", "turn on");
pub const TURN_OFF: Phrase = Phrase::new("tắt", "turn off");
pub const SYSTEM_PAGE: Phrase = Phrase::new("mở trang hệ thống", "open the system page");
pub const PIN: Phrase = Phrase::new("ghim giữ lại", "pin");
pub const UNPIN: Phrase = Phrase::new("bỏ ghim", "unpin");
pub const UNDO: Phrase = Phrase::new("hoàn tác", "undo");
pub const FIND: Phrase = Phrase::new("tìm", "find");
pub const CLEAR_SEARCH: Phrase = Phrase::new("xóa ô tìm", "clear search");
pub const OPEN_FILE: Phrase = Phrase::new("mở file", "open file");
pub const SHELVES: Phrase = Phrase::new("của bạn, file mẫu", "yours, samples");
pub const DELETE: Phrase = Phrase::new("xóa hẳn", "delete for good");
pub const PUT_BACK: Phrase = Phrase::new("lấy lại", "put back");
pub const CHECK_AGAIN: Phrase = Phrase::new("xem lại máy", "check again");

pub const HELP: Phrase = Phrase::new("Phím tắt", "Keys");
/// Each language is offered in its own words, whichever one is on.
pub const LANGUAGES: &str = "English / Tiếng Việt";

pub const ALL: [(&str, Phrase); 10] = [
    ("1 2 3 4", Phrase::new("đổi màn hình, hoặc Tab", "switch screens, or Tab")),
    ("↑ ↓", Phrase::new("chọn dòng", "move between rows")),
    ("← →", Phrase::new("gập, mở nhóm, đổi lựa chọn", "fold a group, change a choice")),
    ("Space", Phrase::new("đánh dấu, bật hoặc tắt", "tick, turn on or off")),
    ("Enter", Phrase::new("làm việc ghi ở chân màn hình", "do what the bottom line says")),
    ("U", Phrase::new("lấy lại việc vừa làm", "undo the last thing")),
    ("N", Phrase::new("nhật ký những gì đã làm", "log of everything done")),
    ("R", Phrase::new("xem lại máy từ đầu", "check the PC again")),
    ("/", Phrase::new("tìm bản vẽ", "find a drawing")),
    ("Q", QUIT),
];
pub const KEEP_STILL: Phrase = Phrase::new("cho cảnh đứng yên", "keep the scenery still");
pub const LET_MOVE: Phrase =
    Phrase::new("cảnh đang đứng yên, bật cho động", "scenery is still, set it moving");

/// The other language, named in that language.
pub fn other_language(l: Lang) -> &'static str {
    l.pick("English", "Tiếng Việt")
}

/// The size is only told where there is room for it.
pub fn clear(l: Lang, count: usize, bytes: Option<u64>) -> String {
    let items = items(l, count as u64);
    let size = bytes.map(|b| format!(", {}", l.size(b))).unwrap_or_default();
    l.pick(format!("dọn {items}{size}"), format!("clear {items}{size}"))
}

pub fn uninstall(l: Lang) -> String {
    l.pick(format!("gỡ bằng {SYSTEM}"), format!("uninstall with {SYSTEM}"))
}
