use chrono::{DateTime, Local};
use tete_core::{Group, Lang, Phrase};

use super::area;
use crate::state::scan::{AREAS, Scan};

pub const LOOKING: Phrase = Phrase::new("Đang tìm rác", "Looking for junk");
pub const IN_THE_BIN: Phrase = Phrase::new("Rác đang nằm trong Thùng rác", "The junk is in the Recycle Bin");
pub const CLEAN: Phrase = Phrase::new("Không có rác đáng dọn", "No junk worth clearing");
pub const NO_JUNK_YET: Phrase = Phrase::new("Chưa thấy rác", "No junk so far");
pub const CHECKING: Phrase = Phrase::new("đang xem…", "checking…");
pub const NOTHING: Phrase = Phrase::new("Không có gì.", "Nothing here.");
pub const NOT_REACHED: Phrase =
    Phrase::new("Chưa xem hết nên chưa biết.", "Not known, the check was stopped.");
pub const BINNED: Phrase = Phrase::new("trong Thùng rác", "in the Recycle Bin");
pub const GONE: Phrase = Phrase::new("đã xóa hẳn", "deleted for good");
pub const WHAT: Phrase = Phrase::new("Đây là gì", "What it is");
pub const NEXT: Phrase = Phrase::new("Tiếp theo", "What happens next");
pub const IF_UNINSTALLED: Phrase = Phrase::new("Gỡ rồi thì sao", "If you uninstall it");
pub const IF_CLEARED: Phrase = Phrase::new("Dọn rồi thì sao", "If you clear it");
pub const LARGEST: Phrase = Phrase::new("Lớn nhất bên trong", "Largest inside");
pub const APP: Phrase = Phrase::new("ứng dụng", "app");

/// A group, and how Tê Tê explains it.
pub struct GroupWords {
    pub name: Phrase,
    pub short: Phrase,
    pub heading: Phrase,
    /// Reasons, and whether each one is reassuring.
    pub reasons: Vec<(bool, Phrase)>,
    pub closing: Phrase,
}

pub fn group(group: Group) -> GroupWords {
    match group {
        Group::Junk => GroupWords {
            name: Phrase::new("Chắc chắn là rác", "Definitely junk"),
            short: Phrase::new("đã đánh dấu sẵn", "already ticked"),
            heading: Phrase::new("Khi nào Tê Tê gọi là rác", "What Tê Tê counts as junk"),
            reasons: vec![
                (true, Phrase::new("Biết rõ phần mềm nào để lại", "We know which app left it")),
                (true, Phrase::new("Không có file nào của bạn trong đó", "None of your files are in it")),
                (true, Phrase::new("Không nơi nào trong máy còn trỏ tới", "Nothing on this PC points to it")),
                (true, Phrase::new("Không phần mềm nào đang dùng", "Not open in any app")),
                (true, Phrase::new("Tạo và sửa đều đã quá 7 ngày", "Created and changed over 7 days ago")),
            ],
            closing: Phrase::new(
                "Phải đủ cả năm. Thiếu một điều là mục đó xuống nhóm thận trọng hơn.",
                "All five must be true. If even one is not, the item moves to a more cautious group.",
            ),
        },
        Group::Cache => GroupWords {
            name: Phrase::new("Bộ nhớ đệm", "Caches"),
            short: Phrase::new("tự tạo lại được", "rebuilt on demand"),
            heading: Phrase::new("Vì sao không đánh dấu sẵn", "Why nothing is selected for you"),
            reasons: vec![
                (true, Phrase::new("Dọn được, ứng dụng tự tạo lại", "Safe to clear, apps rebuild them")),
                (
                    false,
                    Phrase::new(
                        "Nhưng lần mở sau sẽ chậm hơn một chút",
                        "But the next start is a little slower",
                    ),
                ),
            ],
            closing: Phrase::new(
                "Đang thiếu chỗ thì nên dọn. Còn rộng thì cứ để đó, máy chạy nhanh hơn.",
                "Clear them when space is tight. Otherwise leave them, because they keep things fast.",
            ),
        },
        Group::Review => GroupWords {
            name: Phrase::new("Cần bạn xem", "Your call"),
            short: Phrase::new("bạn quyết", "you decide"),
            heading: Phrase::new("Vì sao cần bạn xem", "Why it is your call"),
            reasons: vec![
                (false, Phrase::new("Bỏ được, nhưng có cái giá đi kèm", "It can go, but at a cost")),
                (
                    false,
                    Phrase::new(
                        "Hoặc chưa đủ bằng chứng để gọi là rác",
                        "Or there is not enough proof it is junk",
                    ),
                ),
            ],
            closing: Phrase::new(
                "Lý do ghi ngay trên từng dòng. Không chắc thì cứ để lại.",
                "Each line says why. If in doubt, leave it.",
            ),
        },
        Group::Unused => GroupWords {
            name: Phrase::new("Lâu không dùng", "Unused for a while"),
            short: Phrase::new("bạn quyết", "you decide"),
            heading: Phrase::new("Tê Tê biết bằng cách nào", "How Tê Tê can tell"),
            reasons: vec![
                (
                    true,
                    Phrase::new(
                        "Dấu vết Windows ghi khi mở ứng dụng",
                        "Windows' own record of apps you open",
                    ),
                ),
                (true, Phrase::new("Danh sách file mở gần đây", "The list of recently opened files")),
                (true, Phrase::new("Lần chơi cuối mà Steam ghi lại", "Your last play date in Steam")),
            ],
            closing: Phrase::new(
                "Dấu vết có thể thiếu, nên nhóm này không bao giờ được đánh dấu sẵn và không tính vào số rác.",
                "These records can have gaps, so nothing here is ever ticked for you or counted as junk.",
            ),
        },
        Group::Hold => GroupWords {
            name: Phrase::new("Để yên", "Left alone"),
            short: Phrase::new("Tê Tê không đụng", "Tê Tê won't touch"),
            heading: Phrase::new("Vì sao để yên", "Why these are left alone"),
            reasons: vec![
                (false, Phrase::new("Đang có phần mềm dùng tới", "An app is using it")),
                (false, Phrase::new("Còn quá mới", "It's too new")),
                (false, Phrase::new("Hoặc Windows tự lo", "Or Windows takes care of it")),
            ],
            closing: Phrase::new(
                "Hết lý do thì mục đó tự sang nhóm phù hợp ở lần quét sau.",
                "Once the reason is gone, the item moves to the right group on the next scan.",
            ),
        },
    }
}

