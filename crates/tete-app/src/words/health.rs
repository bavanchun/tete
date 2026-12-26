use tete_core::{Lang, Phrase};

use super::area;
use crate::state::health::Issue;
use crate::state::scan::{AREAS, Scan};

pub const CHECKING: Phrase = Phrase::new("Đang xem máy", "Checking this PC");
pub const STOPPING: Phrase = Phrase::new("Đang dừng lại", "Stopping");
pub const HALTED: Phrase = Phrase::new("Chưa xem hết máy", "Not fully checked");
pub const NO_SCORE: Phrase =
    Phrase::new("Xem đủ 14 khu vực mới chấm điểm được", "A score needs all 14 areas");
pub const WORTH_A_LOOK: Phrase = Phrase::new("Nên xem", "Worth a look");
pub const POINTS: Phrase = Phrase::new("điểm", "points");
pub const LATER: Phrase = Phrase::new("Tê Tê xem xong sẽ ghi ở đây.", "Findings will show up here.");
pub const GOOD: Phrase = Phrase::new("tốt", "good");
pub const TIP: Phrase = Phrase::new("gợi ý", "tip");
pub const NOTE: Phrase = Phrase::new("lưu ý", "note");
pub const DRIVES: Phrase = Phrase::new("Ổ đĩa", "Drives");
pub const FREE: Phrase = Phrase::new("còn trống", "free");
pub const MOST_RAM: Phrase = Phrase::new("Ngốn RAM nhất", "Using the most RAM");
pub const MEASURING: Phrase = Phrase::new("Đang đo…", "Measuring…");
pub const NOT_MEASURED: Phrase = Phrase::new("chưa đo được", "no reading");
pub const LEGEND: Phrase = Phrase::new(
    "Trăng càng tròn máy càng khỏe. Núi gần là CPU, mặt hồ là RAM",
    "Fuller moon, healthier PC. Near ridge: CPU, lake: RAM",
);
pub const SHORT_LEGEND: Phrase = Phrase::new("Trăng càng tròn máy càng khỏe", "Fuller moon, healthier PC");

pub fn progress(l: Lang, scan: Scan) -> String {
    let (name, done) = (area(scan.area()), scan.done());
    let name = name.get(l);
    l.pick(format!("{name}, {done} trên {AREAS} khu vực"), format!("{name}, {done} of {AREAS} areas"))
}

pub const fn verdict(score: u8) -> Phrase {
    match score {
        95.. => Phrase::new("Máy rất khỏe", "In great shape"),
        80.. => Phrase::new("Máy đang khỏe", "In good shape"),
        60.. => Phrase::new("Máy cần chăm", "Needs some care"),
        _ => Phrase::new("Máy đang mệt", "Struggling a little"),
    }
}

/// A long and a short way to say how much is left to do.
pub fn left_to_do(l: Lang, count: usize) -> [String; 2] {
    let both = |vi: [&str; 2], en: [&str; 2]| l.pick(vi, en).map(str::to_owned);
    match count {
        0 => both(
            ["Trăng tròn rồi, không còn gì phải làm", "Trăng tròn rồi"],
            ["Full moon. Nothing left to do", "Nothing left to do"],
        ),
        1 => both(
            ["1 việc nữa là trăng tròn", "Còn 1 việc"],
            ["1 thing left to a full moon", "1 thing left to do"],
        ),
        n => l.pick(
            [format!("{n} việc nữa là trăng tròn"), format!("Còn {n} việc")],
            [format!("{n} things left to a full moon"), format!("{n} things left to do")],
        ),
    }
}

