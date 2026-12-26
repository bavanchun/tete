//! Every word on the screen, in both languages side by side.

pub mod cleanup;
pub mod dialogs;
pub mod drawings;
pub mod health;
pub mod keys;
pub mod startup;
pub mod toasts;

use tete_core::{Area, Battery, Lang, Phrase};

use crate::state::Screen;

/// What people call this system.
pub const SYSTEM: &str = if cfg!(target_os = "macos") {
    "macOS"
} else if cfg!(windows) {
    "Windows"
} else {
    "Linux"
};

pub const NAME: &str = "tê tê";
pub const DEMO: Phrase = Phrase::new("số liệu ví dụ", "example data");
pub const DEMO_SHORT: Phrase = Phrase::new("ví dụ", "example");
pub const TOO_SMALL: Phrase =
    Phrase::new("Kéo cửa sổ rộng thêm chút nhé", "Please make the window a little larger");
pub const DETAILS: Phrase = Phrase::new("chi tiết", "details");
pub const BACK: Phrase = Phrase::new("quay lại", "back");

pub const fn tab(screen: Screen) -> Phrase {
    match screen {
        Screen::Health => Phrase::new("Sức khỏe", "Health"),
        Screen::Cleanup => Phrase::new("Dọn dẹp", "Cleanup"),
        Screen::Startup => Phrase::new("Mở cùng máy", "Startup"),
        Screen::Drawings => Phrase::new("Bản vẽ", "Drawings"),
    }
}

pub const fn area(area: Area) -> Phrase {
    match area {
        Area::Temp => Phrase::new("File tạm", "Temporary files"),
        Area::RecycleBin => Phrase::new("Thùng rác", "Recycle Bin"),
        Area::Browsers => Phrase::new("Trình duyệt", "Browsers"),
        Area::Graphics => Phrase::new("Card đồ họa", "Graphics card"),
        Area::Steam => Phrase::new("Steam", "Steam"),
        Area::Autodesk => Phrase::new("Autodesk", "Autodesk"),
        Area::Nvidia => Phrase::new("NVIDIA", "NVIDIA"),
        Area::CrashReports => Phrase::new("Báo cáo lỗi", "Crash reports"),
        Area::WindowsUpdate => Phrase::new("Windows Update", "Windows Update"),
        Area::Thumbnails => Phrase::new("Ảnh thu nhỏ", "Thumbnails"),
        Area::Downloads => Phrase::new("Downloads", "Downloads"),
        Area::Duplicates => Phrase::new("File trùng nhau", "Duplicate files"),
        Area::Leftovers => Phrase::new("Ứng dụng đã gỡ", "Uninstalled apps"),
        Area::LastUse => Phrase::new("Lần mở cuối", "Last opened"),
    }
}

pub fn items(l: Lang, count: u64) -> String {
    l.many(count, "mục", "item", "items")
}

pub fn files(l: Lang, count: u64) -> String {
    l.many(count, "file", "file", "files")
}

pub fn battery(l: Lang, battery: Battery) -> String {
    let percent = battery.percent;
    if battery.charging {
        l.pick(format!("pin {percent}%, đang sạc"), format!("battery {percent}%, charging"))
    } else {
        l.pick(format!("pin {percent}%"), format!("battery {percent}%"))
    }
}

pub fn window_size(l: Lang, (w, h): (i32, i32), (min_w, min_h): (i32, i32)) -> String {
    l.pick(
        format!("Đang {w}×{h}, cần ít nhất {min_w}×{min_h}"),
        format!("Now {w}×{h}, needs at least {min_w}×{min_h}"),
    )
}
