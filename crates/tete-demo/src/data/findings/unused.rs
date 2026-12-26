//! What has not been used for a long time. The dates move with the clock.

use std::time::Duration;

use chrono::{DateTime, Local};
use tete_core::{Area, Evidence, Group, Guard, Lang, Phrase};

use super::{Spec, Way, no, yes};

pub(super) fn specs(now: DateTime<Local>) -> Vec<Spec> {
    let ago = |days: u64| now - Duration::from_secs(days * 86_400);
    vec![unplayed_game(ago(144)), unopened_app(ago(107)), lecture_videos(ago(132)), group_archive()]
}

fn unplayed_game(last: DateTime<Local>) -> Spec {
    Spec {
        id: "rdr",
        rule: "unused-game",
        area: Area::LastUse,
        group: Group::Unused,
        name: Phrase::same("Red Dead Redemption 2"),
        reason: not_seen_since(last),
        about: Phrase::new("Game cài qua Steam.", "A game installed through Steam."),
        evidence: vec![
            Evidence::yes(Phrase::with(|lang| {
                let date = lang.date(last);
                lang.pick(
                    format!("Steam ghi lần chơi cuối {date}"),
                    format!("Steam says you last played {date}"),
                )
            })),
            no("Chỉ bạn biết còn chơi hay không", "Only you know if you still play it"),
        ],
        outcome: Phrase::new(
            "Muốn chơi lại phải tải lại. Xem lại file lưu trước khi gỡ.",
            "Playing again means downloading it again. Check your saved games first.",
        ),
        mib: 122_800,
        files: 0,
        largest: &[],
        folder: r"D:\SteamLibrary\steamapps\common\Red Dead Redemption 2",
        way: Way::Uninstall,
        days: 144,
        guard: Guard::default(),
    }
}

fn unopened_app(last: DateTime<Local>) -> Spec {
    Spec {
        id: "skp",
        rule: "unused-app",
        area: Area::LastUse,
        group: Group::Unused,
        name: Phrase::same("SketchUp 2027"),
        reason: not_seen_since(last),
        about: Phrase::new("Phần mềm dựng hình 3D.", "A 3D modeling app."),
        evidence: vec![
            Evidence::yes(Phrase::with(|lang| {
                let date = lang.date(last);
                lang.pick(
                    format!("Windows ghi lần mở cuối {date}"),
                    format!("Windows last saw it open {date}"),
                )
            })),
            no("Có thể môn sau lại cần", "You may need it for a later course"),
        ],
        outcome: Phrase::new("File .skp của bạn vẫn còn.", "Your .skp files stay."),
        mib: 1930,
        files: 0,
        largest: &[],
        folder: r"C:\Program Files\SketchUp\SketchUp 2027",
        way: Way::Uninstall,
        days: 107,
        guard: Guard::default(),
    }
}

fn lecture_videos(last: DateTime<Local>) -> Spec {
    Spec {
        id: "vid",
        rule: "unused-files",
        area: Area::LastUse,
        group: Group::Unused,
        name: Phrase::new("Video bài giảng Cơ kết cấu", "Structures lecture videos"),
        reason: not_seen_since(last),
        about: Phrase::new(r"14 video trong D:\Bài giảng.", r"14 videos in D:\Bài giảng."),
        evidence: vec![
            yes("Không ứng dụng nào ghi nhận mở lại", "No app recorded opening them again"),
            no("Đây là file của bạn", "Part of your own files"),
        ],
        outcome: Phrase::new(
            "Chuyển vào Thùng rác, lấy lại được.",
            "Goes to the Recycle Bin, so you can get it back.",
        ),
        mib: 8420,
        files: 14,
        largest: &[("Tuần 03.mp4", 812), ("Tuần 07.mp4", 790)],
        folder: r"D:\Bài giảng",
        way: Way::Recycle(&[
            ("Tuần 01.mp4", 610, 1),
            ("Tuần 02.mp4", 655, 1),
            ("Tuần 03.mp4", 812, 1),
            ("Tuần 04.mp4", 540, 1),
            ("Tuần 05.mp4", 702, 1),
            ("Tuần 06.mp4", 480, 1),
            ("Tuần 07.mp4", 790, 1),
            ("Tuần 08.mp4", 515, 1),
            ("Tuần 09.mp4", 598, 1),
            ("Tuần 10.mp4", 471, 1),
            ("Tuần 11.mp4", 633, 1),
            ("Tuần 12.mp4", 560, 1),
            ("Tuần 13.mp4", 524, 1),
            ("Tuần 14.mp4", 530, 1),
        ]),
        days: 132,
        guard: Guard::default(),
    }
}

fn group_archive() -> Spec {
    Spec {
        id: "zip",
        rule: "unused-files",
        area: Area::LastUse,
        group: Group::Unused,
        name: Phrase::new("Tài liệu nhóm BTCT 1.zip", "Concrete 1 group files.zip"),
        reason: Phrase::new("không rõ lần mở cuối", "last use unknown"),
        about: Phrase::new("File nén trong Downloads.", "A zip file in Downloads."),
        evidence: vec![
            no("Không đủ dấu vết để biết lần mở cuối", "Can't tell when it was last opened"),
            no("Đây là file của bạn", "Part of your own files"),
        ],
        outcome: Phrase::new(
            "Chuyển vào Thùng rác, lấy lại được.",
            "Goes to the Recycle Bin, so you can get it back.",
        ),
        mib: 1260,
        files: 1,
        largest: &[],
        folder: r"C:\Users\an\Downloads",
        way: Way::Recycle(&[("Tài liệu nhóm BTCT 1.zip", 1260, 1)]),
        days: 200,
        guard: Guard::default(),
    }
}

/// The short reason names the day without the year.
fn not_seen_since(last: DateTime<Local>) -> Phrase {
    Phrase::with(|lang| match lang {
        Lang::Vi => format!("chưa thấy mở từ {}", last.format("%d/%m")),
        Lang::En => format!("not seen since {}", last.format("%-d %b")),
    })
}
