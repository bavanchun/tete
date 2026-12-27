//! Preview pictures and icons that File Explorer keeps. Explorer runs as long
//! as someone is signed in, so in practice this is only ever reported.

use tete_core::{Area, Group, Guard, Phrase};

use super::{all, items, under};
use crate::case::{Case, Text};
use crate::context::Scan;
use crate::{walk, words};

const EXPLORER: [&str; 1] = ["explorer.exe"];

pub fn run(scan: &Scan) {
    let Some(local) = &scan.folders.local_data else {
        return;
    };
    let folder = under(local, "Microsoft/Windows/Explorer");
    let files = walk::children(scan, &folder, |entry| {
        let name = entry.text().to_lowercase();
        entry.is_file()
            && (name.starts_with("thumbcache_") || name.starts_with("iconcache_"))
            && name.ends_with(".db")
    });
    let free = all(scan.free(&files));
    let closed = scan.closed(&EXPLORER);
    let items = items(scan, &folder, files);
    Case::new(
        "win.explorer.thumbnail",
        Area::Thumbnails,
        Group::Cache,
        Text {
            name: Phrase::new("Ảnh thu nhỏ của Explorer", "File Explorer thumbnails"),
            about: Phrase::new(
                "Ảnh xem trước trong thư mục.",
                "The small preview pictures you see in folders.",
            ),
            reason: Phrase::new("Windows tự tạo lại", "Windows rebuilds them"),
            outcome: Phrase::new("Ảnh gốc không đổi.", "Your original pictures stay the same."),
        },
    )
    .plus(Phrase::new("Windows tự tạo lại", "Windows rebuilds them"))
    .prove(
        closed,
        words::is_closed("Explorer"),
        Phrase::new("Explorer luôn mở và giữ các file này", "Explorer is always open and holds these files"),
    )
    .prove(free, words::not_in_use(), words::in_use())
    .caveat(Phrase::new("Thư mục nhiều ảnh sẽ hiện chậm lần đầu", "Big photo folders load slower at first"))
    .wait_while(
        closed == Some(false),
        Phrase::new("Explorer đang giữ", "Explorer holds them"),
        Phrase::new(
            "Muốn dọn thì mở Cài đặt, vào Lưu trữ rồi File tạm thời.",
            "To clear them, open Settings, then Storage and Temporary files.",
        ),
    )
    .guard(Guard { owners: EXPLORER.to_vec(), ..Guard::default() })
    .reveal(&folder)
    .close(scan, items);
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::testing::{MB, Pc};

    #[test]
    fn explorer_holds_its_pictures_while_it_runs() {
        let mut pc = Pc::new();
        let folder = "Local/Microsoft/Windows/Explorer";
        pc.file(&format!("{folder}/thumbcache_256.db"), 4 * MB, 0);
        pc.file(&format!("{folder}/ExplorerStartupLog.etl"), 4 * MB, 0);
        let found = pc.scan(Area::Thumbnails).rule("win.explorer.thumbnail");
        assert_eq!((found.group, found.bytes), (Group::Cache, 4 * MB));
        pc.run("Windows/explorer.exe");
        let found = pc.scan(Area::Thumbnails).rule("win.explorer.thumbnail");
        assert_eq!(found.group, Group::Hold);
    }

    #[test]
    fn pictures_that_are_or_may_be_open_are_not_offered_as_a_cache() {
        const PICTURES: &str = "Local/Microsoft/Windows/Explorer/thumbcache_256.db";
        type Doubt = fn(&mut Pc);
        let doubts: [Doubt; 3] =
            [|pc| pc.hold(PICTURES), |pc| pc.host.knows_open_files = false, |pc| pc.host.processes = None];
        for doubt in doubts {
            let mut pc = Pc::new();
            pc.file(PICTURES, 4 * MB, 0);
            let cache = pc.scan(Area::Thumbnails).rule("win.explorer.thumbnail");
            assert_eq!((cache.group, cache.guard.owners), (Group::Cache, vec!["explorer.exe"]));
            doubt(&mut pc);
            let found = pc.scan(Area::Thumbnails).rule("win.explorer.thumbnail");
            assert_eq!(found.group, Group::Review);
        }
    }
}
