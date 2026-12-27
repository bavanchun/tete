//! Apps and games that have not been opened for a long time.
//!
//! "No trace of use" means nothing unless something has been keeping track for
//! that long. Every claim here needs a tracker that is known to work and a
//! period that is long enough; otherwise nothing is said at all.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tete_core::host::{InstalledApp, Launch};
use tete_core::{Action, Area, Group, Phrase};

use super::items;
use crate::case::{Case, Item, Text};
use crate::context::Scan;
use crate::references::within;
use crate::vdf::Block;
use crate::walk::{self, Tree, measure};
use crate::when::{Age, date, day, days};

const MIN_DAYS: u32 = 180;
/// A tracker that recorded something this recently is switched on.
const ALIVE_DAYS: u32 = 7;
const APPS_PAGE: &str = "ms-settings:appsfeatures";

/// Things that work in the background or for other programs.
const NOT_OPENED_BY_HAND: [&str; 22] = [
    "driver",
    "runtime",
    "redistributable",
    "sdk",
    "service",
    "plugin",
    "plug-in",
    "extension",
    "update",
    "updater",
    "helper",
    "framework",
    "library",
    "libraries",
    "codec",
    "component",
    "components",
    "support",
    "webview2",
    "proton",
    "server",
    "language",
];

pub fn run(scan: &Scan) {
    let Some(home) = scan.folders.home.as_deref().and_then(created) else {
        return;
    };
    if !long_ago(scan, home) {
        return;
    }
    let steam = steam_root(scan);
    if let Some(steam) = &steam {
        report_games(scan, steam, home);
    }
    report_apps(scan, home);
}

fn created(path: &Path) -> Option<SystemTime> {
    fs::symlink_metadata(path).ok()?.created().ok()
}

fn long_ago(scan: &Scan, at: SystemTime) -> bool {
    Age::of(Some(at), scan.now, MIN_DAYS).enough()
}

fn opened_by_hand(name: &str) -> bool {
    !name
        .to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .any(|word| NOT_OPENED_BY_HAND.contains(&word))
}

fn steam_root(scan: &Scan) -> Option<PathBuf> {
    let listed = scan
        .installed()
        .unwrap_or_default()
        .iter()
        .filter(|app| app.name == "Steam")
        .filter_map(|app| app.location.clone());
    let usual = scan.folders.programs.iter().map(|root| root.join("Steam"));
    listed.chain(usual).find(|root| root.join("steamapps").is_dir())
}

struct Game {
    id: String,
    name: String,
    folder: PathBuf,
    bytes: u64,
    /// `None` if Steam says it was never played.
    played: Option<SystemTime>,
    installed: SystemTime,
}

fn seconds(value: u64) -> Option<SystemTime> {
    (value > 0).then(|| SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(value))).flatten()
}

fn report_games(scan: &Scan, steam: &Path, home: SystemTime) {
    let (Some(since), Some(played)) = (created(steam), last_played(scan, steam)) else {
        return;
    };
    let games: Vec<Game> =
        libraries(steam).iter().flat_map(|library| games(scan, library, &played)).collect();
    let latest_play = games.iter().filter_map(|game| game.played).chain(played.values().copied()).max();
    for game in games {
        let tracked_since = home.max(since).max(game.installed);
        // A game without a play time proves nothing unless Steam has noted
        // down another one since.
        let works = game.played.is_some() || latest_play.is_some_and(|play| play > tracked_since);
        let last = game.played.unwrap_or(tracked_since);
        if long_ago(scan, tracked_since)
            && long_ago(scan, last)
            && works
            && opened_by_hand(&game.name)
            && is_quiet(scan, &game.folder)
        {
            report_game(scan, game, last);
        }
    }
}

/// Every library that Steam knows, its own folder included.
fn libraries(steam: &Path) -> Vec<PathBuf> {
    let list = Block::read(&steam.join("steamapps").join("libraryfolders.vdf"));
    let mut libraries = vec![steam.to_owned()];
    for path in list
        .iter()
        .filter_map(|list| list.block("libraryfolders"))
        .flat_map(Block::blocks)
        .filter_map(|(_, library)| library.text("path"))
        .map(PathBuf::from)
    {
        if !libraries.iter().any(|known| within(known, &path) && within(&path, known)) {
            libraries.push(path);
        }
    }
    libraries
}

