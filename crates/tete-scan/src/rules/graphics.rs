//! Shaders that graphics drivers have compiled and can compile again.

use std::path::PathBuf;

use tete_core::{Area, Group, Guard, Phrase};

use super::{all, idle, items, under};
use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::{walk, words};

/// Below the user's local data folder.
const LOCAL: [(&str, &str); 9] = [
    ("NVIDIA", "DXCache"),
    ("NVIDIA", "GLCache"),
    ("NVIDIA", "OptixCache"),
    ("AMD", "DX9Cache"),
    ("AMD", "DxCache"),
    ("AMD", "DxcCache"),
    ("AMD", "VkCache"),
    ("AMD", "GLCache"),
    ("Intel", "ShaderCache"),
];
/// Below its sibling for programs with few rights.
const LOW: [(&str, &str); 3] =
    [("NVIDIA", "DXCache"), ("NVIDIA/PerDriverVersion", "DXCache"), ("Intel", "ShaderCache")];
/// DirectX keeps one folder per program here.
const DIRECTX: &str = "D3DSCache";

pub fn run(scan: &Scan) {
    let Some(local) = scan.folders.local_data.clone() else {
        return;
    };
    let mut caches: Vec<Item> = Vec::new();
    let mut collect = |base: PathBuf, places: &[(&str, &str)]| {
        for (vendor, name) in places {
            let root = under(&base, vendor);
            let maker = vendor.split('/').next().unwrap_or(vendor);
            caches.extend(
                items(scan, &root, vec![root.join(name)])
                    .into_iter()
                    .map(|item| item.named(format!("{maker} {name}"))),
            );
        }
    };
    collect(local.clone(), &LOCAL);
    collect(local.with_file_name("LocalLow"), &LOW);
    let directx = local.join(DIRECTX);
    let programs = walk::folders(scan, &directx);
    caches.extend(items(scan, &directx, programs).into_iter().map(|item| item.named(DIRECTX)));
    caches.retain(|item| item.tree.files > 0);

    let answers: Vec<Option<bool>> = caches.iter().map(|item| idle(scan, &item.path)).collect();
    let (busy, free): (Vec<_>, Vec<_>) =
        caches.into_iter().zip(answers.iter().copied()).partition(|(_, answer)| *answer == Some(false));
    let known = all(free.iter().map(|(_, answer)| *answer));
    report_free(scan, free.into_iter().map(|(item, _)| item).collect(), known);
    report_busy(scan, busy.into_iter().map(|(item, _)| item).collect());
}

fn text() -> Text {
    Text {
        name: Phrase::new("Bộ nhớ đệm đồ họa", "Graphics cache"),
        about: Phrase::new(
            "Phần đồ họa mà card màn hình đã chuẩn bị sẵn cho từng ứng dụng.",
            "Graphics that your card has prepared in advance for each app.",
        ),
        reason: Phrase::new("game tự tạo lại", "games rebuild it"),
        outcome: Phrase::new(
            "Game và phần mềm 3D mở lần đầu có thể khựng vài giây.",
            "Games and 3D apps may pause for a few seconds the first time they open.",
        ),
    }
}

fn report_free(scan: &Scan, items: Vec<Item>, known: Option<bool>) {
    Case::new("win.gpu.shader", Area::Graphics, Group::Cache, text())
        .plus(Phrase::new("Driver tự tạo lại khi cần", "The driver rebuilds it when needed"))
        .plus(Phrase::new("Không phải driver", "Not the driver itself"))
        .prove(known, words::not_in_use(), words::in_use())
        .guard(Guard::default())
        .close(scan, items);
}

fn report_busy(scan: &Scan, items: Vec<Item>) {
    let text = Text {
        name: Phrase::new("Bộ nhớ đệm đồ họa đang dùng", "Graphics cache in use"),
        reason: Phrase::new("đang có app dùng", "an app is using it"),
        outcome: Phrase::new("Đóng game và phần mềm 3D rồi bấm R.", "Close games and 3D apps, then press R."),
        ..text()
    };
    Case::new("win.gpu.shader.busy", Area::Graphics, Group::Hold, text)
        .minus(words::in_use())
        .close(scan, items);
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::testing::{MB, Pc};

    #[test]
    fn free_caches_go_and_open_ones_wait() {
        let mut pc = Pc::new();
        pc.file("Local/NVIDIA/GLCache/a/b.bin", 3 * MB, 0);
        pc.file("Local/D3DSCache/169934728b9a5918/x.val", 2 * MB, 0);
        pc.file("Local/NVIDIA/DXCache/c.nvph", 4 * MB, 0);
        pc.file("Local/NVIDIA/Profiles/d.bin", 9 * MB, 0);
        pc.hold("Local/NVIDIA/DXCache/c.nvph");
        let found = pc.scan(Area::Graphics);
        let free = found.rule("win.gpu.shader");
        assert_eq!(free.group, Group::Cache);
        assert_eq!(free.bytes, 5 * MB);
        assert_eq!(free.targets.len(), 2);
        let busy = found.rule("win.gpu.shader.busy");
        assert_eq!(busy.group, Group::Hold);
        assert_eq!(busy.bytes, 4 * MB);
    }

    #[test]
    fn not_knowing_whether_it_is_open_is_not_enough() {
        let mut pc = Pc::new();
        pc.file("Local/AMD/DxCache/a", 3 * MB, 0);
        pc.host.knows_open_files = false;
        let found = pc.scan(Area::Graphics);
        assert_eq!(found.rule("win.gpu.shader").group, Group::Review);
    }
}
