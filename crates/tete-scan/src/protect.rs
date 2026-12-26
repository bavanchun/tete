//! What is never offered for removal, whatever a rule says.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use tete_core::Drive;
use tete_core::host::Folders;

use crate::references::Key;

/// Forbidden wherever they turn up: history, keys, sessions, live data.
const NAMES: [&str; 36] = [
    ".git",
    ".hg",
    ".svn",
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    ".docker",
    ".claude",
    ".codex",
    "config.msi",
    "login data",
    "login data for account",
    "cookies",
    "web data",
    "local storage",
    "session storage",
    "indexeddb",
    "service worker",
    "sync data",
    "local extension settings",
    "logins.json",
    "key4.db",
    "places.sqlite",
    "network",
    "network license manager",
    "adsklicensing",
    "flexnet",
    "package cache",
    "windowsapps",
    "steamapps",
    "unsavedfiles",
    "installer2",
    "system volume information",
    "$recycle.bin",
];

/// Disks of virtual machines, WSL and Docker.
const DISKS: [&str; 5] = ["vhd", "vhdx", "vmdk", "vdi", "qcow2"];

/// Revit restores a central model from the folder beside it.
const REVIT_BACKUP: &str = "_backup";

/// Types of files that people make or keep. In a temporary folder this may be
/// the only copy left.
const PERSONAL: [&str; 62] = [
    "doc", "docx", "docm", "dot", "dotx", "xls", "xlsx", "xlsm", "xlsb", "ppt", "pptx", "pptm", "odt", "ods",
    "odp", "rtf", "pdf", "one", "asd", "wbk", "xlk", "rvt", "rfa", "rte", "rft", "dwg", "dxf", "dwt", "dgn",
    "ifc", "nwd", "nwc", "bak", "sv$", "ac$", "dwl", "dwl2", "skp", "skb", "3dm", "max", "blend", "psd",
    "ai", "edb", "sdb", "e2k", "s2k", "tekla", "zip", "rar", "7z", "mp4", "mkv", "mov", "avi", "mp3", "wav",
    "jpg", "jpeg", "png", "heic",
];

/// Folders inside a hidden settings folder of the home that hold nothing but
/// downloads.
const HIDDEN_CACHES: [&[&str]; 3] =
    [&[".cargo", "registry", "cache"], &[".cargo", "registry", "src"], &[".gradle", "caches"]];

fn is_one_of(name: &OsStr, list: &[&str]) -> bool {
    list.iter().any(|item| name.eq_ignore_ascii_case(item))
}

pub fn forbidden_name(name: &OsStr) -> bool {
    let bytes = name.as_encoded_bytes();
    let tail = bytes.len().saturating_sub(REVIT_BACKUP.len());
    is_one_of(name, &NAMES)
        || bytes[tail..].eq_ignore_ascii_case(REVIT_BACKUP.as_bytes())
        || Path::new(name).extension().is_some_and(|extension| is_one_of(extension, &DISKS))
}

/// Could a person have made this file, or want it back? Word names its rescue
/// copies `~WR…`.
pub fn personal(file: &Path) -> bool {
    let rescue = file.file_name().is_some_and(|name| {
        let bytes = name.as_encoded_bytes();
        bytes.starts_with(b"~$") || bytes.get(..3).is_some_and(|start| start.eq_ignore_ascii_case(b"~wr"))
    });
    rescue || file.extension().is_some_and(|extension| is_one_of(extension, &PERSONAL))
}

/// The places of this PC that are off limits.
pub struct Protected {
    /// Nothing inside may go, nor anything that contains one of these.
    closed: Vec<Key>,
    /// Neither these nor the things directly inside, but deeper is fine.
    tops: Vec<Key>,
    /// Not these themselves, nor anything that contains them.
    themselves: Vec<Key>,
    home: Option<PathBuf>,
}

impl Protected {
    /// `None` if a folder is unknown, because then the list has a hole.
    pub fn new(folders: &Folders) -> Option<Self> {
        let home = folders.home.as_ref()?;
        let (local, roaming) = (folders.local_data.as_ref()?, folders.roaming_data.as_ref()?);
        let shared = folders.program_data.as_ref()?;
        let drive = folders.system_drive.as_ref()?;
        if folders.programs.is_empty() {
            return None;
        }
        let mut closed: Vec<PathBuf> = vec![folders.system.clone()?];
        closed.extend(folders.programs.iter().cloned());
        closed.extend(folders.synced.iter().cloned());

        let autodesk = shared.join("Autodesk");
        closed.extend([
            shared.join("Package Cache"),
            shared.join("FLEXnet"),
            autodesk.join("ODIS"),
            autodesk.join("Uninstallers"),
            autodesk.join("AdskLicensing"),
            shared.join("NVIDIA Corporation").join("Installer2"),
        ]);
        for data in [local, roaming] {
            let microsoft = data.join("Microsoft");
            closed.extend(
                ["Credentials", "Protect", "Crypto", "Vault", "SystemCertificates"]
                    .map(|name| microsoft.join(name)),
            );
            closed.extend(["Packages", "Tete"].map(|name| data.join(name)));
        }

        let tops: Vec<PathBuf> = vec![drive.clone(), shared.clone(), home.clone()];
        let mut themselves: Vec<PathBuf> = Vec::new();
        if let Some(users) = home.parent() {
            themselves.push(users.to_owned());
            closed.extend(["Default", "Public"].map(|name| users.join(name)));
        }
        themselves.extend([
            folders.temp.clone()?,
            local.clone(),
            roaming.clone(),
            folders.desktop.clone()?,
            folders.documents.clone()?,
            folders.downloads.clone()?,
        ]);

        let keys = |paths: Vec<PathBuf>| paths.iter().map(|path| Key::new(path)).collect();
        Some(Self {
            closed: keys(closed),
            tops: keys(tops),
            themselves: keys(themselves),
            home: Some(home.clone()),
        })
    }