/// The heading above the evidence for one finding.
pub const fn why(group: Group) -> Phrase {
    match group {
        Group::Junk => Phrase::new("Vì sao là rác", "Why it is junk"),
        Group::Cache => Phrase::new("Vì sao dọn được", "Why it can be cleared"),
        Group::Review | Group::Unused => Phrase::new("Vì sao bạn nên tự quyết", "Why it is your call"),
        Group::Hold => Phrase::new("Vì sao để yên", "Why it is left alone"),
    }
}

pub fn found(l: Lang, junk: u64, caches: u64) -> String {
    let (junk, size) = (l.size(junk), l.size(caches));
    if caches == 0 {
        l.pick(format!("Có {junk} rác"), format!("{junk} of junk"))
    } else {
        l.pick(
            format!("Có {junk} rác, thêm {size} bộ nhớ đệm"),
            format!("{junk} of junk, plus {size} of caches"),
        )
    }
}

pub fn free_now(l: Lang, drive: &str, free: u64) -> String {
    let free = l.gigabytes(free, 1);
    l.pick(format!("{drive} trống {free} GB"), format!("{drive} has {free} GB free"))
}

/// Clearing alone frees nothing, so the text says when the space appears.
pub fn free_later(l: Lang, drive: &str, free: u64) -> String {
    let free = l.gigabytes(free, 1);
    l.pick(format!("Xóa hẳn rồi {drive} trống {free} GB"), format!("{drive} at {free} GB once deleted"))
}

pub fn more(l: Lang, count: usize) -> String {
    l.pick(format!("{count} mục nữa"), format!("{count} more"))
}

pub fn more_reasons(l: Lang, count: usize) -> String {
    let more = l.many(count as u64, "lý do nữa", "more reason", "more reasons");
    l.pick(format!("và {more}"), format!("and {more}"))
}

pub fn progress(l: Lang, scan: Scan) -> String {
    let (name, done) = (area(scan.area()), scan.done());
    let name = name.get(l);
    l.pick(
        format!("Đang xem {done} trên {AREAS} khu vực: {name}"),
        format!("Checked {done} of {AREAS} areas: {name}"),
    )
}

pub fn halted(l: Lang, done: usize) -> String {
    l.pick(
        format!("Mới xem {done} trên {AREAS} khu vực, R để xem tiếp"),
        format!("Only checked {done} of {AREAS} areas, R to go on"),
    )
}

pub fn finished(l: Lang, at: DateTime<Local>, skipped: u32) -> String {
    let (time, count) = (l.time(at), l.count(u64::from(skipped)));
    let done =
        l.pick(format!("Đã xem {AREAS} khu vực lúc {time}"), format!("Checked {AREAS} areas at {time}"));
    match (l, skipped) {
        (_, 0) => done,
        (Lang::Vi, _) => format!("{done}, bỏ qua {count} thư mục vì thiếu quyền"),
        (Lang::En, 1) => format!("{done}, skipped 1 folder without permission"),
        (Lang::En, _) => format!("{done}, skipped {count} folders without permission"),
    }
}

pub fn waiting(l: Lang, bytes: u64) -> String {
    let size = l.size(bytes);
    l.pick(format!("{size} đang chờ trong Thùng rác"), format!("{size} waiting in the Recycle Bin"))
}