/// The last time each game was played, by any account on this PC. `None` if
/// one of the lists cannot be read.
fn last_played(scan: &Scan, steam: &Path) -> Option<HashMap<String, SystemTime>> {
    let mut latest: HashMap<String, SystemTime> = HashMap::new();
    let accounts = steam.join("userdata");
    if walk::is_missing(&accounts) {
        return Some(latest);
    }
    let reading = walk::read(scan, &accounts).filter(|reading| reading.whole)?;
    for account in reading.entries.iter().filter(|entry| entry.is_folder()) {
        let path = accounts.join(&account.name).join("config").join("localconfig.vdf");
        if walk::is_missing(&path) {
            continue;
        }
        let list = Block::read(&path)?;
        let apps = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]
            .iter()
            .try_fold(&list, |block, name| block.block(name));
        for (id, app) in apps.into_iter().flat_map(Block::blocks) {
            if let Some(at) = app.number("LastPlayed").and_then(seconds) {
                let known = latest.entry(id.to_owned()).or_insert(at);
                *known = at.max(*known);
            }
        }
    }
    Some(latest)
}

fn games(scan: &Scan, library: &Path, played: &HashMap<String, SystemTime>) -> Vec<Game> {
    let folder = library.join("steamapps");
    walk::children(scan, &folder, |entry| {
        let name = entry.text();
        entry.is_file() && name.starts_with("appmanifest_") && name.ends_with(".acf")
    })
    .iter()
    .filter_map(|manifest| {
        let file = Block::read(manifest)?;
        let app = file.block("AppState")?;
        let id = app.text("appid")?.to_owned();
        // Missing means the list has changed its shape, not "never".
        let noted = seconds(app.number("LastPlayed")?);
        Some(Game {
            name: app.text("name")?.to_owned(),
            folder: folder.join("common").join(app.text("installdir")?),
            bytes: app.number("SizeOnDisk")?,
            played: noted.max(played.get(&id).copied()),
            installed: created(manifest)?,
            id,
        })
    })
    .collect()
}

fn not_seen_since(last: SystemTime) -> Phrase {
    let last = day(last);
    Phrase::with(|lang| {
        let last = last.get(lang);
        lang.pick(format!("chưa thấy mở từ {last}"), format!("not seen since {last}"))
    })
}

fn report_game(scan: &Scan, game: Game, last: SystemTime) {
    let seen = date(last);
    let never = game.played.is_none();
    let item = Item::new(&game.folder, game.folder.clone(), Tree::known(game.bytes));
    Case::new(
        "win.unused.game",
        Area::LastUse,
        Group::Unused,
        Text {
            name: Phrase::same(game.name),
            about: Phrase::new("Game cài qua Steam.", "A game installed through Steam."),
            reason: not_seen_since(last),
            outcome: Phrase::new(
                "Muốn chơi lại phải tải lại. Xem lại file lưu trước khi gỡ.",
                "Playing again means downloading it again. Check your saved games first.",
            ),
        },
    )
    .about_one(&game.id)
    .plus(Phrase::with(|lang| {
        let seen = seen.get(lang);
        if never {
            lang.pick(
                format!("Steam chưa ghi lần chơi nào từ {seen}"),
                format!("Steam has noted no play since {seen}"),
            )
        } else {
            lang.pick(format!("Steam ghi lần chơi cuối {seen}"), format!("Steam says you last played {seen}"))
        }
    }))
    .caveat(Phrase::new("Chỉ bạn biết còn chơi hay không", "Only you know if you still play it"))
    .action(Action::OpenUri(APPS_PAGE))
    .reveal(&game.folder)
    .close(scan, vec![item]);
}

fn report_apps(scan: &Scan, home: SystemTime) {
    let (Some(launches), Some(installed)) = (scan.launches(), scan.installed()) else {
        return;
    };
    let alive =
        launches.iter().any(|launch| launch.at <= scan.now && launch.at + days(ALIVE_DAYS) >= scan.now);
    let Some(first) = launches.iter().map(|launch| launch.at).min() else {
        return;
    };
    if !alive || !long_ago(scan, first) {
        return;
    }
    for app in installed.iter().filter(|app| !app.hidden && opened_by_hand(&app.name)) {
        let Some(folder) = app.location.as_deref().filter(|folder| own_folder(scan, folder)) else {
            continue;
        };
        let since = created(folder).map(|at| at.max(home));
        let last = last_launch(launches, folder);
        if since.is_some_and(|at| long_ago(scan, at))
            && last.is_some_and(|at| long_ago(scan, at))
            && is_quiet(scan, folder)
            && !has_fresh_data(scan, app)
            && let Some(last) = last
        {
            report_app(scan, app, folder, last);
        }
    }
}

fn is_quiet(scan: &Scan, folder: &Path) -> bool {
    scan.quiet(folder, walk::files(scan, folder).as_deref()) == Some(true)
}

