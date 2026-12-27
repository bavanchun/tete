//! Caches of browsers, and of apps that are built on one.

use std::path::{Path, PathBuf};

use tete_core::{Area, Phrase};

use super::{Cache, items, under};
use crate::context::Scan;
use crate::{walk, words};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Base {
    Local,
    Roaming,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Engine {
    Chromium,
    Firefox,
}

struct App {
    id: &'static str,
    name: &'static str,
    base: Base,
    home: &'static str,
    engine: Engine,
    programs: &'static [&'static str],
    browser: bool,
}

const fn browser(
    id: &'static str,
    name: &'static str,
    home: &'static str,
    programs: &'static [&'static str],
) -> App {
    App { id, name, base: Base::Local, home, engine: Engine::Chromium, programs, browser: true }
}

const fn app(
    id: &'static str,
    name: &'static str,
    home: &'static str,
    programs: &'static [&'static str],
) -> App {
    App { id, name, base: Base::Roaming, home, engine: Engine::Chromium, programs, browser: false }
}

const APPS: [App; 11] = [
    browser("chrome", "Chrome", "Google/Chrome/User Data", &["chrome.exe"]),
    browser("edge", "Edge", "Microsoft/Edge/User Data", &["msedge.exe"]),
    browser("brave", "Brave", "BraveSoftware/Brave-Browser/User Data", &["brave.exe"]),
    browser("vivaldi", "Vivaldi", "Vivaldi/User Data", &["vivaldi.exe"]),
    browser("coccoc", "Cốc Cốc", "CocCoc/Browser/User Data", &["browser.exe", "coccoc.exe"]),
    browser("opera", "Opera", "Opera Software/Opera Stable", &["opera.exe"]),
    App {
        engine: Engine::Firefox,
        ..browser("firefox", "Firefox", "Mozilla/Firefox/Profiles", &["firefox.exe"])
    },
    app("discord", "Discord", "discord", &["discord.exe"]),
    app("teams", "Teams", "Microsoft/Teams", &["teams.exe"]),
    app("vscode", "VS Code", "Code", &["code.exe"]),
    App { base: Base::Local, ..app("spotify", "Spotify", "Spotify/Browser", &["spotify.exe"]) },
];

pub fn run(scan: &Scan) {
    for app in &APPS {
        report(scan, app);
    }
}

fn report(scan: &Scan, app: &App) {
    let base = match app.base {
        Base::Local => scan.folders.local_data.as_ref(),
        Base::Roaming => scan.folders.roaming_data.as_ref(),
    };
    let Some(home) = base.map(|base| under(base, app.home)) else {
        return;
    };
    let caches = match app.engine {
        Engine::Chromium => chromium_caches(scan, &home),
        Engine::Firefox => firefox_caches(scan, &home),
    };
    let name = app.name;
    let (about, outcome) = if app.browser {
        (
            Phrase::with(|lang| {
                lang.pick(
                    format!("Hình ảnh và trang web {name} lưu lại."),
                    format!("Images and web pages {name} keeps."),
                )
            }),
            Phrase::new(
                "Vẫn giữ mật khẩu, dấu trang và đăng nhập.",
                "Your passwords, bookmarks and sign-ins stay.",
            ),
        )
    } else {
        (
            Phrase::new("Ảnh thu nhỏ và trang lưu tạm.", "Thumbnails and temporary pages."),
            Phrase::with(|lang| {
                lang.pick(
                    format!("Đăng nhập và dữ liệu vẫn còn. {name} mở lần đầu chậm hơn."),
                    format!("You stay signed in and keep your data. {name} opens slower once."),
                )
            }),
        )
    };
    Cache {
        rule: "win.browser.cache",
        id: Some(app.id),
        area: Area::Browsers,
        owner: name,
        programs: app.programs,
        name: Phrase::with(|lang| lang.pick(format!("Bộ nhớ đệm của {name}"), format!("{name} cache"))),
        about,
        outcome,
        safe: Phrase::new("Không chứa mật khẩu, dấu trang", "No passwords or bookmarks in it"),
    }
    .report(scan, &home, items(scan, &home, caches));
}

fn firefox_caches(scan: &Scan, profiles: &Path) -> Vec<PathBuf> {
    walk::folders(scan, profiles)
        .iter()
        .flat_map(|profile| ["cache2", "startupCache"].map(|name| profile.join(name)))
        .filter(|cache| walk::is_folder(cache))
        .collect()
}

/// The cache folders of a Chromium data folder: its own, those of its profiles
/// and of their partitions.
pub fn chromium_caches(scan: &Scan, home: &Path) -> Vec<PathBuf> {
    let mut places = vec![home.to_owned()];
    places.extend(walk::folders(scan, home).into_iter().filter(|folder| is_profile(folder)));
    let partitions: Vec<PathBuf> = places
        .iter()
        .map(|place| place.join("Partitions"))
        .filter(|folder| walk::is_folder(folder))
        .flat_map(|folder| walk::folders(scan, &folder))
        .collect();
    places.extend(partitions);
    places
        .iter()
        .flat_map(|place| walk::folders(scan, place))
        .filter(|folder| is_chromium_cache(scan, folder))
        .collect()
}

