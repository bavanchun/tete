//! Folders that Windows looks after itself. Only their size is reported.

use std::path::PathBuf;

use tete_core::{Action, Area, Group, Phrase};

use super::{items, under};
use crate::case::{Case, Text};
use crate::context::Scan;

const CLEANUP_PAGE: &str = "ms-settings:storagesense";

struct Place {
    rule: &'static str,
    folder: Option<PathBuf>,
    text: Text,
    against: Phrase,
    /// Windows offers to clear it on a settings page.
    cleaned_by_windows: bool,
}

pub fn run(scan: &Scan) {
    let system = scan.folders.system.as_ref();
    let windows = |below: &str| system.map(|system| under(system, below));
    let places = [
        Place {
            rule: "win.update.download",
            folder: windows("SoftwareDistribution/Download"),
            text: Text {
                name: Phrase::new("File của Windows Update", "Windows Update files"),
                about: Phrase::new(
                    "Bản cập nhật Windows đã tải về.",
                    "Windows updates that have been downloaded.",
                ),
                reason: cleaned_by_windows(),
                outcome: Phrase::new(
                    "Windows tự dọn khi không cần nữa.",
                    "Windows cleans it up when it's no longer needed.",
                ),
            },
            against: belongs_to_windows(),
            cleaned_by_windows: true,
        },
        Place {
            rule: "win.msi.orphan",
            folder: windows("Installer"),
            text: Text {
                name: Phrase::new("Kho gỡ cài đặt của Windows", "Windows uninstall store"),
                about: Phrase::new(
                    "Bản lưu Windows dùng khi sửa hoặc gỡ phần mềm.",
                    "Copies Windows uses to repair or uninstall apps.",
                ),
                reason: Phrase::new("Windows cần để gỡ", "needed to uninstall"),
                outcome: Phrase::new(
                    "Không bao giờ nên xóa tay thư mục này.",
                    "Never delete anything in this folder by hand.",
                ),
            },
            against: belongs_to_windows(),
            cleaned_by_windows: false,
        },
        Place {
            rule: "win.update.log",
            folder: windows("Logs/CBS"),
            text: Text {
                name: Phrase::new("Nhật ký cập nhật Windows", "Windows update logs"),
                about: Phrase::new(
                    "Windows ghi lại từng lần cài thành phần và bản cập nhật.",
                    "What Windows writes down when it installs parts and updates.",
                ),
                reason: cleaned_by_windows(),
                outcome: Phrase::new(
                    "Windows tự nén và bỏ nhật ký cũ.",
                    "Windows compresses and drops old logs itself.",
                ),
            },
            against: belongs_to_windows(),
            cleaned_by_windows: true,
        },
        Place {
            rule: "win.update.previous",
            folder: scan.folders.system_drive.as_ref().map(|drive| drive.join("Windows.old")),
            text: Text {
                name: Phrase::new("Bản Windows trước", "Previous Windows"),
                about: Phrase::new(
                    "Bản cũ được giữ lại sau lần nâng cấp lớn.",
                    "The old version, kept after a major upgrade.",
                ),
                reason: cleaned_by_windows(),
                outcome: Phrase::new(
                    "Windows tự bỏ sau một thời gian. Bỏ sớm thì không quay lại bản cũ được.",
                    "Windows removes it after a while. Without it you cannot go back.",
                ),
            },
            against: Phrase::new(
                "Cần có để quay lại bản Windows trước",
                "Needed to go back to the previous Windows",
            ),
            cleaned_by_windows: true,
        },
    ];
    for place in places {
        report(scan, place);
    }
}

fn cleaned_by_windows() -> Phrase {
    Phrase::new("Windows tự dọn", "Windows cleans it up")
}

fn belongs_to_windows() -> Phrase {
    Phrase::new("Thuộc thư mục Windows, Tê Tê để yên", "In the Windows folder, so left alone")
}

fn report(scan: &Scan, place: Place) {
    let Some(folder) = place.folder else { return };
    let items = items(scan, &folder, vec![folder.clone()]);
    Case::new(place.rule, Area::WindowsUpdate, Group::Hold, place.text)
        .minus(place.against)
        .action(if place.cleaned_by_windows { Action::OpenUri(CLEANUP_PAGE) } else { Action::Report })
        .reveal(&folder)
        .close(scan, items);
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::testing::{MB, Pc};

    #[test]
    fn windows_folders_are_shown_and_never_offered() {
        let pc = Pc::new();
        pc.file("Windows/SoftwareDistribution/Download/a/b.cab", 5 * MB, 90);
        pc.file("Windows/Installer/1a2b.msi", 3 * MB, 390);
        let found = pc.scan(Area::WindowsUpdate);
        for (rule, bytes) in [("win.update.download", 5 * MB), ("win.msi.orphan", 3 * MB)] {
            let finding = found.rule(rule);
            assert_eq!((finding.group, finding.bytes), (Group::Hold, bytes));
            assert!(finding.targets.is_empty());
        }
        assert!(found.none("win.update.previous"));
    }
}
