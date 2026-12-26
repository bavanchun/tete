use tete_core::{Lang, Phrase};

pub const READING: Phrase = Phrase::new("Đang đọc danh sách…", "Reading the list…");
pub const NOT_KNOWN: Phrase = Phrase::new("Ứng dụng mở cùng máy", "Apps that start with the PC");
pub const NONE: Phrase =
    Phrase::new("Không có ứng dụng nào đăng ký mở cùng máy.", "No app has asked to start with the PC.");
pub const PINNED: Phrase = Phrase::new("Bạn đã ghim giữ lại", "Pinned by you");
pub const REST: Phrase = Phrase::new("Còn lại", "Everything else");
pub const TURNED_OFF: Phrase = Phrase::new("đang bị tắt", "turned off");
pub const ON: Phrase = Phrase::new("Đang bật", "On");
pub const OFF: Phrase = Phrase::new("Đang tắt", "Off");
pub const OFF_THOUGH_PINNED: Phrase =
    Phrase::new("Đang bị tắt, dù bạn đã ghim", "Off, although you pinned it");
pub const WHAT: Phrase = Phrase::new("Để làm gì", "What it does");
pub const IF_OFF: Phrase = Phrase::new("Nếu tắt", "If you turn it off");
pub const WHILE_OFF: Phrase = Phrase::new("Khi đang tắt", "While it is off");
pub const MAKER: Phrase = Phrase::new("Hãng", "Made by");
pub const APPLIES_TO: Phrase = Phrase::new("Áp dụng cho", "Applies to");
pub const COMMAND: Phrase = Phrase::new("Lệnh chạy", "Command");
pub const YOU: Phrase = Phrase::new("Chỉ tài khoản của bạn.", "Your account only.");
pub const EVERYONE: Phrase = Phrase::new("Mọi tài khoản trên máy.", "Every account on this PC.");
pub const ON_SYSTEM_PAGE: Phrase = Phrase::new(
    "Cả máy. Bấm Space để mở trang bật tắt của hệ thống.",
    "The whole PC. Press Space to open the system page that switches it.",
);
pub const UNKNOWN_APP: Phrase = Phrase::new(
    "Tê Tê chưa biết ứng dụng này. Xem tên hãng và lệnh chạy để đoán.",
    "Tê Tê does not know this app. The maker and the command may tell you more.",
);
pub const JUST_LATER: Phrase = Phrase::new(
    "Nó không tự mở nữa. Bạn vẫn mở được khi cần.",
    "It no longer opens by itself. You can still open it when you need it.",
);
pub const NO_MAKER: Phrase = Phrase::new("Không ghi tên hãng.", "It does not say.");
pub const MAKER_MISSING: Phrase = Phrase::new("không rõ hãng", "unknown maker");

pub fn count(l: Lang, on: usize) -> String {
    l.many(on as u64, "ứng dụng mở cùng máy", "app starts with the PC", "apps start with the PC")
}

pub fn count_off(l: Lang, off: usize) -> String {
    l.pick(format!("{off} đang tắt"), format!("{off} turned off"))
}
