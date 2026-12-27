//! What lies in the Recycle Bin. Its contents belong to the user, so this only
//! says how much there is.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use tete_core::{Action, Area, Group, Phrase};

use super::items;
use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::{protect, words};

/// The bin of the system account. Nobody's files.
const SYSTEM_ACCOUNT: &str = "S-1-5-18";

pub fn run(scan: &Scan) {
    let mut thrown = Vec::new();
    for drive in scan.drives() {
        let bin = protect::drive_root(drive).join("$Recycle.Bin");
        // Other people's bins refuse to be read. That is no gap in the scan.
        let Ok(accounts) = fs::read_dir(&bin) else {
            continue;
        };
        for account in accounts.flatten() {
            let own = account.path();
            if account.file_name() != SYSTEM_ACCOUNT {
                thrown.extend(contents(scan, &own));
            }
        }
    }
    let count = thrown.len() as u64;
    Case::new(
        "win.recycle_bin",
        Area::RecycleBin,
        Group::Review,
        Text {
            name: Phrase::new("Thùng rác", "Recycle Bin"),
            about: Phrase::with(|lang| {
                let items = lang.many(count, "mục", "item", "items");
                lang.pick(
                    format!("{items} bạn đã xóa và còn lấy lại được."),
                    format!("{items} you deleted and can still get back."),
                )
            }),
            reason: Phrase::new("bạn tự dọn", "yours to empty"),
            outcome: Phrase::new(
                "Dọn Thùng rác trong File Explorer thì mới trống thêm chỗ.",
                "Empty the Recycle Bin in File Explorer to free this space.",
            ),
        },
    )
    .minus(Phrase::new("Dọn rồi thì không lấy lại được", "Once emptied, nothing can be restored"))
    .action(Action::Report)
    .close(scan, thrown);
}

/// `$R…` is the thing itself, `$I…` beside it remembers its old name.
fn contents(scan: &Scan, own: &Path) -> Vec<Item> {
    let Ok(entries) = fs::read_dir(own) else {
        return Vec::new();
    };
    let things = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| words::file_name(path).starts_with("$R"))
        .collect();
    items(scan, own, things)
        .into_iter()
        .map(|item| {
            let note = item.path.with_file_name(item.name.replacen("$R", "$I", 1));
            match old_name(&note) {
                Some(name) => item.named(name),
                None => item,
            }
        })
        .collect()
}

fn old_name(note: &Path) -> Option<String> {
    /// Version, size and time of deletion.
    const FIXED: usize = 24;
    const MOST_BYTES: u64 = 128 * 1024;
    let mut bytes = Vec::new();
    File::open(note).ok()?.take(MOST_BYTES).read_to_end(&mut bytes).ok()?;
    let name = match u64::from_le_bytes(*bytes.first_chunk()?) {
        1 => bytes.get(FIXED..)?,
        // Since version 2 the length of the path comes before the path.
        2 => {
            let rest = bytes.get(FIXED..)?;
            let units = u32::from_le_bytes(*rest.first_chunk()?) as usize;
            rest.get(4..)?.get(..units.checked_mul(2)?)?
        }
        _ => return None,
    };
    let units: Vec<u16> = name
        .as_chunks()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    let path = String::from_utf16_lossy(&units);
    path.rsplit('\\').next().filter(|name| !name.is_empty()).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use tete_core::{Action, Area, Group};

    use crate::testing::{MB, Pc};

    fn note(path: &str) -> Vec<u8> {
        let mut bytes = vec![2, 0, 0, 0, 0, 0, 0, 0];
        bytes.extend([0; 16]);
        bytes.extend((path.encode_utf16().count() as u32 + 1).to_le_bytes());
        bytes.extend(path.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        bytes
    }

    #[test]
    fn the_bin_is_reported_with_the_old_names_and_never_offered() {
        let pc = Pc::new();
        pc.file("$Recycle.Bin/S-1-5-21-7/$RABC123.mp4", 6 * MB, 3);
        pc.data("$Recycle.Bin/S-1-5-21-7/$IABC123.mp4", &note(r"D:\Bài giảng\Tuần 4.mp4"), 3);
        let bin = pc.scan(Area::RecycleBin).rule("win.recycle_bin");
        assert_eq!(bin.group, Group::Review);
        assert_eq!(bin.action, Action::Report);
        assert!(!bin.selectable());
        assert_eq!(bin.bytes, 6 * MB);
    }

    #[test]
    fn an_empty_bin_is_not_mentioned() {
        let pc = Pc::new();
        pc.file("$Recycle.Bin/S-1-5-21-7/desktop.ini", 129, 3);
        pc.file("$Recycle.Bin/S-1-5-18/$RSYS.bin", 6 * MB, 3);
        assert!(pc.scan(Area::RecycleBin).none("win.recycle_bin"));
    }

    #[test]
    fn the_old_name_comes_from_the_note() {
        let pc = Pc::new();
        pc.data("n/$IABC123.mp4", &note(r"D:\Bài giảng\Tuần 4.mp4"), 3);
        let name = super::old_name(&pc.path("n/$IABC123.mp4"));
        assert_eq!(name.as_deref(), Some("Tuần 4.mp4"));
    }

    #[test]
    fn a_damaged_note_gives_no_name() {
        let good = note(r"D:\Tuần 4.mp4");
        let mut other_version = good.clone();
        other_version[4] = 1;
        let cut = good[..good.len() - 6].to_vec();
        let pc = Pc::new();
        for (index, bytes) in [other_version, cut, good[..26].to_vec(), Vec::new()].iter().enumerate() {
            pc.data(&format!("n/{index}"), bytes, 3);
            assert_eq!(super::old_name(&pc.path(&format!("n/{index}"))), None, "{index}");
        }
    }
}