/// Is this the folder of one app, and not a place that holds many?
fn own_folder(scan: &Scan, folder: &Path) -> bool {
    let folders = &scan.folders;
    let is_shared = folders
        .programs
        .iter()
        .chain(&folders.system)
        .chain(&folders.home)
        .chain(&folders.local_data)
        .chain(&folders.roaming_data)
        .chain(&folders.program_data)
        .any(|shared| within(shared, folder));
    let system = folders.system.as_deref().is_some_and(|system| within(folder, system));
    let game = folder.iter().any(|part| part.eq_ignore_ascii_case("steamapps"));
    folder.is_absolute() && folder.is_dir() && !is_shared && !system && !game
}

fn last_launch(launches: &[Launch], folder: &Path) -> Option<SystemTime> {
    launches.iter().filter(|launch| within(&launch.path, folder)).map(|launch| launch.at).max()
}

/// An app that still writes its settings is in use, whatever the list says.
fn has_fresh_data(scan: &Scan, app: &InstalledApp) -> bool {
    let folders = &scan.folders;
    let places: Vec<PathBuf> = [&folders.local_data, &folders.roaming_data]
        .into_iter()
        .flatten()
        .flat_map(|data| [&app.name, &app.publisher].map(|name| (data, name)))
        .filter(|(_, name)| !name.is_empty())
        .map(|(data, name)| data.join(name))
        .filter(|place| place.is_dir())
        .collect();
    measure(scan, &places).iter().any(|tree| !Age::of(tree.newest(), scan.now, MIN_DAYS).enough())
}

