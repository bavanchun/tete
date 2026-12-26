//! Questions about files, asked about files that these tests make themselves.

#![cfg(windows)]
// Clippy does not count helper functions in here as tests.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tete_core::Host;
use tete_platform::host::SystemHost;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let temp = SystemHost.folders().temp.unwrap();
        let path = temp.join(format!("tete-host-test-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, name).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn junction(at: &Path, to: &Path) {
    let done = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([at, to])
        .stdout(Stdio::null())
        .status();
    assert!(done.unwrap().success());
}

#[test]
fn the_known_folders_of_windows_are_all_found() {
    let folders = SystemHost.folders();
    for folder in [
        &folders.home,
        &folders.temp,
        &folders.local_data,
        &folders.roaming_data,
        &folders.program_data,
        &folders.system,
        &folders.system_drive,
        &folders.desktop,
        &folders.documents,
        &folders.downloads,
    ] {
        assert!(folder.as_ref().is_some_and(|path| path.is_absolute()));
    }
    assert!(!folders.programs.is_empty());
    let drives = SystemHost.drives();
    assert_eq!(drives.iter().filter(|drive| drive.system).count(), 1);
}

#[test]
fn this_very_program_is_running() {
    let processes = SystemHost.processes().unwrap();
    let me = std::env::current_exe().unwrap();
    assert!(processes.iter().any(|p| p.path.as_ref() == Some(&me)));
}

#[test]
fn identity_survives_a_rename_and_differs_between_files() {
    let scratch = Scratch::new("identity");
    let (a, b) = (scratch.file("a"), scratch.file("b"));
    let first = SystemHost.identity(&a).unwrap();
    assert_ne!(Some(first), SystemHost.identity(&b));
    let moved = scratch.0.join("c");
    fs::rename(&a, &moved).unwrap();
    assert_eq!(SystemHost.identity(&moved), Some(first));
    assert_eq!(SystemHost.identity(&a), None);
}

#[test]
fn a_junction_is_a_detour_with_its_own_identity() {
    let scratch = Scratch::new("junction");
    let (real, link) = (scratch.0.join("real"), scratch.0.join("link"));
    fs::create_dir(&real).unwrap();
    junction(&link, &real);
    assert_eq!(SystemHost.detour(&real), Some(false));
    assert_eq!(SystemHost.detour(&link), Some(true));
    assert_ne!(SystemHost.identity(&real), SystemHost.identity(&link));
    assert_eq!(SystemHost.detour(&scratch.0.join("missing")), None);
}

#[test]
fn an_open_file_is_in_use_whatever_it_shares() {
    let scratch = Scratch::new("open");
    let file = scratch.file("a");
    assert_eq!(SystemHost.in_use(&file), Some(false));
    for share in [0, 1, 7] {
        let open = fs::OpenOptions::new().read(true).share_mode(share).open(&file);
        let open = open.unwrap();
        assert_eq!(SystemHost.in_use(&file), Some(true), "{share}");
        drop(open);
    }
    assert_eq!(SystemHost.in_use(&file), Some(false));
    // Asking changed nothing.
    assert_eq!(fs::read_to_string(&file).unwrap(), "a");
    assert_eq!(SystemHost.in_use(&scratch.0.join("missing")), None);
}

#[test]
fn a_running_program_is_in_use_even_when_read_only() {
    let scratch = Scratch::new("running");
    for read_only in [false, true] {
        let program = scratch.0.join(format!("wait-{read_only}.exe"));
        let system = SystemHost.folders().system.unwrap();
        fs::copy(system.join(r"System32\waitfor.exe"), &program).unwrap();
        let mut rights = fs::metadata(&program).unwrap().permissions();
        rights.set_readonly(read_only);
        fs::set_permissions(&program, rights).unwrap();
        assert_eq!(SystemHost.in_use(&program), Some(false));

        let mut running = Command::new(&program)
            .args(["/t", "30", "TeTeTestSignalThatNeverComes"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let answer = SystemHost.in_use(&program);
        running.kill().unwrap();
        running.wait().unwrap();
        assert_eq!(answer, Some(true), "read-only: {read_only}");
    }
}

#[test]
fn odd_names_and_long_paths_are_taken_literally() {
    let scratch = Scratch::new("names");
    let literal = |path: &Path| PathBuf::from(format!(r"\\?\{}", path.display()));
    let plain = scratch.file("same");
    let dotted = scratch.0.join("same.");
    fs::write(literal(&dotted), "dot").unwrap();
    assert_ne!(SystemHost.identity(&plain), SystemHost.identity(&dotted));

    let mut deep = scratch.0.clone();
    for _ in 0..3 {
        deep.push("d".repeat(120));
    }
    fs::create_dir_all(literal(&deep)).unwrap();
    assert!(SystemHost.identity(&deep).is_some());
    assert_eq!(SystemHost.detour(&deep), Some(false));
    fs::remove_file(literal(&dotted)).unwrap();
}
