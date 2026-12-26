//! Caches that their owners rebuild.

use tete_core::{Area, Group, Guard, Phrase};

use super::{Spec, Way, no, yes};

pub(super) fn specs() -> Vec<Spec> {
    vec![steam_pages(), graphics_cache(), edge_cache(), zalo_cache(), thumbnails()]
}

fn steam_pages() -> Spec {
    Spec {
        id: "steam",
        rule: "steam-web-cache",
        area: Area::Steam,
        group: Group::Cache,
        name: Phrase::new("Trang web lưu tạm của Steam", "Saved Steam web pages"),
        reason: Phrase::new("Steam tự tạo lại", "Steam rebuilds it"),
        about: Phrase::new(
            "Hình ảnh và trang cửa hàng Steam lưu lại.",
            "Images and store pages Steam keeps.",
        ),
        evidence: vec![
            yes("Steam tự tạo lại khi cần", "Steam rebuilds it when needed"),
            yes("Steam đang đóng", "Steam is closed"),
        ],
        outcome: Phrase::new(
            "Lần đầu mở cửa hàng Steam chậm hơn một chút.",
            "The Steam store opens a little slower the first time.",
        ),
        mib: 1210,
        files: 5230,
        largest: &[("Default", 1150)],
        folder: r"C:\Users\an\AppData\Local\Steam\htmlcache",
        way: Way::Recycle(&[("Default", 1150, 4890), ("GrShaderCache", 60, 340)]),
        days: 3,
        guard: Guard { owners: vec!["steam.exe"], ..Guard::default() },
    }
}

fn graphics_cache() -> Spec {
    Spec {
        id: "shader",
        rule: "shader-cache",
        area: Area::Graphics,
        group: Group::Cache,
        name: Phrase::new("Bộ nhớ đệm đồ họa", "Graphics cache"),
        reason: Phrase::new("game tự tạo lại", "games rebuild it"),
        about: Phrase::new(
            "Phần đồ họa đã chuẩn bị sẵn cho card NVIDIA và Radeon.",
            "Graphics prepared in advance for your NVIDIA and Radeon cards.",
        ),
        evidence: vec![
            yes("Driver tự tạo lại khi cần", "The driver rebuilds it when needed"),
            yes("Không game nào đang mở", "No games are open"),
        ],
        outcome: Phrase::new(
            "Game và Revit mở lần đầu có thể khựng vài giây.",
            "Games and Revit may pause for a few seconds the first time they open.",
        ),
        mib: 912,
        files: 1640,
        largest: &[("NVIDIA DXCache", 610)],
        folder: r"C:\Users\an\AppData\Local",
        way: Way::Recycle(&[
            (r"NVIDIA\DXCache", 610, 980),
            (r"NVIDIA\GLCache", 212, 520),
            ("D3DSCache", 90, 140),
        ]),
        days: 2,
        guard: Guard::default(),
    }
}

fn edge_cache() -> Spec {
    Spec {
        id: "edge",
        rule: "browser-cache",
        area: Area::Browsers,
        group: Group::Cache,
        name: Phrase::new("Bộ nhớ đệm của Edge", "Edge cache"),
        reason: Phrase::new("Edge tự tạo lại", "Edge rebuilds it"),
        about: Phrase::new("Hình ảnh và trang web Edge lưu lại.", "Images and web pages Edge keeps."),
        evidence: vec![
            yes("Edge tự tạo lại khi cần", "Edge rebuilds it when needed"),
            yes("Edge đang đóng", "Edge is closed"),
        ],
        outcome: Phrase::new(
            "Vẫn giữ mật khẩu, dấu trang và đăng nhập.",
            "Your passwords, bookmarks and sign-ins stay.",
        ),
        mib: 604,
        files: 2911,
        largest: &[("Cache_Data", 560)],
        folder: r"C:\Users\an\AppData\Local\Microsoft\Edge\User Data\Default",
        way: Way::Recycle(&[(r"Cache\Cache_Data", 560, 2650), ("Code Cache", 44, 261)]),
        days: 1,
        guard: Guard { owners: vec!["msedge.exe"], ..Guard::default() },
    }
}

fn zalo_cache() -> Spec {
    Spec {
        id: "zalo",
        rule: "chat-cache",
        area: Area::Browsers,
        group: Group::Cache,
        name: Phrase::new("Bộ nhớ đệm của Zalo", "Zalo cache"),
        reason: Phrase::new("Zalo tự tạo lại", "Zalo rebuilds it"),
        about: Phrase::new("Ảnh thu nhỏ và trang lưu tạm.", "Thumbnails and temporary pages."),
        evidence: vec![
            yes("Zalo tự tạo lại khi cần", "Zalo rebuilds it when needed"),
            yes("Zalo đang đóng", "Zalo is closed"),
        ],
        outcome: Phrase::new("Tin nhắn và file đã tải vẫn còn.", "Your messages and downloaded files stay."),
        mib: 188,
        files: 1320,
        largest: &[("Cache_Data", 170)],
        folder: r"C:\Users\an\AppData\Local\ZaloPC\Cache",
        way: Way::Recycle(&[("Cache_Data", 170, 1180), ("Code Cache", 18, 140)]),
        days: 1,
        guard: Guard { owners: vec!["zalo.exe"], ..Guard::default() },
    }
}

fn thumbnails() -> Spec {
    Spec {
        id: "thumb",
        rule: "thumbnail-cache",
        area: Area::Thumbnails,
        group: Group::Cache,
        name: Phrase::new("Ảnh thu nhỏ của Explorer", "File Explorer thumbnails"),
        reason: Phrase::new("Windows tự tạo lại", "Windows rebuilds them"),
        about: Phrase::new("Ảnh xem trước trong thư mục.", "The small preview pictures you see in folders."),
        evidence: vec![
            yes("Windows tự tạo lại", "Windows rebuilds them"),
            no("Thư mục nhiều ảnh sẽ hiện chậm lần đầu", "Big photo folders load slower at first"),
        ],
        outcome: Phrase::new("Ảnh gốc không đổi.", "Your original pictures stay the same."),
        mib: 310,
        files: 24,
        largest: &[("thumbcache_1280.db", 210)],
        folder: r"C:\Users\an\AppData\Local\Microsoft\Windows\Explorer",
        way: Way::Recycle(&[
            ("thumbcache_1280.db", 210, 1),
            ("thumbcache_768.db", 72, 1),
            ("ThumbCacheToDelete", 28, 22),
        ]),
        days: 1,
        guard: Guard::default(),
    }
}