/// What it is, and what to do about it.
pub fn issue(l: Lang, issue: &Issue) -> (String, String) {
    let same = |vi: &str, en: &str| l.pick(vi, en).to_owned();
    match issue {
        Issue::Halted(done) => (
            l.pick(
                format!("Mới xem {done} trên {AREAS} khu vực"),
                format!("Only checked {done} of {AREAS} areas"),
            ),
            same("Xem tiếp để biết máy khỏe cỡ nào", "Go on to find out how the PC is doing"),
        ),
        Issue::Junk(bytes) => {
            let size = l.size(*bytes);
            (
                l.pick(format!("Có {size} rác chắc chắn"), format!("{size} of junk to clear")),
                same("Đã chọn sẵn, xem lại rồi dọn", "Already ticked. Review, then clear"),
            )
        }
        Issue::Waiting(bytes) => {
            let size = l.size(*bytes);
            (
                l.pick(
                    format!("{size} đang chờ trong Thùng rác"),
                    format!("{size} waiting in the Recycle Bin"),
                ),
                same("Xóa hẳn thì ổ đĩa mới rộng ra", "Delete it for good to gain the space"),
            )
        }
        Issue::LowDrive { name, free, wanted } => {
            let (free, wanted) = (l.gigabytes(*free, 0), l.gigabytes(*wanted, 0));
            (
                l.pick(format!("Ổ {name} chỉ còn {free} GB"), format!("Drive {name} is down to {free} GB")),
                l.pick(
                    format!("Nên giữ trống ít nhất {wanted} GB"),
                    format!("Try to keep at least {wanted} GB free"),
                ),
            )
        }
        Issue::PinnedOff { name, .. } => (
            l.pick(format!("{name} đang bị tắt"), format!("{name} is turned off")),
            same("Bạn đã ghim giữ lại, bật lại nhé", "You pinned it, so turn it back on"),
        ),
        Issue::Caches(bytes) => {
            let size = l.size(*bytes);
            (
                l.pick(format!("Bộ nhớ đệm chiếm {size}"), format!("Caches take {size}")),
                same("Tự tạo lại được, thiếu chỗ thì dọn", "Clear them when space is tight"),
            )
        }
        Issue::Large { name, bytes, .. } => (
            format!("{}, {}", name.get(l), l.size(*bytes)),
            same("Có thể bỏ, xem trước rồi quyết", "It could go. Look first, then decide"),
        ),
        Issue::Idle { name, bytes, .. } => (
            format!("{}, {}", name.get(l), l.size(*bytes)),
            same("Lâu không dùng, giữ hay bỏ là do bạn", "Unused for a while. It is up to you"),
        ),
        Issue::Startup(None) => (
            same("Chưa biết ứng dụng nào mở cùng máy", "Startup apps are not known yet"),
            same("Tê Tê đang đọc danh sách ở mục 3", "The list in tab 3 is still being read"),
        ),
        Issue::Startup(Some(0)) => (
            same("Không ứng dụng nào mở cùng máy", "No apps start with the PC"),
            same("Không có gì phải tắt", "Nothing to turn off"),
        ),
        Issue::Startup(Some(count)) => (
            l.pick(
                format!("Mở cùng máy: {count} ứng dụng"),
                if *count == 1 {
                    "1 app starts with the PC".to_owned()
                } else {
                    format!("{count} apps start with the PC")
                },
            ),
            same("Bật tắt từng ứng dụng ở mục 3", "Turn each one on or off in tab 3"),
        ),
    }
}

pub fn of_total(l: Lang, free: u64, total: u64) -> String {
    let (free, total) = (l.gigabytes(free, 0), l.gigabytes(total, 0));
    l.pick(format!("{free} trên {total} GB"), format!("{free} of {total} GB"))
}

pub fn memory(l: Lang, used: u64, total: u64) -> String {
    let (used, total) = (l.gigabytes(used, 1), l.gigabytes(total, 1));
    l.pick(format!("{used} trên {total} GB"), format!("{used} of {total} GB"))
}

pub fn celsius(l: Lang, degrees: f32) -> String {
    l.pick(format!("{degrees:.0} độ"), format!("{degrees:.0}°C"))
}

pub fn more_drives(l: Lang, count: usize) -> String {
    l.pick(format!("và {count} ổ nữa"), format!("and {count} more"))
}