fn is_profile(folder: &Path) -> bool {
    let name = words::file_name(folder);
    name == "Default" || name.starts_with("Profile ") || walk::is_file(&folder.join("Preferences"))
}

/// Has it both the name and the contents of a Chromium cache? An app may keep
/// something else entirely in a folder called `Cache`.
fn is_chromium_cache(scan: &Scan, folder: &Path) -> bool {
    let has_blocks = || ["index", "data_0"].iter().any(|name| walk::is_file(&folder.join(name)));
    match words::file_name(folder).as_str() {
        "Cache" => walk::is_folder(&folder.join("Cache_Data")) || has_blocks(),
        "Code Cache" => ["js", "wasm"].iter().any(|name| walk::is_folder(&folder.join(name))),
        "GPUCache" | "ShaderCache" | "GrShaderCache" | "GraphiteDawnCache" | "DawnCache"
        | "DawnGraphiteCache" | "DawnWebGPUCache" => has_blocks(),
        // VS Code and others: compiled code, one folder per version.
        "CachedData" => {
            let versions = walk::folders(scan, folder);
            !versions.is_empty()
                && versions.iter().all(|version| {
                    let name = words::file_name(version);
                    name.len() == 40 && name.chars().all(|c| c.is_ascii_hexdigit())
                })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::testing::{MB, Pc};

    const RULE: &str = "win.browser.cache";
    const EDGE: &str = "Local/Microsoft/Edge/User Data";

    fn edge() -> Pc {
        let pc = Pc::new();
        pc.file(&format!("{EDGE}/Default/Preferences"), 100, 0);
        pc.file(&format!("{EDGE}/Default/Cache/Cache_Data/f_1"), 3 * MB, 0);
        pc.file(&format!("{EDGE}/Default/Code Cache/js/a"), MB, 0);
        pc.file(&format!("{EDGE}/Profile 1/GPUCache/data_0"), MB, 0);
        pc.file(&format!("{EDGE}/Default/IndexedDB/a"), 7 * MB, 0);
        pc.file(&format!("{EDGE}/Default/Service Worker/b"), 7 * MB, 0);
        pc.file(&format!("{EDGE}/Default/Login Data"), 7 * MB, 0);
        pc
    }

    #[test]
    fn only_the_caches_of_every_profile_are_taken() {
        let cache = edge().scan(Area::Browsers).rule(RULE);
        assert_eq!(cache.group, Group::Cache);
        assert_eq!(cache.id, "win.browser.cache:edge");
        assert_eq!(cache.bytes, 5 * MB);
        assert_eq!(cache.targets.len(), 3);
        assert_eq!(cache.guard.owners, ["msedge.exe"]);
    }

    #[test]
    fn an_open_browser_is_left_alone() {
        let mut pc = edge();
        pc.run("Programs/Edge/msedge.exe");
        let cache = pc.scan(Area::Browsers).rule(RULE);
        assert_eq!(cache.group, Group::Hold);
        assert_eq!(cache.reason.vi, "Edge đang mở");
        assert!(cache.targets.is_empty());
        assert!(cache.outcome.vi.contains("Đóng Edge"));
    }

    #[test]
    fn not_knowing_what_runs_is_not_enough() {
        let mut pc = edge();
        pc.host.processes = None;
        assert_eq!(pc.scan(Area::Browsers).rule(RULE).group, Group::Review);
    }

    #[test]
    fn a_folder_that_only_shares_the_name_is_ignored() {
        let pc = Pc::new();
        pc.file("Roaming/discord/Cache/ảnh của tôi.raw", 9 * MB, 0);
        pc.file("Roaming/discord/GPUCache/data_0", 2 * MB, 0);
        let cache = pc.scan(Area::Browsers).rule(RULE);
        assert_eq!(cache.bytes, 2 * MB);
    }

    #[test]
    fn a_cache_that_leads_elsewhere_is_ignored() {
        let pc = Pc::new();
        pc.file("elsewhere/data_0", 9 * MB, 0);
        pc.file("Roaming/discord/Preferences", 1, 0);
        pc.link("Roaming/discord/GPUCache", "elsewhere");
        assert!(pc.scan(Area::Browsers).none(RULE));
    }

    #[test]
    fn firefox_keeps_everything_but_its_cache() {
        let pc = Pc::new();
        let profile = "Local/Mozilla/Firefox/Profiles/ab12.default";
        pc.file(&format!("{profile}/cache2/entries/A"), 4 * MB, 0);
        pc.file(&format!("{profile}/storage/x"), 4 * MB, 0);
        let cache = pc.scan(Area::Browsers).rule(RULE);
        assert_eq!(cache.bytes, 4 * MB);
        assert!(cache.targets[0].path.ends_with("cache2"));
    }

    #[test]
    fn partitions_that_lead_elsewhere_are_not_entered() {
        let pc = Pc::new();
        pc.file("elsewhere/one/GPUCache/data_0", 9 * MB, 0);
        pc.file("Roaming/discord/GPUCache/data_0", 2 * MB, 0);
        pc.link("Roaming/discord/Partitions", "elsewhere");
        let cache = pc.scan(Area::Browsers).rule(RULE);
        assert_eq!(cache.bytes, 2 * MB);
        assert_eq!(cache.targets.len(), 1);
    }
}
