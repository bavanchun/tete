//! An invented PC after half a year of use. Nothing here comes from a real one.
//! The pictures in `examples/shots.rs` use it as well.

mod findings;

pub use findings::findings;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local, TimeZone};
use tete_core::{
    Battery, Drawing, DrawingKind, Drive, Finding, Gpu, Machine, Phrase, ProcessMemory, Record, RecordKind,
    RecordState, Scope, Sketch, StartupApp, Switch, Vitals,
};

const MB: u64 = 1 << 20;
const GB: u64 = 1 << 30;

type Pair = (&'static str, &'static str);

fn phrase((vi, en): Pair) -> Phrase {
    Phrase::new(vi, en)
}

pub fn at(day: u32, hour: u32, minute: u32) -> DateTime<Local> {
    Local.with_ymd_and_hms(2027, 6, day, hour, minute, 0).unwrap()
}

pub fn machine() -> Machine {
    Machine { name: "Laptop".into(), cpu: "Ryzen 7 170".into(), gpu: Some("RTX 4060".into()) }
}

fn drive(name: &str, total: u64, free: u64, system: bool) -> Drive {
    Drive { name: name.into(), root: PathBuf::from(format!("{name}:\\")), total, free, system }
}

pub fn vitals(tick: usize) -> Vitals {
    let wave = (tick as f32 * 0.31).sin() * 9.0 + (tick as f32 * 0.083).sin() * 16.0;
    let top = [
        ("Revit 2027", 4820),
        ("Brave", 1930),
        ("Windows", 1412),
        ("Zalo", 604),
        ("NVIDIA Overlay", 451),
        ("UniKey", 12),
    ];
    Vitals {
        cpu: 34.0 + wave,
        memory_used: 158 * GB / 10 * 71 / 100,
        memory_total: 158 * GB / 10,
        gpu: Some(Gpu { load: 22.0, celsius: Some(54.0) }),
        battery: Some(Battery { percent: 87, charging: true }),
        drives: vec![drive("C", 476 * GB, 46 * GB, true), drive("D", 932 * GB, 318 * GB, false)],
        top: top.iter().map(|&(name, mb)| ProcessMemory { name: name.into(), bytes: mb * MB }).collect(),
    }
}

