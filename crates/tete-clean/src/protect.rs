//! The list of things that are never touched, whatever a rule says.
//!
//! Pure: it compares names and never looks at the disk.

use std::path::{Path, PathBuf};

use tete_core::host::Folders;

use crate::place::Place;

/// Names that mean "stop" wherever they appear, at the target, above it or
/// inside it.
const NAMES: &[&str] = &[
    // Windows
    "$recycle.bin",
    "system volume information",
    "$winreagent",
    "config.msi",
    // Installing and removing software
    "installer2",
    "uninstallers",
    "package cache",
    "network license manager",
    "windowsapps",
    // Keys and passwords
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    ".docker",
    "login data",
    "login data for account",
    "cookies",
    "web data",
    "local state",
    "local storage",
    "session storage",
    "indexeddb",
    "service worker",
    "sync data",
    "local extension settings",
    "logins.json",
    "key4.db",
    "places.sqlite",
    "cookies.sqlite",
    // Work and play
    ".git",
    ".hg",
    ".svn",
    ".claude",
    ".codex",
    "steamapps",
    "epic games",
    "rockstar games",
    "saved games",
    "my games",
    "unsavedfiles",
];

/// Ordinary words that only mean something inside a browser's own data.
const BROWSER_NAMES: &[&str] = &["network", "extensions"];
const BROWSER_ROOTS: &[&str] =
    &["user data", "ebwebview", "htmlcache", "profiles", "opera stable", "discord", "teams"];

/// The same, but so ordinary that they only count where programs keep their
/// data: Visual Studio Code, and the browser inside other programs.
const APP_BROWSER_ROOTS: &[&str] = &["code", "browser"];

/// Folders inside a hidden settings folder of the home that hold nothing but
/// downloads.
const HIDDEN_CACHES: &[&[&str]] =
    &[&[".cargo", "registry", "cache"], &[".cargo", "registry", "src"], &[".gradle", "caches"]];

/// Virtual disks, mailboxes, and what is left of a drawing after a crash.
const ENDINGS: &[&str] =
    &[".vhd", ".vhdx", ".avhdx", ".vmdk", ".vdi", ".qcow2", ".pst", ".ost", ".sv$", ".ac$", ".asd", ".wbk"];

/// Word's temporary copies of open documents.
const WORD_STARTS: &[&str] = &["~$", "~wr"];

/// Beside a central model Revit keeps `<name>_backup`.
const REVIT_BACKUP: &str = "_backup";

/// Names that are special only at the top of a drive or of the whole system.
const AT_THE_TOP: &[&str] =
    &["recovery", "boot", "efi", "perflogs", "pagefile.sys", "hiberfil.sys", "swapfile.sys"];

/// Folders that a cloud service puts into the home folder.
const CLOUD_STARTS: &[&str] = &[
    "onedrive",
    "dropbox",
    "google drive",
    "googledrive",
    "my drive",
    "icloud",
    "nextcloud",
    "mega",
    "box sync",
];

/// Below the folder for local or roaming app data.
const APP_DATA: &[&str] = &[
    "Microsoft/Credentials",
    "Microsoft/Protect",
    "Microsoft/Crypto",
    "Microsoft/Vault",
    "Microsoft/SystemCertificates",
    "Microsoft/Outlook",
    "Microsoft/Office",
    "Packages",
    "Docker",
    "wsl",
    "lxss",
    "Code/User",
    "Thunderbird",
    "Telegram Desktop",
    "Signal",
    "WhatsApp",
    "ZaloPC",
    "ZaloData",
    "ViberPC",
    // The journal and the settings of Tê Tê.
    "Tete",
];

/// Below the folder for data shared by all users.
const PROGRAM_DATA: &[&str] = &[
    "Microsoft",
    "Package Cache",
    "Packages",
    "Autodesk/ODIS",
    "Autodesk/Uninstallers",
    "Autodesk/AdskLicensing",
    "FLEXnet",
    "NVIDIA Corporation/Installer2",
    "NVIDIA Corporation/Uninstall",
    "Docker",
    "DockerDesktop",
];