    /// Must this path stay, judging by where it is and what it is called?
    pub fn forbids(&self, path: &Path) -> bool {
        let plain = path.is_absolute()
            && !path.components().any(|part| matches!(part, Component::ParentDir | Component::CurDir));
        let (Some(parent), true) = (path.parent(), plain) else {
            return true;
        };
        let key = Key::new(path);
        let parent = Key::new(parent);
        path.iter().any(forbidden_name)
            || self.closed.iter().any(|place| key.within(place) || place.within(&key))
            || self.tops.iter().any(|place| place.within(&key) || parent == *place)
            || self.themselves.iter().any(|place| place.within(&key))
            || self.hidden(path)
    }

    /// Settings of tools live in folders like `~/.name`.
    fn hidden(&self, path: &Path) -> bool {
        let Some(home) = &self.home else { return false };
        let key = Key::new(path);
        let home = Key::new(home);
        let Some(parts) = key.parts_below(&home) else {
            return false;
        };
        let inside: Vec<&str> = parts.collect();
        let dotted = inside.first().is_some_and(|first| first.starts_with('.'));
        dotted
            && !HIDDEN_CACHES
                .iter()
                .any(|cache| inside.len() >= cache.len() && inside.iter().zip(*cache).all(|(a, b)| a == b))
    }
}

/// Is this one of the folders a system keeps for itself on any drive?
pub fn system_folder(name: &OsStr) -> bool {
    const SYSTEM: [&str; 8] = [
        "$recycle.bin",
        "system volume information",
        "recovery",
        "windows",
        "program files",
        "program files (x86)",
        "programdata",
        "config.msi",
    ];
    is_one_of(name, &SYSTEM)
}

/// The root of a drive as an absolute path: `C:` alone would mean "wherever we
/// are on C".
pub fn drive_root(drive: &Drive) -> PathBuf {
    absolute(&drive.root)
}

pub fn absolute(root: &Path) -> PathBuf {
    let text = root.to_string_lossy();
    if cfg!(windows) && text.ends_with(':') { PathBuf::from(format!("{text}\\")) } else { root.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> PathBuf {
        PathBuf::from(if cfg!(windows) { r"C:\" } else { "/" })
    }

    fn places() -> Protected {
        let home = base().join("Users").join("lan");
        Protected::new(&Folders {
            temp: Some(home.join("AppData").join("Local").join("Temp")),
            local_data: Some(home.join("AppData").join("Local")),
            roaming_data: Some(home.join("AppData").join("Roaming")),
            program_data: Some(base().join("ProgramData")),
            programs: vec![base().join("Program Files")],
            system: Some(base().join("Windows")),
            system_drive: Some(base()),
            desktop: Some(home.join("Desktop")),
            documents: Some(home.join("Documents")),
            downloads: Some(home.join("Downloads")),
            synced: vec![home.join("OneDrive")],
            home: Some(home),
        })
        .unwrap()
    }

    #[test]
    fn known_caches_are_allowed_and_their_neighbours_are_not() {
        let places = places();
        let home = base().join("Users").join("lan");
        let local = home.join("AppData").join("Local");
        for allowed in [
            local.join("Temp").join("a.tmp"),
            local.join("Vendor").join("Cache"),
            home.join("Documents").join("phim.mp4"),
            home.join(".cargo").join("registry").join("cache"),
            base().join("Autodesk").join("WI").join("123"),
        ] {
            assert!(!places.forbids(&allowed), "{}", allowed.display());
        }
        for refused in [
            base(),
            base().join("Autodesk"),
            base().join("Users"),
            home.clone(),
            home.join("Documents"),
            home.join("AppData"),
            home.join("OneDrive").join("a.mp4"),
            home.join(".cargo").join("bin"),
            home.join(".tool").join("cache"),
            local.join("Temp"),
            local.join("Packages").join("App").join("Cache"),
            local.join("Vendor").join("Default").join("IndexedDB"),
            home.join("Documents").join("model_backup").join("a.rvt"),
            base().join("ProgramData").join("Vendor"),
            base().join("ProgramData").join("Package Cache").join("x"),
            base().join("Windows").join("Installer").join("1.msi"),
            base().join("Program Files").join("App").join("a.log"),
            local.join("Temp").join("..").join("a"),
            PathBuf::from("a.tmp"),
        ] {
            assert!(places.forbids(&refused), "{}", refused.display());
        }
    }

    #[test]
    fn documents_and_rescue_copies_are_personal() {
        for name in ["Đồ án.docx", "a.SV$", "~WRD0001.tmp", "~$ao cao.tmp"] {
            assert!(personal(Path::new(name)), "{name}");
        }
        for name in ["wct1.tmp", "setup.log", "đ.tmp"] {
            assert!(!personal(Path::new(name)), "{name}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn hidden_home_dirs_match_regardless_of_case() {
        let places = places();
        assert!(places.forbids(Path::new(r"c:\users\lan\.cargo\bin")));
    }
}
