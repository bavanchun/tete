use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread;

use tete_app::Msg;
use tete_core::host::Folders;
use tete_core::{Drive, DrawingKind, Host};
use tete_drawings::{Root, find, fit, preview, sketch};

use super::Outbox;

struct Request {
    path: PathBuf,
    kind: DrawingKind,
    size: (u32, u32),
}

pub struct Drawings {
    host: Arc<dyn Host>,
    out: Outbox,
    stop: Arc<AtomicBool>,
    previews: Sender<Request>,
}

impl Drawings {
    pub fn new(host: Arc<dyn Host>, out: Outbox) -> Self {
        let previews = previewer(out.clone());
        Self { host, out, stop: Arc::default(), previews }
    }

    pub fn find(&mut self) {
        self.stop();
        self.stop = Arc::default();
        let (host, out, stop) = (self.host.clone(), self.out.clone(), self.stop.clone());
        thread::spawn(move || {
            let roots = roots(&host.folders(), &host.drives());
            find(&roots, &stop, &mut |batch| {
                out.send(Msg::Drawings(batch));
            });
            if !stop.load(Ordering::Relaxed) {
                out.send(Msg::DrawingsFinished);
            }
        });
    }

    pub fn preview(&self, path: PathBuf, kind: DrawingKind, size: (u32, u32)) {
        // Fails only while the program is closing.
        let _ = self.previews.send(Request { path, kind, size });
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Reads previews on a thread of its own, always the newest request first.
fn previewer(out: Outbox) -> Sender<Request> {
    let (sender, requests) = channel::<Request>();
    thread::spawn(move || {
        while let Ok(first) = requests.recv() {
            // Rows that the cursor has already left are not worth reading.
            let request = requests.try_iter().last().unwrap_or(first);
            let image = preview(&request.path, request.kind).ok().flatten();
            let (width, height) = request.size;
            let sketch = image.map(|image| Arc::new(fit(&sketch(&image), width, height)));
            if !out.send(Msg::Preview { path: request.path, sketch }) {
                return;
            }
        }
    });
    sender
}

/// Where people keep drawings: their own folders, everything they put on other
/// drives, and the samples that come with Autodesk's programs.
fn roots(folders: &Folders, drives: &[Drive]) -> Vec<Root> {
    let own = |path: PathBuf, label: Option<String>| Root { path, label, sample: false };
    let named = |path: &PathBuf| {
        let label = path.file_name().map(|name| name.to_string_lossy().into_owned());
        own(path.clone(), label)
    };
    let mut roots: Vec<Root> =
        [&folders.desktop, &folders.documents, &folders.downloads].into_iter().flatten().map(named).collect();
    roots.extend(folders.synced.iter().map(named));
    roots.extend(folders.home.iter().map(named));
    roots.extend(drives.iter().filter(|drive| !drive.system).map(|drive| own(drive.root.clone(), None)));
    let shared = folders.programs.iter().chain(&folders.program_data);
    roots.extend(shared.map(|folder| Root {
        path: folder.join("Autodesk"),
        label: Some("Autodesk".to_owned()),
        sample: true,
    }));
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_drive_is_not_searched_as_a_whole() {
        let folders = Folders {
            home: Some("/home/an".into()),
            downloads: Some("/home/an/Downloads".into()),
            programs: vec!["/apps".into()],
            ..Folders::default()
        };
        let drive = |name: &str, system| Drive {
            name: name.to_owned(),
            root: format!("/{name}").into(),
            total: 0,
            free: 0,
            system,
        };
        let roots = roots(&folders, &[drive("c", true), drive("d", false)]);
        let paths: Vec<_> = roots.iter().map(|r| r.path.to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(paths, ["/home/an/Downloads", "/home/an", "/d", "/apps/Autodesk"]);
        assert_eq!(roots.iter().filter(|r| r.sample).count(), 1);
    }
}