fn app(name: &str, publisher: &str, enabled: bool, switch: Switch, what: Pair, without: Pair) -> StartupApp {
    StartupApp {
        id: format!("run/{name}"),
        name: name.into(),
        publisher: publisher.into(),
        enabled,
        scope: if switch == Switch::Here { Scope::User } else { Scope::Machine },
        switch,
        about: Some(phrase(what)),
        without: Some(phrase(without)),
        command: format!(r#""C:\Program Files\{name}\{name}.exe" --background"#),
    }
}

pub const PINS: [&str; 2] = ["run/UniKey", "run/Windows Security"];

pub fn startup() -> Vec<StartupApp> {
    use Switch::{Here, Settings};
    let mut apps = vec![
        app(
            "UniKey",
            "Phạm Kim Long",
            true,
            Here,
            ("Gõ tiếng Việt.", "Types Vietnamese."),
            ("Phải tự mở UniKey mỗi lần bật máy.", "You would open UniKey yourself every time."),
        ),
        app(
            "Windows Security",
            "Microsoft",
            false,
            Settings,
            (
                "Biểu tượng và thông báo của trình bảo vệ Windows.",
                "The icon and messages of the Windows protection.",
            ),
            (
                "Máy vẫn được bảo vệ, chỉ mất biểu tượng và thông báo.",
                "The PC stays protected, only the icon and messages are gone.",
            ),
        ),
        app(
            "Zalo",
            "VNG",
            true,
            Here,
            ("Mở sẵn Zalo khi bật máy.", "Opens Zalo when the PC starts."),
            ("Không nhận tin cho tới khi bạn mở Zalo.", "No messages until you open Zalo."),
        ),
        app(
            "Autodesk Access",
            "Autodesk",
            true,
            Settings,
            ("Kiểm tra và tải bản cập nhật cho Revit, AutoCAD.", "Checks for Revit and AutoCAD updates."),
            ("Vẫn cập nhật được khi bạn tự mở.", "You can still update when you open it yourself."),
        ),
        app(
            "Steam",
            "Valve",
            false,
            Here,
            ("Mở Steam ngay khi bật máy.", "Opens Steam when the PC starts."),
            ("Tự mở Steam khi muốn chơi.", "Open Steam when you want to play."),
        ),
        app(
            "OneDrive",
            "Microsoft",
            true,
            Here,
            ("Đồng bộ file lên đám mây.", "Syncs files to the cloud."),
            (
                "File không tự đồng bộ cho tới khi bạn mở OneDrive.",
                "Files do not sync until you open OneDrive.",
            ),
        ),
        app(
            "Logi Download Assistant",
            "Logitech",
            false,
            Settings,
            ("Gợi ý tải phần mềm khi cắm chuột.", "Offers software when a mouse is plugged in."),
            ("Chuột vẫn dùng bình thường.", "The mouse works as before."),
        ),
    ];
    let unknown = StartupApp {
        id: "run/unknown".into(),
        name: "hlpsvc32".into(),
        publisher: String::new(),
        about: None,
        without: None,
        command: r"C:\ProgramData\hlpsvc32\hlpsvc32.exe /start /silent".into(),
        ..apps[2].clone()
    };
    apps.push(unknown);
    apps
}

pub fn drawings() -> Vec<Drawing> {
    use DrawingKind::{AutoCad, Revit};
    let row = |(name, kind, release, kb, day, folder, backups, sample): (
        &str,
        DrawingKind,
        Option<u16>,
        u64,
        u32,
        &str,
        u32,
        bool,
    )| Drawing {
        path: PathBuf::from(format!(r"D:\Example\{folder}\{name}")),
        name: name.into(),
        kind,
        release,
        bytes: kb * 1024,
        modified: SystemTime::from(at(day, 9, 0)) + Duration::from_secs(kb % 97),
        folder: folder.into(),
        sample,
        backups,
    };
    [
        ("Đồ án BTCT 2 - Nhà 5 tầng.rvt", Revit, Some(2027), 192_400, 25, r"D:\Đồ án\BTCT 2", 7, false),
        ("Khung trục 3 - bố trí thép.dwg", AutoCad, Some(2018), 2480, 24, r"D:\Đồ án\BTCT 2", 0, false),
        ("Mặt bằng móng M1 đến M4.dwg", AutoCad, Some(2018), 1860, 21, r"D:\Đồ án\Nền móng", 0, false),
        ("Nhóm 4 - Chung cư, thầy gửi.rvt", Revit, Some(2024), 98_600, 18, "Downloads", 0, false),
        ("Trắc dọc tuyến Km0 đến Km2.dwg", AutoCad, Some(2018), 3120, 9, r"D:\Đồ án\Đường", 0, false),
        ("Thư viện cửa và lan can.rvt", Revit, Some(2027), 41_200, 5, r"D:\Thư viện", 1, false),
        ("Bình đồ khảo sát.dwg", AutoCad, None, 5210, 2, r"D:\Đồ án\Đường\Khảo sát\Lần 2", 0, false),
        ("Snowdon Towers Sample Architectural.rvt", Revit, Some(2027), 120_000, 1, "Revit 2027", 0, true),
        ("Snowdon Towers Sample Structural.rvt", Revit, Some(2027), 60_000, 1, "Revit 2027", 0, true),
        ("Blocks and Tables - Metric.dwg", AutoCad, Some(2018), 420, 1, "AutoCAD 2027", 0, true),
    ]
    .into_iter()
    .map(row)
    .collect()
}

/// A plan with walls, columns and a dimension line.
pub fn sketch(width: u32, height: u32) -> Sketch {
    let (w, h) = (width as i32, height as i32);
    let mut ink = vec![0; (width * height) as usize];
    let mut line = |x: i32, y: i32, len_x: i32, len_y: i32, value: u8| {
        for j in y.max(0)..(y + len_y).min(h) {
            for i in x.max(0)..(x + len_x).min(w) {
                ink[(j * w + i) as usize] = value;
            }
        }
    };
    for part in 0..=4 {
        line(w / 10 + part * w / 5, h / 6, 3, h * 2 / 3, 210);
        line(w / 10 + part * w / 5 - 4, h / 6 - 4, 11, 11, 255);
        line(w / 10 + part * w / 5 - 4, h * 5 / 6 - 4, 11, 11, 255);
    }
    for part in 0..=3 {
        line(w / 10, h / 6 + part * h * 2 / 9, w * 4 / 5, 3, 210);
    }
    line(w / 10, h / 10, w * 4 / 5, 1, 120);
    line(w * 3 / 10, h / 3, w / 5, 2, 160);
    Sketch { width, height, ink }
}

fn record(id: u64, day: u32, minute: u32, state: RecordState, kind: RecordKind) -> Record {
    Record { id, at: at(day, 8, minute), kind, state }
}

/// Newest first.
pub fn journal() -> Vec<Record> {
    use RecordState::{Final, Open, Undone};
    let zalo = |enabled| RecordKind::Startup { id: "run/Zalo".into(), name: "Zalo".into(), enabled };
    vec![
        record(6, 25, 12, Open, RecordKind::Pinned { name: "UniKey".into(), pinned: true }),
        record(5, 25, 5, Undone, zalo(false)),
        record(3, 14, 31, Final, RecordKind::Purged { items: 4, bytes: 2 * GB }),
        record(2, 14, 30, Final, RecordKind::Recycled { items: 4, bytes: 2 * GB, moved: Vec::new() }),
        record(1, 14, 2, Open, zalo(true)),
    ]
}

/// What the journal says after these findings went to the bin.
pub fn recycled(id: u64, findings: &[&Finding], state: RecordState) -> Record {
    let bytes = findings.iter().map(|f| f.bytes).sum();
    let moved = findings
        .iter()
        .flat_map(|f| f.targets.iter().map(move |t| (f, t)))
        .map(|(f, t)| tete_core::journal::Moved {
            finding: f.id.clone(),
            original: t.path.clone(),
            item: tete_core::TrashRef(f.id.clone()),
            identity: t.identity,
            bytes: t.bytes,
        })
        .collect();
    Record {
        id,
        at: at(25, 8, 25),
        kind: RecordKind::Recycled { items: findings.len() as u32, bytes, moved },
        state,
    }
}