/// The protected places of one computer.
#[derive(Debug, Clone)]
pub struct Protected {
    /// Nothing at or below these may go.
    closed: Vec<Place>,
    /// These and what is directly inside must stay. Deeper is allowed.
    top_kept: Vec<Place>,
    /// These must stay themselves. What is inside is allowed.
    kept: Vec<Place>,
    home: Place,
    system_drive: Place,
    temp: Place,
    /// The folders that hold local and roaming app data.
    app_data: Vec<Place>,
    /// Where the profiles of all users lie.
    users: Option<Place>,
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

        let mut closed = vec![folders.system.clone()?];
        closed.extend(folders.programs.iter().cloned());
        closed.extend(folders.synced.iter().cloned());
        closed.extend(below(local, APP_DATA));
        closed.extend(below(roaming, APP_DATA));
        closed.extend(below(shared, PROGRAM_DATA));

        let top_kept = [drive, home, shared];
        let temp = folders.temp.as_ref()?;
        let kept = [
            local,
            roaming,
            temp,
            folders.desktop.as_ref()?,
            folders.documents.as_ref()?,
            folders.downloads.as_ref()?,
        ];
        Some(Self {
            closed: closed.iter().map(|path| Place::of(path)).collect(),
            top_kept: top_kept.map(|path| Place::of(path)).to_vec(),
            kept: kept
                .into_iter()
                .cloned()
                .chain(below(local, &["Microsoft"]))
                .chain(below(roaming, &["Microsoft"]))
                .map(|path| Place::of(&path))
                .collect(),
            home: Place::of(home),
            system_drive: Place::of(drive),
            temp: Place::of(temp),
            app_data: [local, roaming].into_iter().filter_map(|data| data.parent()).map(Place::of).collect(),
            users: home.parent().map(Place::of),
        })
    }

    /// May this never be moved? Also true for everything that contains a
    /// protected place.
    pub fn forbids(&self, path: &Path) -> bool {
        let place = Place::of(path);
        // The top of a drive, or nothing at all.
        place.names().len() <= 1
            || self.closed.iter().any(|closed| closed.overlaps(&place))
            || self.kept.iter().any(|kept| kept.is_within(&place))
            || self.top_kept.iter().any(|kept| kept.is_within(&place) || place.is_at_most_one_below(kept))
            || self.belongs_to_another_user(&place)
            || self.is_cloud(&place)
            || self.is_hidden(&place)
            || self.is_special_at_the_top(&place)
            || (0..place.names().len()).any(|at| self.is_protected_name(&place, at))
    }

    /// The same for something inside a target that `forbids` let pass. Only
    /// its own name is new.
    pub fn forbids_inside(&self, path: &Path) -> bool {
        let place = Place::of(path);
        place.names().len().checked_sub(1).is_none_or(|last| self.is_protected_name(&place, last))
    }

    fn belongs_to_another_user(&self, place: &Place) -> bool {
        self.users.as_ref().is_some_and(|users| place.is_within(users) && !place.is_within(&self.home))
    }

    fn is_cloud(&self, place: &Place) -> bool {
        place.is_within(&self.home)
            && place
                .names()
                .get(self.home.names().len())
                .is_some_and(|name| CLOUD_STARTS.iter().any(|start| name.starts_with(start)))
    }

    /// Settings of tools live in folders like `~/.name`.
    fn is_hidden(&self, place: &Place) -> bool {
        if !place.is_within(&self.home) {
            return false;
        }
        let inside = &place.names()[self.home.names().len()..];
        let dotted = inside.first().is_some_and(|name| name.starts_with('.'));
        dotted
            && !HIDDEN_CACHES
                .iter()
                .any(|cache| inside.len() >= cache.len() && inside.iter().zip(*cache).all(|(a, b)| a == b))
    }

    fn is_special_at_the_top(&self, place: &Place) -> bool {
        // On Windows the first name is the drive.
        let first = place.names().get(usize::from(cfg!(windows)));
        let on_system_drive = place
            .is_within(&self.system_drive)
            .then(|| place.names().get(self.system_drive.names().len()))
            .flatten();
        [first, on_system_drive].into_iter().flatten().any(|name| AT_THE_TOP.contains(&name.as_str()))
    }

    fn is_protected_name(&self, place: &Place, at: usize) -> bool {
        let names = place.names();
        let name = names[at].as_str();
        NAMES.contains(&name)
            || ENDINGS.iter().any(|ending| name.ends_with(ending))
            || WORD_STARTS.iter().any(|start| name.starts_with(start))
            || name.ends_with(REVIT_BACKUP)
            || (BROWSER_NAMES.contains(&name) && self.is_in_a_browser(place, at))
    }

    /// Does one of the names above belong to a browser?
    fn is_in_a_browser(&self, place: &Place, at: usize) -> bool {
        let is_one_of =
            |names: &[String], roots: &[&str]| names.iter().any(|name| roots.contains(&name.as_str()));
        let above = &place.names()[..at];
        let in_app_data = || {
            !place.is_within(&self.temp)
                && self.app_data.iter().any(|data| {
                    place.is_within(data)
                        && above
                            .get(data.names().len()..)
                            .is_some_and(|inner| is_one_of(inner, APP_BROWSER_ROOTS))
                })
        };
        is_one_of(above, BROWSER_ROOTS) || in_app_data()
    }
}

