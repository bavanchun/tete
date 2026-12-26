//! Switching, tried on a registry key and a folder that each test creates for
//! itself and removes. The real entries are never involved.

use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SAM_FLAGS};

use super::*;

/// The only place under `HKEY_CURRENT_USER` that these tests write to.
const PREFIX: &str = r"Software\TeteTest-";

struct Sandbox {
    key: String,
    folder: PathBuf,
    places: Places,
}

impl Sandbox {
    fn new() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let unique = format!(
            "{}-{}-{}",
            std::process::id(),
            approved::now().as_nanos(),
            MADE.fetch_add(1, Ordering::Relaxed)
        );
        let key = format!("{PREFIX}{unique}");
        let folder = std::env::temp_dir().join(format!("tete-test-startup-{unique}"));
        std::fs::create_dir(&folder).unwrap();
        let places = Places {
            user_root: format!(r"{key}\"),
            user_folder: Some(folder.clone()),
            common_folder: None,
        };
        Self {
            key,
            folder,
            places,
        }
    }

    fn entry(&self, name: &str, line: &str) {
        let path = format!("{}{RUN}", self.places.user_root);
        let run = Key::create(HKEY_CURRENT_USER, &path).unwrap();
        run.set_text(name, line).unwrap();
    }

    fn record(&self, list: &str, name: &str, value: &[u8]) {
        let path = format!(r"{}{APPROVED}\{list}", self.places.user_root);
        let key = Key::create(HKEY_CURRENT_USER, &path).unwrap();
        key.set_binary(name, value).unwrap();
    }

    fn read(&self, path: &str, name: &str) -> Option<Vec<u8>> {
        let path = format!("{}{path}", self.places.user_root);
        let key = Key::open(HKEY_CURRENT_USER, &path, REG_SAM_FLAGS(0)).unwrap()?;
        key.value(name).unwrap().map(|value| value.data)
    }

    fn recorded(&self, list: &str, name: &str) -> Option<Vec<u8>> {
        self.read(&format!(r"{APPROVED}\{list}"), name)
    }

    fn entries(&self) -> Vec<StartupApp> {
        in_apartment(|| {
            user_entries(&self.places)
                .into_iter()
                .map(entry::describe)
                .collect()
        })
        .unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        if self.key.starts_with(PREFIX) {
            let _ = Key::delete_tree(HKEY_CURRENT_USER, &self.key);
        }
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn an_entry_is_switched_off_and_on_again() {
    let sandbox = Sandbox::new();
    let line = r#""C:\no\such\sample.exe" -quiet"#;
    sandbox.entry("Sample", line);
    let written = sandbox.read(RUN, "Sample");

    let listed = sandbox.entries();
    assert_eq!(listed.len(), 1);
    let entry = &listed[0];
    assert_eq!(entry.id, "user-run:Sample");
    assert_eq!(entry.name, "Sample");
    assert_eq!(entry.command, line);
    assert!(entry.enabled);
    assert_eq!((entry.scope, entry.switch), (Scope::User, Switch::Here));

    // On already, so there is nothing to record.
    assert_eq!(set(&sandbox.places, &entry.id, true), Ok(()));
    assert_eq!(sandbox.recorded("Run", "Sample"), None);

    assert_eq!(set(&sandbox.places, &entry.id, false), Ok(()));
    let off = sandbox.recorded("Run", "Sample").unwrap();
    assert_eq!((off.len(), off[0]), (12, 3));
    assert!(!sandbox.entries()[0].enabled);

    assert_eq!(set(&sandbox.places, &entry.id, true), Ok(()));
    let on = sandbox.recorded("Run", "Sample").unwrap();
    assert_eq!(on, [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert!(sandbox.entries()[0].enabled);

    assert_eq!(sandbox.read(RUN, "Sample"), written);
}

#[test]
fn a_file_in_the_startup_folder_can_be_switched() {
    let sandbox = Sandbox::new();
    std::fs::write(sandbox.folder.join("tool.cmd"), "rem").unwrap();
    std::fs::write(sandbox.folder.join("desktop.ini"), "").unwrap();

    let listed = sandbox.entries();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "user-folder:tool.cmd");
    assert_eq!(listed[0].name, "tool");

    assert_eq!(set(&sandbox.places, &listed[0].id, false), Ok(()));
    let off = sandbox.recorded("StartupFolder", "tool.cmd").unwrap();
    assert_eq!(off[0], 3);
    assert!(!sandbox.entries()[0].enabled);
    assert!(sandbox.folder.join("tool.cmd").is_file());
}

#[test]
fn a_record_in_an_unknown_form_is_left_alone() {
    let sandbox = Sandbox::new();
    sandbox.entry("Sample", "sample.exe");
    let odd = [3, 0, 0, 0, 9, 9, 9, 9];
    sandbox.record("Run", "Sample", &odd);

    let entry = &sandbox.entries()[0];
    assert_eq!(entry.switch, Switch::Settings);
    assert!(!entry.enabled);
    assert_eq!(
        set(&sandbox.places, &entry.id, true),
        Err(StartupError::UnknownFormat)
    );
    assert_eq!(sandbox.recorded("Run", "Sample"), Some(odd.to_vec()));
}

#[test]
fn only_the_users_own_existing_entries_are_switched() {
    let sandbox = Sandbox::new();
    std::fs::write(sandbox.folder.join("tool.cmd"), "rem").unwrap();
    let try_to = |id: &str| set(&sandbox.places, id, false);
    for id in ["machine-run:x", "machine-run32:x", "task:\\x"] {
        assert_eq!(try_to(id), Err(StartupError::NotSwitchable), "{id}");
    }
    let inside = format!(
        r"user-folder:..\{}\tool.cmd",
        sandbox.folder.file_name().unwrap().display()
    );
    for id in ["user-run:missing", "user-folder:missing", "nonsense", &inside] {
        assert_eq!(try_to(id), Err(StartupError::NotFound), "{id}");
    }
    assert_eq!(sandbox.recorded("Run", "missing"), None);
}
