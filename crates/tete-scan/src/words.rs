//! Wording that several rules share.

use std::path::Path;

use tete_core::Phrase;

use crate::when::{Age, day};

pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// `{1A2B3C4D…}`: long names that only a machine reads.
pub fn short_guid(name: &str) -> String {
    const SHOWN: usize = 9;
    match (name.strip_prefix('{'), name.char_indices().nth(SHOWN)) {
        (Some(_), Some((cut, _))) if name.ends_with('}') => format!("{}…}}", &name[..cut]),
        _ => name.to_owned(),
    }
}

pub fn cannot_tell(claim: &Phrase) -> Phrase {
    Phrase::with(|lang| {
        let claim = claim.get(lang);
        let mut letters = claim.chars();
        let lowered = match (letters.next(), letters.next()) {
            // A second capital means a name: "NVIDIA", not "Nothing".
            (Some(first), Some(second)) if !second.is_uppercase() => {
                first.to_lowercase().collect::<String>() + &claim[first.len_utf8()..]
            }
            _ => claim.to_owned(),
        };
        lang.pick(format!("Không kiểm tra được: {lowered}"), format!("Could not check: {lowered}"))
    })
}

pub fn not_proven() -> Phrase {
    Phrase::new("chưa đủ bằng chứng", "not enough proof")
}

pub fn partly_unread() -> Phrase {
    Phrase::new("Có chỗ không đọc được", "Parts of it could not be read")
}

pub fn protected_inside() -> Phrase {
    Phrase::new("Có thứ Tê Tê không bao giờ đụng ở bên trong", "Something Tê Tê never touches is inside")
}

pub fn protected_left_out() -> Phrase {
    Phrase::new("Đã chừa ra phần Tê Tê không được đụng", "Parts Tê Tê must not touch are left out")
}

pub fn detour_inside() -> Phrase {
    Phrase::new("Có lối dẫn sang chỗ khác hoặc file trên mây", "A link or a cloud file is involved")
}

pub fn detour_left_out() -> Phrase {
    Phrase::new(
        "Đã chừa ra phần dẫn sang chỗ khác hoặc nằm trên mây",
        "Parts with links or cloud files are left out",
    )
}

pub fn unknown_inside() -> Phrase {
    Phrase::new("Không kiểm tra được hết nên để yên", "Not all of it could be checked, so it stays")
}

pub fn unknown_left_out() -> Phrase {
    Phrase::new("Đã chừa ra phần không kiểm tra được", "Parts that could not be checked are left out")
}

pub fn only_the_largest() -> Phrase {
    Phrase::new(
        "Mới gồm các mục lớn nhất, dọn xong thì quét lại",
        "Only the largest ones, scan again for the rest",
    )
}

pub fn nothing_changes() -> Phrase {
    Phrase::new("Không có gì thay đổi khi bạn dùng máy.", "Nothing changes in everyday use.")
}

pub fn is_open(app: &str) -> Phrase {
    Phrase::with(|lang| lang.pick(format!("{app} đang mở"), format!("{app} is open")))
}

pub fn is_closed(app: &str) -> Phrase {
    Phrase::with(|lang| lang.pick(format!("{app} đang đóng"), format!("{app} is closed")))
}

pub fn rebuilds(app: &str) -> Phrase {
    Phrase::with(|lang| lang.pick(format!("{app} tự tạo lại"), format!("{app} rebuilds it")))
}

pub fn rebuilds_when_needed(app: &str) -> Phrase {
    Phrase::with(|lang| {
        lang.pick(format!("{app} tự tạo lại khi cần"), format!("{app} rebuilds it when needed"))
    })
}

pub fn risky_while_open(app: &str) -> Phrase {
    Phrase::with(|lang| {
        lang.pick(
            format!("{app} đang mở, dọn lúc này dễ lỗi"),
            format!("Cleaning with {app} open may go wrong"),
        )
    })
}

pub fn close_then_scan(app: &str) -> Phrase {
    Phrase::with(|lang| {
        lang.pick(
            format!("Đóng {app} rồi bấm R, mục này sẽ sang nhóm Bộ nhớ đệm."),
            format!("Close {app}, then press R and this moves to Caches."),
        )
    })
}

pub fn untouched(days: u32) -> Phrase {
    Phrase::with(|lang| {
        lang.pick(
            format!("Tạo và sửa đều hơn {days} ngày trước"),
            format!("Nothing new or changed in over {days} days"),
        )
    })
}

pub fn too_new(days: u32) -> Phrase {
    Phrase::with(|lang| {
        lang.pick(
            format!("Có thứ mới tạo hoặc sửa trong {days} ngày qua"),
            format!("Created or changed in the last {days} days"),
        )
    })
}

pub fn nothing_points_here() -> Phrase {
    Phrase::new("Không nơi nào trong máy còn trỏ tới", "Nothing on this PC points to it")
}

pub fn something_points_here() -> Phrase {
    Phrase::new("Trong máy còn nơi trỏ tới đây", "Something on this PC still points to it")
}

pub fn not_in_use() -> Phrase {
    Phrase::new("Không phần mềm nào đang dùng", "Not open in any app")
}

pub fn in_use() -> Phrase {
    Phrase::new("Đang có phần mềm dùng tới", "An app is using it")
}

pub fn no_installer() -> Phrase {
    Phrase::new("Không có bộ cài nào đang chạy", "No installer is running")
}

pub fn installer_running() -> Phrase {
    Phrase::new("Đang có bộ cài chạy", "An installer is running")
}

pub fn installer_reason() -> Phrase {
    Phrase::new("đang có bộ cài chạy", "an installer is running")
}

pub fn finish_installing() -> Phrase {
    Phrase::new(
        "Chờ cài xong hoặc khởi động lại máy, rồi bấm R.",
        "Let the installer finish or restart the PC, then press R.",
    )
}

/// The reason in the list while something has to get older.
pub fn waiting(age: Age) -> Phrase {
    match age {
        Age::Soon(ready) => {
            let day = day(ready);
            Phrase::with(|lang| {
                let day = day.get(lang);
                lang.pick(format!("chờ tới {day}"), format!("waiting until {day}"))
            })
        }
        _ => Phrase::new("ngày giờ bất thường", "odd dates"),
    }
}

pub fn then_your_call(days: u32) -> Phrase {
    Phrase::with(|lang| {
        lang.pick(
            format!("Đủ {days} ngày thì sang nhóm Cần bạn xem, không tự đánh dấu."),
            format!("After {days} days it moves to \"Your call\", but is not ticked for you."),
        )
    })
}

pub fn then_junk(days: u32) -> Phrase {
    Phrase::with(|lang| {
        lang.pick(
            format!("Đủ {days} ngày mà vẫn nằm yên thì mới tính là rác."),
            format!("It counts as junk once it has been left alone for {days} days."),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_long_guids_are_shortened() {
        assert_eq!(short_guid("{01234567-89AB-CDEF-0123-456789ABCDEF}"), "{01234567…}");
        assert_eq!(short_guid("{a}"), "{a}");
        assert_eq!(short_guid("Thư mục khá là dài"), "Thư mục khá là dài");
    }

    #[test]
    fn an_unknown_claim_keeps_names_intact() {
        let claim = Phrase::new("Không ai dùng", "NVIDIA App is closed");
        let text = cannot_tell(&claim);
        assert_eq!(text.vi, "Không kiểm tra được: không ai dùng");
        assert_eq!(text.en, "Could not check: NVIDIA App is closed");
    }
}