fn report_app(scan: &Scan, app: &InstalledApp, folder: &Path, last: SystemTime) {
    let seen = date(last);
    let publisher = &app.publisher;
    let mut items = items(scan, folder, vec![folder.to_owned()]);
    for item in &mut items {
        // The number of files of an app means nothing to anyone.
        item.tree = Tree::known(item.tree.bytes);
    }
    Case::new(
        "win.unused.app",
        Area::LastUse,
        Group::Unused,
        Text {
            name: Phrase::same(app.name.as_str()),
            about: if publisher.is_empty() {
                Phrase::new("Ứng dụng đã cài.", "An installed app.")
            } else {
                Phrase::with(|lang| {
                    lang.pick(format!("Ứng dụng của {publisher}."), format!("An app by {publisher}."))
                })
            },
            reason: not_seen_since(last),
            outcome: Phrase::new(
                "Gỡ trong phần Cài đặt của Windows. File của bạn vẫn còn.",
                "Uninstall it in Windows Settings. Your own files stay.",
            ),
        },
    )
    .about_one(&app.name)
    .plus(Phrase::with(|lang| {
        let seen = seen.get(lang);
        lang.pick(format!("Windows ghi lần mở cuối {seen}"), format!("Windows last saw it open {seen}"))
    }))
    .caveat(Phrase::new("Chỉ bạn biết còn cần hay không", "Only you know if you still need it"))
    .action(Action::OpenUri(APPS_PAGE))
    .reveal(folder)
    .close(scan, items);
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use tete_core::{Action, Area, Group};

    use crate::testing::{MB, Pc};
    use crate::when::days;

    const GAME: &str = "win.unused.game";
    const APP: &str = "win.unused.app";

    fn stamp(pc: &Pc, days_ago: u32) -> u64 {
        (pc.now - days(days_ago)).duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs()
    }

    fn manifest(pc: &Pc, id: u32, name: &str, played: u64) {
        let text = format!(
            "\"AppState\"\n{{\n\"appid\" \"{id}\"\n\"name\" \"{name}\"\n\"installdir\" \"{id}\"\n\"SizeOnDisk\" \"{}\"\n\"LastPlayed\" \"{played}\"\n}}",
            900 * MB
        );
        pc.data(&format!("Programs/Steam/steamapps/appmanifest_{id}.acf"), text.as_bytes(), 300);
    }

    fn played_by_an_account(pc: &Pc, id: u32, at: u64) {
        let text = format!(
            r#""UserLocalConfigStore" {{ "Software" {{ "Valve" {{ "Steam" {{ "apps" {{ "{id}" {{ "LastPlayed" "{at}" }} }} }} }} }} }}"#
        );
        pc.data("Programs/Steam/userdata/1/config/localconfig.vdf", text.as_bytes(), 0);
    }

    #[test]
    fn a_game_not_played_for_half_a_year_is_mentioned() {
        let pc = Pc::new();
        manifest(&pc, 7, "Trò cũ", stamp(&pc, 200));
        manifest(&pc, 8, "Trò mới", stamp(&pc, 100));
        let found = pc.scan(Area::LastUse);
        let game = found.rule(GAME);
        assert_eq!(game.id, "win.unused.game:7");
        assert_eq!(game.group, Group::Unused);
        assert_eq!(game.action, Action::OpenUri("ms-settings:appsfeatures"));
        assert_eq!((game.bytes, game.files), (900 * MB, 0));
        assert!(game.targets.is_empty() && game.largest.is_empty());
    }

    #[test]
    fn a_play_by_another_account_counts() {
        let pc = Pc::new();
        manifest(&pc, 7, "Trò cũ", stamp(&pc, 200));
        played_by_an_account(&pc, 7, stamp(&pc, 20));
        assert!(pc.scan(Area::LastUse).none(GAME));
    }

    #[test]
    fn never_played_needs_a_tracker_that_works() {
        let pc = Pc::new();
        manifest(&pc, 7, "Trò cũ", 0);
        assert!(pc.scan(Area::LastUse).none(GAME));
        played_by_an_account(&pc, 9, stamp(&pc, 20));
        assert_eq!(pc.scan(Area::LastUse).rule(GAME).group, Group::Unused);
    }

    #[test]
    fn a_damaged_list_silences_the_rule() {
        let pc = Pc::new();
        manifest(&pc, 7, "Trò cũ", stamp(&pc, 200));
        pc.data("Programs/Steam/userdata/1/config/localconfig.vdf", b"\"UserLocalConfigStore\" {", 0);
        assert!(pc.scan(Area::LastUse).none(GAME));
    }

    #[test]
    fn a_new_pc_says_nothing() {
        let mut pc = Pc::new();
        manifest(&pc, 7, "Trò cũ", stamp(&pc, 390));
        pc.now -= days(300);
        assert!(pc.scan(Area::LastUse).none(GAME));
    }

    fn app(last: i64) -> Pc {
        let mut pc = Pc::new();
        pc.file("Programs/Trình vẽ/app.exe", 5 * MB, 390);
        pc.install("Trình vẽ", "1", Some("Programs/Trình vẽ"));
        pc.launched("Programs/Trình vẽ/app.exe", last);
        pc.launched("Programs/Khác/other.exe", 1);
        pc
    }

    #[test]
    fn an_app_is_mentioned_only_after_half_a_year() {
        let found = app(190).scan(Area::LastUse).rule(APP);
        assert_eq!((found.group, found.bytes), (Group::Unused, 5 * MB));
        assert!(app(170).scan(Area::LastUse).none(APP));
    }

    #[test]
    fn a_running_app_fresh_settings_or_a_silent_tracker_say_otherwise() {
        let mut pc = app(190);
        pc.run("Programs/Trình vẽ/app.exe");
        assert!(pc.scan(Area::LastUse).none(APP));

        let pc = app(190);
        pc.file("Roaming/Trình vẽ/settings.json", 10, 5);
        assert!(pc.scan(Area::LastUse).none(APP));

        let mut pc = app(190);
        pc.host.launches.as_mut().unwrap().pop();
        assert!(pc.scan(Area::LastUse).none(APP));
    }

    #[test]
    fn an_account_that_cannot_be_read_silences_the_rule() {
        let pc = Pc::new();
        manifest(&pc, 7, "Trò cũ", stamp(&pc, 200));
        played_by_an_account(&pc, 9, stamp(&pc, 200));
        assert_eq!(pc.scan(Area::LastUse).rule(GAME).group, Group::Unused);
        let locked = pc.lock("Programs/Steam/userdata");
        assert!(pc.scan(Area::LastUse).none(GAME));
        drop(locked);
        pc.link("Programs/Steam/userdata/2/config/localconfig.vdf", "gone");
        assert!(pc.scan(Area::LastUse).none(GAME));
    }

    #[test]
    fn a_running_game_is_in_use() {
        let mut pc = Pc::new();
        manifest(&pc, 7, "Trò cũ", stamp(&pc, 200));
        pc.file("Programs/Steam/steamapps/common/7/game.exe", 1, 300);
        pc.run_somewhere("other.exe");
        assert_eq!(pc.scan(Area::LastUse).rule(GAME).group, Group::Unused);
        pc.run("Programs/Steam/steamapps/common/7/game.exe");
        assert!(pc.scan(Area::LastUse).none(GAME));
    }

    #[test]
    fn a_folder_that_many_apps_share_is_not_an_app() {
        for shared in ["Roaming", "ProgramData"] {
            let mut pc = app(190);
            pc.file(&format!("{shared}/Kho/kho.exe"), 5 * MB, 390);
            pc.install("Kho", "1", Some(shared));
            pc.launched(&format!("{shared}/Kho/kho.exe"), 190);
            let found = pc.scan(Area::LastUse).rule(APP);
            assert_eq!(found.id, "win.unused.app:Trình vẽ", "{shared}");
        }
    }
}
