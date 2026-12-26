//! Why something stayed, in words for the user.

use tete_clean::KeptReason;
use tete_core::{Lang, Phrase};

pub fn kept(reason: KeptReason) -> Phrase {
    use KeptReason as R;
    let (vi, en) = match reason {
        R::OwnerOpen(program) => return owner_open(program),
        R::NotOffered => ("không nằm trong nhóm được dọn", "not something that may be cleared"),
        R::OutsideRoot => ("nằm ngoài thư mục được phép dọn", "outside the folder that may be cleared"),
        R::OddPath => ("đường dẫn có tên lạ", "its path has an unusual name"),
        R::PathTooLong => ("đường dẫn quá dài cho Thùng rác", "its path is too long for the Recycle Bin"),
        R::Protected => ("thuộc danh sách không bao giờ đụng tới", "on the list of things never touched"),
        R::NotLocal => ("không nằm trên ổ cố định của máy", "not on a fixed drive of this PC"),
        R::Missing => ("không còn ở chỗ cũ", "no longer there"),
        R::Replaced => ("đã bị thay bằng thứ khác sau khi quét", "replaced by something else since the scan"),
        R::Changed => ("vừa thay đổi sau khi quét", "changed since the scan"),
        R::Detour => ("có liên kết hoặc tệp trên đám mây", "it holds a link or a file in the cloud"),
        R::InstallerBusy => ("đang có bộ cài đặt chạy", "an installer is running"),
        R::Referenced => ("hệ thống vẫn còn cần tới", "the system still points at it"),
        R::InUse => ("đang có ứng dụng dùng", "an app is using it"),
        R::TooNew => ("còn quá mới", "still too new"),
        R::Incomplete => ("không đọc được hết bên trong", "not everything inside could be read"),
        R::TrashFull => ("Thùng rác không đủ chỗ", "the Recycle Bin has no room for it"),
        R::TrashRefused => ("Thùng rác không nhận", "the Recycle Bin refused it"),
        R::Denied => ("Windows không cho phép", "Windows did not allow it"),
        R::Unknown => ("có điều chưa kiểm tra được", "one check could not be answered"),
        R::Stopped => ("bạn đã dừng trước khi tới lượt", "you stopped before its turn"),
        R::JournalFailed => {
            ("không ghi được lịch sử nên đã dừng", "the log could not be written, so it stopped")
        }
        R::AnotherInstance => ("một cửa sổ Tê Tê khác đang mở", "another Tê Tê window is open"),
        R::Unconfirmed => ("chưa xác nhận được là đã vào Thùng rác", "its move could not be confirmed"),
        R::Halted => ("đã dừng vì mục trước đó gặp trục trặc", "stopped after trouble with an earlier item"),
        R::Occupied => ("chỗ cũ đã có thứ khác", "something else is at its old place"),
        R::NotInTrash => ("không còn trong Thùng rác", "no longer in the Recycle Bin"),
    };
    Phrase::new(vi, en)
}

fn owner_open(program: &'static str) -> Phrase {
    let name = program.strip_suffix(".exe").unwrap_or(program);
    Phrase::with(|lang| match lang {
        Lang::Vi => format!("{name} đang mở"),
        Lang::En => format!("{name} is open"),
    })
}