fn below<'a>(folder: &'a Path, inner: &'a [&'a str]) -> impl Iterator<Item = PathBuf> + 'a {
    inner.iter().map(|inner| folder.join(inner))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Works on every system: the tests are about names, not about drives.
    fn at(path: &str) -> PathBuf {
        let top = if cfg!(windows) { "C:\\" } else { "/c" };
        Path::new(top).join(path)
    }

    fn folders() -> Folders {
        let home = |inner: &str| Some(at("Users/Ngân").join(inner));
        Folders {
            home: Some(at("Users/Ngân")),
            temp: home("AppData/Local/Temp"),
            local_data: home("AppData/Local"),
            roaming_data: home("AppData/Roaming"),
            program_data: Some(at("ProgramData")),
            programs: vec![at("Program Files"), at("Program Files (x86)")],
            system: Some(at("Windows")),
            system_drive: Some(at("")),
            desktop: home("Desktop"),
            documents: home("Documents"),
            downloads: home("Downloads"),
            synced: vec![at("Users/Ngân/OneDrive"), at("Work/Đồng bộ")],
        }
    }

    fn forbids(path: &str) -> bool {
        Protected::new(&folders()).unwrap().forbids(&at(path))
    }

    #[test]
    fn a_missing_folder_leaves_no_list() {
        assert!(Protected::new(&folders()).is_some());
        let holes: [fn(&mut Folders); 11] = [
            |f| f.home = None,
            |f| f.temp = None,
            |f| f.local_data = None,
            |f| f.roaming_data = None,
            |f| f.program_data = None,
            |f| f.programs.clear(),
            |f| f.system = None,
            |f| f.system_drive = None,
            |f| f.desktop = None,
            |f| f.documents = None,
            |f| f.downloads = None,
        ];
        for (at, hole) in holes.iter().enumerate() {
            let mut folders = folders();
            hole(&mut folders);
            assert!(Protected::new(&folders).is_none(), "{at}");
        }
    }

    #[test]
    fn protected_places_and_all_their_parents_stay() {
        for path in [
            "",
            "Windows",
            "Windows/Installer/a.msi",
            "WINDOWS/Temp/x.tmp",
            "windows./x",
            "Program Files/App",
            "Program Files (x86)/App/cache",
            "ProgramData",
            "ProgramData/Anything",
            "ProgramData/Package Cache/{1}",
            "ProgramData/Autodesk/ODIS/metadata",
            "ProgramData/NVIDIA Corporation/Installer2/a",
            "ProgramData/NVIDIA Corporation",
            "Users",
            "Users/Ngân",
            "Users/Nga\u{302}n",
            "Users/Ngân/Downloads",
            "Users/Ngân/anything.txt",
            "Users/Ngân/AppData",
            "Users/Ngân/AppData/Local",
            "Users/Ngân/AppData/Local/Temp",
            "Users/Ngân/AppData/Local/Packages/app/cache",
            "Users/Ngân/AppData/Local/Microsoft",
            "Users/Ngân/AppData/Roaming/Microsoft/Protect/x",
            "Users/Ngân/AppData/Local/Tete/journal.jsonl",
            "Users/Ngân/OneDrive/a/b",
            "Users/Ngân/OneDrive - Trường/a",
            "Users/Ngân/Dropbox/a",
            "Users/Public/Documents/a",
            "Users/Other/AppData/Local/Temp/a",
            "Work",
            "WORK/đồng BỘ/a",
            "pagefile.sys",
            "Recovery/a",
        ] {
            assert!(forbids(path), "{path}");
        }
    }

    #[test]
    fn protected_names_stop_anywhere() {
        for path in [
            "Work/x/.git",
            "Work/x/.GIT/objects",
            "Work/keys/.ssh/id",
            "Games/steamapps/common/x",
            "Data/Browser/User Data/Default/Login Data",
            "Data/Browser/User Data/Default/Network",
            "Data/Browser/User Data/Default/Service Worker/CacheStorage",
            "Work/Tower_backup/a.dat",
            "Work/plan.sv$",
            "Work/disk.VHDX",
            "Work/~$plan.docx",
            "Users/Ngân/AppData/Local/Temp/~WRD0001.tmp",
        ] {
            assert!(forbids(path), "{path}");
        }
    }

    #[test]
    fn real_junk_is_not_protected() {
        for path in [
            "Users/Ngân/AppData/Local/Temp/a.tmp",
            "Users/Ngân/AppData/Local/Temp/installer/files",
            "Users/Ngân/AppData/Local/CrashDumps/a.dmp",
            "Users/Ngân/AppData/Local/NVIDIA/DXCache",
            "Users/Ngân/AppData/Local/app-updater",
            "Users/Ngân/AppData/Local/Browser/User Data/Default/Cache",
            "Users/Ngân/AppData/Local/Steam/htmlcache/Code Cache",
            "Users/Ngân/Downloads/setup.msi",
            "Autodesk/WI/{1}",
            "Work2/Đồng bộ",
            "Data/network/a",
        ] {
            assert!(!forbids(path), "{path}");
        }
        let hex = "0123456789abcdef0123456789abcdef";
        let ota = "ProgramData/NVIDIA Corporation/NVIDIA App/UpdateFramework/ota-artifacts";
        assert!(!forbids(&format!("{ota}/{hex}")));
    }

    #[test]
    fn inside_a_target_only_names_count() {
        let protected = Protected::new(&folders()).unwrap();
        let inside = |path: &str| protected.forbids_inside(&at(path));
        assert!(inside("Autodesk/WI/{1}/.git"));
        assert!(inside("Autodesk/WI/{1}/Network License Manager"));
        assert!(!inside("Autodesk/WI/{1}/setup.exe"));
    }

    /// `code` and `browser` are ordinary names for a folder of one's own.
    #[test]
    fn ordinary_folder_names_are_a_browser_only_in_app_data() {
        for path in [
            "Users/Ngân/AppData/Local/Temp/code/network",
            "Users/Ngân/AppData/Local/Temp/browser/extensions/a",
            "Work2/code/network/a",
        ] {
            assert!(!forbids(path), "{path}");
        }
        for path in [
            "Users/Ngân/AppData/Roaming/Code/Network",
            "Users/Ngân/AppData/Local/Spotify/Browser/Network",
            "Users/Ngân/AppData/LocalLow/App/Browser/Extensions",
            "Users/Ngân/AppData/Roaming/Microsoft/Teams/Network",
        ] {
            assert!(forbids(path), "{path}");
        }
    }

    /// A drive does not have to be the first name of a path.
    #[test]
    fn names_at_the_top_count_from_the_drive() {
        let mut folders = folders();
        folders.system_drive = Some(at("mnt/pc"));
        let protected = Protected::new(&folders).unwrap();
        assert!(protected.forbids(&at("mnt/pc/Recovery/a")));
        assert!(protected.forbids(&at("mnt/pc/EFI/a")));
        assert!(!protected.forbids(&at("mnt/pc/Work/Recovery")));
    }

    #[test]
    fn missing_names_dotdirs_and_electron_browser_data_stay() {
        for path in [
            "Users/Ngân/.cargo/bin",
            "Users/Ngân/.cargo/credentials.toml",
            "Users/Ngân/.config/gh/hosts.yml",
            "Users/Ngân/AppData/Roaming/Mozilla/Firefox/Profiles/abc/places.sqlite",
            "Users/Ngân/AppData/Local/Google/Chrome/User Data/Default/Local Extension Settings/abc",
            "Work/.hg/store",
            "Work/.svn/entries",
            "Apps/WindowsApps/pkg",
            "Users/Ngân/AppData/Roaming/discord/Network",
            "Users/Ngân/AppData/Local/Opera Software/Opera Stable/Network",
        ] {
            assert!(forbids(path), "{path}");
        }
    }
}
