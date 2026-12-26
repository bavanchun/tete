//! Programs that open with the invented PC: ones that very many people have.

use tete_core::{Phrase, Scope, StartupApp, Switch};

pub const PINNED: [&str; 2] = ["unikey", "windows-security"];

pub fn all() -> Vec<StartupApp> {
    vec![
        app(
            "unikey",
            "UniKey",
            "Phạm Kim Long",
            true,
            Phrase::new("Gõ tiếng Việt.", "Lets you type in Vietnamese."),
            Phrase::new(
                "Phải tự mở UniKey mỗi lần bật máy.",
                "You have to open UniKey yourself each time you start the PC.",
            ),
            r"C:\Program Files\UniKey\UniKeyNT.exe",
        ),
        whole_pc(app(
            "windows-security",
            "Windows Security",
            "Microsoft",
            false,
            Phrase::new(
                "Biểu tượng và thông báo của trình bảo vệ Windows.",
                "The icon and notifications for Windows' built-in protection.",
            ),
            Phrase::new(
                "Máy vẫn được bảo vệ, chỉ mất biểu tượng và thông báo.",
                "Your PC stays protected. You only lose the icon and notifications.",
            ),
            r"%windir%\system32\SecurityHealthSystray.exe",
        )),
        whole_pc(app(
            "autodesk-access",
            "Autodesk Access",
            "Autodesk",
            false,
            Phrase::new(
                "Kiểm tra và tải bản cập nhật cho Revit, AutoCAD.",
                "Checks for Revit and AutoCAD updates and downloads them.",
            ),
            Phrase::new(
                "Vẫn cập nhật được khi bạn tự mở Autodesk Access.",
                "You can still update by opening Autodesk Access yourself.",
            ),
            r"C:\Program Files\Autodesk\AdODIS\V1\Access\AdskAccessCore.exe",
        )),
        whole_pc(app(
            "revit-accelerator",
            "Revit Accelerator",
            "Autodesk",
            false,
            Phrase::new(
                "Tải sẵn model trên đám mây cho Revit.",
                "Downloads your cloud models ahead of time for Revit.",
            ),
            Phrase::new(
                "Chỉ chậm hơn khi mở model nằm trên Autodesk Docs.",
                "Only models stored on Autodesk Docs open more slowly.",
            ),
            r"C:\Program Files\Autodesk\Revit 2027\RevitAccelerator.exe",
        )),
        app(
            "steam",
            "Steam",
            "Valve",
            false,
            Phrase::new("Mở Steam ngay khi bật máy.", "Opens Steam as soon as the PC starts."),
            Phrase::new("Tự mở Steam khi muốn chơi.", "Open Steam yourself when you want to play."),
            r"C:\Program Files (x86)\Steam\steam.exe -silent",
        ),
        app(
            "onedrive",
            "OneDrive",
            "Microsoft",
            false,
            Phrase::new("Đồng bộ file lên đám mây.", "Syncs your files to the cloud."),
            Phrase::new(
                "File không tự đồng bộ cho tới khi bạn mở OneDrive.",
                "Files don't sync until you open OneDrive.",
            ),
            r"C:\Program Files\Microsoft OneDrive\OneDrive.exe /background",
        ),
        app(
            "edge",
            "Microsoft Edge",
            "Microsoft",
            false,
            Phrase::new("Nạp sẵn Edge để mở nhanh hơn.", "Loads Edge early so it opens faster."),
            Phrase::new("Edge mở chậm hơn một chút ở lần đầu.", "Edge opens a little slower the first time."),
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe --no-startup-window",
        ),
        app(
            "zalo",
            "Zalo",
            "VNG",
            true,
            Phrase::new("Mở sẵn Zalo khi bật máy.", "Opens Zalo when the PC starts."),
            Phrase::new(
                "Không nhận tin cho tới khi bạn mở Zalo.",
                "You won't get messages on this PC until you open Zalo.",
            ),
            r"C:\Users\an\AppData\Local\Programs\Zalo\Zalo.exe",
        ),
        app(
            "spotify",
            "Spotify",
            "Spotify",
            true,
            Phrase::new("Mở sẵn Spotify khi bật máy.", "Opens Spotify when the PC starts."),
            Phrase::new("Tự mở Spotify khi muốn nghe nhạc.", "Open Spotify yourself when you want music."),
            r"C:\Users\an\AppData\Roaming\Spotify\Spotify.exe --autostart",
        ),
        app(
            "discord",
            "Discord",
            "Discord",
            false,
            Phrase::new("Mở sẵn Discord khi bật máy.", "Opens Discord when the PC starts."),
            Phrase::new(
                "Không nhận tin Discord cho tới khi bạn mở nó.",
                "No Discord messages until you open it.",
            ),
            r"C:\Users\an\AppData\Local\Discord\Update.exe --processStart Discord.exe",
        ),
    ]
}

/// An entry of the signed-in account.
fn app(
    id: &str,
    name: &str,
    publisher: &str,
    enabled: bool,
    about: Phrase,
    without: Phrase,
    command: &str,
) -> StartupApp {
    StartupApp {
        id: id.to_owned(),
        name: name.to_owned(),
        publisher: publisher.to_owned(),
        enabled,
        scope: Scope::User,
        switch: Switch::Here,
        about: Some(about),
        without: Some(without),
        command: command.to_owned(),
    }
}

/// The same entry, registered for everyone who uses the PC.
fn whole_pc(entry: StartupApp) -> StartupApp {
    StartupApp { scope: Scope::Machine, switch: Switch::Settings, ..entry }
}
