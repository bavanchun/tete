//! Well-known programs, and in plain words what each one does at start-up.
//! A program is listed only where the facts are certain.

use tete_core::Phrase;

pub struct Known {
    /// Program file names that mean this program, in lower case.
    files: &'static [&'static str],
    /// How the entry's own label starts, for programs whose file name is too
    /// common to go by.
    label: Option<&'static str>,
    pub name: &'static str,
    pub publisher: &'static str,
    pub about: Phrase,
    pub without: Phrase,
}

pub fn find(exe: &str, label: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|known| {
        known.files.iter().any(|file| exe.eq_ignore_ascii_case(file))
            || known.label.is_some_and(|start| label.starts_with(start))
    })
}

const fn program(
    files: &'static [&'static str],
    name: &'static str,
    publisher: &'static str,
    about: Phrase,
    without: Phrase,
) -> Known {
    Known {
        files,
        label: None,
        name,
        publisher,
        about,
        without,
    }
}

static KNOWN: &[Known] = &[
    program(
        &["idman.exe"],
        "IDM",
        "Internet Download Manager",
        Phrase::new(
            "Bắt link tải trong trình duyệt.",
            "Picks up download links in your browser.",
        ),
        Phrase::new(
            "Trình duyệt tự tải file, không qua IDM.",
            "Your browser downloads files itself, without IDM.",
        ),
    ),
    program(
        &["unikeynt.exe"],
        "UniKey",
        "Phạm Kim Long",
        Phrase::new("Gõ tiếng Việt.", "Lets you type in Vietnamese."),
        Phrase::new(
            "Phải tự mở UniKey mỗi lần bật máy.",
            "You have to open UniKey yourself each time you start the PC.",
        ),
    ),
    program(
        &["securityhealthsystray.exe"],
        "Windows Security",
        "Microsoft",
        Phrase::new(
            "Biểu tượng và thông báo của trình bảo vệ Windows.",
            "The icon and notifications for Windows' built-in protection.",
        ),
        Phrase::new(
            "Máy vẫn được bảo vệ, chỉ mất biểu tượng và thông báo.",
            "Your PC stays protected. You only lose the icon and notifications.",
        ),
    ),
    program(
        &["adskaccesscore.exe"],
        "Autodesk Access",
        "Autodesk",
        Phrase::new(
            "Kiểm tra và tải bản cập nhật cho Revit, AutoCAD.",
            "Checks for Revit and AutoCAD updates and downloads them.",
        ),
        Phrase::new(
            "Vẫn cập nhật được khi bạn tự mở Autodesk Access.",
            "You can still update by opening Autodesk Access yourself.",
        ),
    ),
    program(
        &["adskaccessservice.exe"],
        "Autodesk Access Service",
        "Autodesk",
        Phrase::new(
            "Phần chạy ngầm của Autodesk Access.",
            "The part of Autodesk Access that runs in the background.",
        ),
        Phrase::new(
            "Không ảnh hưởng việc mở Revit hay AutoCAD.",
            "Revit and AutoCAD still open as usual.",
        ),
    ),
    program(
        &["revitaccelerator.exe"],
        "Revit Accelerator",
        "Autodesk",
        Phrase::new(
            "Tải sẵn model trên đám mây cho Revit.",
            "Downloads your cloud models ahead of time for Revit.",
        ),
        Phrase::new(
            "Chỉ chậm hơn khi mở model nằm trên Autodesk Docs.",
            "Only models stored on Autodesk Docs open more slowly.",
        ),
    ),
    program(
        &["cloudflare warp.exe"],
        "Cloudflare WARP",
        "Cloudflare",
        Phrase::new(
            "Kết nối Cloudflare WARP, một dạng VPN.",
            "Connects to Cloudflare WARP, a kind of VPN.",
        ),
        Phrase::new(
            "Tự mở WARP khi nào cần.",
            "Open WARP yourself when you need it.",
        ),
    ),
    program(
        &["steam.exe"],
        "Steam",
        "Valve",
        Phrase::new(
            "Mở Steam ngay khi bật máy.",
            "Opens Steam as soon as the PC starts.",
        ),
        Phrase::new(
            "Tự mở Steam khi muốn chơi.",
            "Open Steam yourself when you want to play.",
        ),
    ),
    program(
        &["onedrive.exe"],
        "OneDrive",
        "Microsoft",
        Phrase::new("Đồng bộ file lên đám mây.", "Syncs your files to the cloud."),
        Phrase::new(
            "File không tự đồng bộ cho tới khi bạn mở OneDrive.",
            "Files don't sync until you open OneDrive.",
        ),
    ),
    program(
        &["smartconnect.exe"],
        "Smart Connect",
        "Lenovo",
        Phrase::new(
            "Nối máy với điện thoại và máy tính bảng.",
            "Connects your PC to your phone and tablet.",
        ),
        Phrase::new(
            "Không có gì đổi nếu bạn không dùng tính năng này.",
            "Nothing changes if you don't use this feature.",
        ),
    ),
    program(
        &["geminiapplauncher.exe"],
        "Gemini",
        "Google",
        Phrase::new(
            "Mở sẵn ứng dụng Gemini.",
            "Opens the Gemini app so it is ready to use.",
        ),
        Phrase::new("Tự mở khi cần.", "Open it yourself when you need it."),
    ),
    program(
        &["msedge.exe"],
        "Microsoft Edge",
        "Microsoft",
        Phrase::new(
            "Nạp sẵn Edge để mở nhanh hơn.",
            "Loads Edge early so it opens faster.",
        ),
        Phrase::new(
            "Edge mở chậm hơn một chút ở lần đầu.",
            "Edge opens a little slower the first time.",
        ),
    ),
    program(
        &["logi_download_assistant.exe", "logilda.dll"],
        "Logi Download Assistant",
        "Logitech",
        Phrase::new(
            "Gợi ý tải phần mềm khi cắm chuột Logitech.",
            "Suggests software to download when you plug in a Logitech mouse.",
        ),
        Phrase::new(
            "Chuột vẫn dùng bình thường.",
            "Your mouse still works as usual.",
        ),
    ),
    program(
        &["lghub.exe", "lghub_system_tray.exe"],
        "Logitech G HUB",
        "Logitech",
        Phrase::new(
            "Áp cài đặt riêng cho chuột, bàn phím Logitech G.",
            "Applies your settings to Logitech G mice and keyboards.",
        ),
        Phrase::new(
            "Chuột, phím vẫn dùng được, nhưng cài đặt riêng có thể không áp dụng.",
            "Your devices still work, but your own settings may not apply.",
        ),
    ),
    program(
        &["discord.exe"],
        "Discord",
        "Discord",
        Phrase::new(
            "Mở Discord ngay khi bật máy.",
            "Opens Discord as soon as the PC starts.",
        ),
        Phrase::new(
            "Không nhận tin cho tới khi bạn mở Discord.",
            "You won't get messages on this PC until you open Discord.",
        ),
    ),
    program(
        &["teams.exe", "ms-teams.exe"],
        "Microsoft Teams",
        "Microsoft",
        Phrase::new(
            "Mở Teams để nhận tin và cuộc gọi.",
            "Opens Teams so messages and calls can reach you.",
        ),
        Phrase::new(
            "Không nhận tin và cuộc gọi cho tới khi bạn mở Teams.",
            "You won't get messages or calls on this PC until you open Teams.",
        ),
    ),
    program(
        &["zalo.exe"],
        "Zalo",
        "VNG",
        Phrase::new("Mở sẵn Zalo khi bật máy.", "Opens Zalo when the PC starts."),
        Phrase::new(
            "Không nhận tin cho tới khi bạn mở Zalo.",
            "You won't get messages on this PC until you open Zalo.",
        ),
    ),
    program(
        &["telegram.exe"],
        "Telegram",
        "Telegram",
        Phrase::new(
            "Mở Telegram ngay khi bật máy.",
            "Opens Telegram as soon as the PC starts.",
        ),
        Phrase::new(
            "Không nhận tin cho tới khi bạn mở Telegram.",
            "You won't get messages on this PC until you open Telegram.",
        ),
    ),
    program(
        &["slack.exe"],
        "Slack",
        "Slack",
        Phrase::new(
            "Mở Slack ngay khi bật máy.",
            "Opens Slack as soon as the PC starts.",
        ),
        Phrase::new(
            "Không nhận tin cho tới khi bạn mở Slack.",
            "You won't get messages on this PC until you open Slack.",
        ),
    ),
    program(
        &["zoom.exe"],
        "Zoom",
        "Zoom",
        Phrase::new("Mở sẵn Zoom khi bật máy.", "Opens Zoom when the PC starts."),
        Phrase::new(
            "Tự mở Zoom khi có cuộc họp.",
            "Open Zoom yourself when you have a meeting.",
        ),
    ),
    program(
        &["spotify.exe"],
        "Spotify",
        "Spotify",
        Phrase::new(
            "Mở Spotify ngay khi bật máy.",
            "Opens Spotify as soon as the PC starts.",
        ),
        Phrase::new(
            "Tự mở Spotify khi muốn nghe.",
            "Open Spotify yourself when you want to listen.",
        ),
    ),
    program(
        &["epicgameslauncher.exe"],
        "Epic Games Launcher",
        "Epic Games",
        Phrase::new(
            "Mở Epic Games ngay khi bật máy.",
            "Opens Epic Games as soon as the PC starts.",
        ),
        Phrase::new(
            "Tự mở Epic Games khi muốn chơi.",
            "Open Epic Games yourself when you want to play.",
        ),
    ),
    program(
        &["googledrivefs.exe"],
        "Google Drive",
        "Google",
        Phrase::new(
            "Đồng bộ file với Google Drive.",
            "Syncs your files with Google Drive.",
        ),
        Phrase::new(
            "File không đồng bộ và ổ Google Drive không hiện cho tới khi bạn mở nó.",
            "Files don't sync and the Google Drive disk is missing until you open it.",
        ),
    ),
    program(
        &["dropbox.exe"],
        "Dropbox",
        "Dropbox",
        Phrase::new("Đồng bộ file với Dropbox.", "Syncs your files with Dropbox."),
        Phrase::new(
            "File không tự đồng bộ cho tới khi bạn mở Dropbox.",
            "Files don't sync until you open Dropbox.",
        ),
    ),
    program(
        &["creative cloud.exe"],
        "Adobe Creative Cloud",
        "Adobe",
        Phrase::new(
            "Cập nhật và đồng bộ cho phần mềm Adobe.",
            "Keeps your Adobe programs updated and in sync.",
        ),
        Phrase::new(
            "Tự mở Creative Cloud khi muốn cập nhật.",
            "Open Creative Cloud yourself when you want updates.",
        ),
    ),
    program(
        &["nvidia app.exe"],
        "NVIDIA App",
        "NVIDIA",
        Phrase::new(
            "Cập nhật driver và lớp phủ trong game của NVIDIA.",
            "NVIDIA's driver updates and in-game overlay.",
        ),
        Phrase::new(
            "Card vẫn chạy bình thường. Driver cập nhật khi bạn mở NVIDIA App.",
            "The graphics card works as usual. Drivers update when you open the app.",
        ),
    ),
    program(
        &["rtkauduservice64.exe"],
        "Realtek Audio",
        "Realtek",
        Phrase::new(
            "Phần hỗ trợ âm thanh của Realtek.",
            "A helper for Realtek sound.",
        ),
        Phrase::new(
            "Máy vẫn có tiếng, nhưng có thể mất vài tính năng, như hỏi loại tai nghe khi cắm.",
            "Sound still works, but extras such as asking what you plugged in may stop.",
        ),
    ),
    program(
        &["chrome.exe"],
        "Google Chrome",
        "Google",
        Phrase::new(
            "Mở sẵn Chrome khi bật máy.",
            "Opens Chrome when the PC starts.",
        ),
        Phrase::new("Tự mở Chrome khi cần.", "Open Chrome yourself when you need it."),
    ),
    program(
        &["brave.exe"],
        "Brave",
        "Brave",
        Phrase::new("Mở sẵn Brave khi bật máy.", "Opens Brave when the PC starts."),
        Phrase::new("Tự mở Brave khi cần.", "Open Brave yourself when you need it."),
    ),
    program(
        &["qbittorrent.exe"],
        "qBittorrent",
        "The qBittorrent project",
        Phrase::new(
            "Tiếp tục tải và chia sẻ torrent.",
            "Carries on downloading and sharing torrents.",
        ),
        Phrase::new(
            "Torrent chỉ chạy khi bạn mở qBittorrent.",
            "Torrents only run while qBittorrent is open.",
        ),
    ),
    Known {
        files: &[],
        label: Some("GoogleUpdater"),
        name: "Google Updater",
        publisher: "Google",
        about: Phrase::new(
            "Tải bản cập nhật cho Chrome và phần mềm Google khác.",
            "Downloads updates for Chrome and other Google programs.",
        ),
        without: Phrase::new(
            "Phần mềm Google có thể cập nhật muộn hơn.",
            "Google programs may update later.",
        ),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_found_by_file_or_by_label() {
        assert_eq!(find("Steam.exe", "anything").map(|k| k.name), Some("Steam"));
        let updater = find("updater.exe", "GoogleUpdaterTaskUser1.0");
        assert_eq!(updater.map(|k| k.name), Some("Google Updater"));
        assert!(find("updater.exe", "Other").is_none());
    }

    #[test]
    fn every_text_reads_as_a_sentence_in_both_languages() {
        for known in KNOWN {
            for phrase in [&known.about, &known.without] {
                for text in [&phrase.vi, &phrase.en] {
                    assert!(text.ends_with('.') && !text.contains('!'), "{text}");
                }
            }
        }
    }
}
