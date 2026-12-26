//! Asks this PC every question of `Host` and prints how much came back.
//! Only counts, times and yes or no, so the output can be shared.

use std::time::Instant;

use tete_core::{Host, Trash};
use tete_platform::host::SystemHost;
use tete_platform::trash::SystemTrash;

fn main() {
    timed("folders", || {
        let folders = SystemHost.folders();
        format!("synced roots: {}", folders.synced.len())
    });
    timed("drives", || {
        let drives = SystemHost.drives();
        let room = |root| SystemTrash.room(root).map(|bytes| bytes >> 20);
        let rooms: Vec<_> = drives.iter().map(|drive| room(&drive.root)).collect();
        format!("{}, room in their bins in MB: {rooms:?}", drives.len())
    });
    timed("processes", || {
        let processes = SystemHost.processes();
        let hidden = processes
            .iter()
            .flatten()
            .filter(|process| process.path.is_none())
            .count();
        format!("{}, without a path: {hidden}", count(&processes))
    });
    timed("installed", || count(&SystemHost.installed()));
    timed("launches", || count(&SystemHost.launches()));
    timed("references", || {
        let references = SystemHost.references();
        let roots = references
            .iter()
            .flatten()
            .filter(|path| path.parent().is_none())
            .count();
        format!("{}, whole drives: {roots}", count(&references))
    });
    timed("installer busy", || {
        format!("{:?}", SystemHost.installer_busy())
    });
}

fn timed(name: &str, ask: impl Fn() -> String) {
    let start = Instant::now();
    let answer = ask();
    println!("{name:<16} {:>8.1?}  {answer}", start.elapsed());
}

fn count<T>(list: &Option<Vec<T>>) -> String {
    list.as_ref()
        .map_or("unknown".to_owned(), |list| list.len().to_string())
}
