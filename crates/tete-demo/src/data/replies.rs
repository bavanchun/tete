//! What the invented PC says when it cannot or will not do something.

use tete_core::Phrase;

pub const IN_USE: Phrase = Phrase::new("đang được dùng, giữ nguyên", "in use, left in place");
pub const NOT_THERE: Phrase = Phrase::new("không còn ở chỗ cũ", "no longer there");
pub const LEFT_ALONE: Phrase = Phrase::new("Tê Tê không đụng tới", "Tê Tê leaves this alone");

pub const OPENS_NO_FILE: Phrase = Phrase::new(
    "Đây là bản chạy thử nên không mở file thật nào",
    "This is the demo, so no real file is opened",
);
pub const SHOWS_NO_FOLDER: Phrase = Phrase::new(
    "Đây là bản chạy thử nên không mở thư mục thật nào",
    "This is the demo, so no real folder is opened",
);
pub const OPENS_NO_SETTINGS: Phrase = Phrase::new(
    "Đây là bản chạy thử nên không mở cài đặt của máy",
    "This is the demo, so your PC settings stay closed",
);

pub const WHOLE_PC: Phrase = Phrase::new(
    "Mục này đổi trong phần cài đặt của Windows",
    "This one is changed on the Windows settings page",
);
pub const NOT_UNDOABLE: Phrase =
    Phrase::new("Việc này không lấy lại được nữa", "This can no longer be undone");
pub const NOT_IN_BIN: Phrase =
    Phrase::new("Không còn gì của việc này trong Thùng rác", "Nothing from this is left in the Recycle Bin");
