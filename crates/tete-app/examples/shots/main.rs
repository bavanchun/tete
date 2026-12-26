//! Renders the screens to PNG files, to look at them without a terminal.
//!
//! `cargo run --release -p tete-app --example shots -- <folder>`
//!
//! The data is invented. The fonts are read from the system when this runs.

#[path = "../../src/tests/data/mod.rs"]
mod data;
mod paint;

use std::path::PathBuf;
use std::sync::Arc;

use tete_app::{App, Cmd, Input, Msg, Options, Settings};
use tete_core::{Area, Finding, Lang, Phrase, RecordState};
use tete_ui::{Canvas, Key};

type Failure = Box<dyn std::error::Error>;

/// A session with an answer to every command.
struct Session {
    app: App,
    canvas: Canvas,
    now: f64,
    tick: usize,
    /// A PC with nothing to complain about.
    roomy: bool,
    findings: Vec<Finding>,
    cleaned: Vec<Finding>,
}

impl Session {
    fn new(lang: Lang, size: (i32, i32)) -> Self {
        let pins = data::PINS.map(String::from).to_vec();
        let options = Options { settings: Settings { lang, still: false, pins }, demo: true, calm: false };
        let mut session = Self {
            app: App::new(options, 0.0),
            canvas: Canvas::new(size.0, size.1),
            now: 0.0,
            tick: 0,
            roomy: false,
            findings: data::findings(),
            cleaned: Vec::new(),
        };
        session.app.commands();
        session.hear(Msg::Machine(data::machine()));
        for tick in 0..240 {
            session.hear(Msg::Vitals(data::vitals(tick)));
        }
        session.tick = 240;
        session
    }

    fn hear(&mut self, msg: Msg) {
        self.app.update(msg, self.now);
    }

    /// Lets time pass, frame by frame.
    fn wait(&mut self, seconds: f64) {
        let end = self.now + seconds;
        while self.now < end {
            if self.now >= (self.tick - 240) as f64 * 0.5 {
                let mut vitals = data::vitals(self.tick);
                if self.roomy {
                    vitals.drives[0].free *= 4;
                }
                self.hear(Msg::Vitals(vitals));
                self.tick += 1;
            }
            self.app.draw(&mut self.canvas, self.now);
            self.answer();
            self.now += 1.0 / 60.0;
        }
    }

    /// Only previews are answered here. Everything else is part of a scene.
    fn answer(&mut self) {
        for cmd in self.app.commands() {
            match cmd {
                Cmd::Preview { path, width, height, .. } => {
                    let plain = path.to_string_lossy().contains("Bình đồ");
                    let sketch = (!plain).then(|| Arc::new(data::sketch(width, height)));
                    self.hear(Msg::Preview { path, sketch });
                }
                Cmd::Clean(findings) => self.cleaned = findings,
                _ => {}
            }
        }
    }

    fn scan(&mut self, areas: usize) {
        for area in Area::ALL.into_iter().take(areas) {
            self.hear(Msg::ScanEntered(area));
            for finding in self.findings.clone().into_iter().filter(|f| f.area == area) {
                self.hear(Msg::Found(Box::new(finding)));
            }
        }
    }

    fn finish(&mut self, areas_done: usize) {
        let stopped = areas_done < Area::ALL.len();
        self.hear(Msg::ScanFinished { at: data::at(25, 8, 20), areas_done, skipped: 2, stopped });
    }

    /// Everything known, nothing moving.
    fn settled(lang: Lang, size: (i32, i32)) -> Self {
        let mut session = Self::new(lang, size);
        session.wait(0.1);
        session.scan(14);
        session.finish(14);
        session.hear(Msg::Startup(data::startup()));
        session.hear(Msg::Drawings(data::drawings()));
        session.hear(Msg::DrawingsFinished);
        session.wait(2.0);
        session
    }

    fn press(&mut self, keys: &[Key]) {
        for &key in keys {
            self.app.input(Input::Key(key), self.now);
            self.wait(0.05);
        }
        self.wait(1.2);
    }

    fn cleaned(&mut self, keep_one: bool) {
        let mut moved = self.cleaned.clone();
        let mut kept = Vec::new();
        if keep_one && moved.len() > 1 {
            let stayed = moved.remove(1);
            let why = Phrase::new("đang được dùng nên giữ nguyên", "in use, so it stayed where it was");
            kept.push((stayed.id, why));
        }
        let refs: Vec<&Finding> = moved.iter().collect();
        let mut journal = data::journal();
        journal.insert(0, data::recycled(7, &refs, RecordState::Open));
        self.hear(Msg::Journal(journal));
        let bytes = moved.iter().map(|f| f.bytes).sum();
        let moved = moved.into_iter().map(|f| f.id).collect();
        self.hear(Msg::CleanFinished { moved, kept, bytes, record: Some(7) });
        self.wait(1.0);
    }
}

struct Album {
    painter: paint::Painter,
    folder: PathBuf,
    suffix: String,
}

impl Album {
    fn add(&mut self, name: &str, session: &Session) -> Result<(), Failure> {
        let file = self.folder.join(format!("{name}-{}.png", self.suffix));
        self.painter.save(&session.canvas, &file)
    }
}

fn main() -> Result<(), Failure> {
    let folder = std::env::args().nth(1).ok_or("Give a folder for the pictures")?;
    let mut album =
        Album { painter: paint::Painter::new()?, folder: PathBuf::from(folder), suffix: String::new() };
    std::fs::create_dir_all(&album.folder)?;
    for lang in [Lang::Vi, Lang::En] {
        for size in [(120, 30), (80, 24)] {
            album.suffix = format!("{}-{}", lang.code(), size.0);
            health(&mut album, lang, size)?;
            cleanup(&mut album, lang, size)?;
            cleaning(&mut album, lang, size)?;
            startup(&mut album, lang, size)?;
            drawings(&mut album, lang, size)?;
            overlays(&mut album, lang, size)?;
        }
    }
    for (name, size) in [("huge", (240, 60)), ("middle", (100, 40)), ("small", (62, 14))] {
        album.suffix = format!("vi-{name}");
        let mut session = Session::settled(Lang::Vi, size);
        album.add("size-health", &session)?;
        session.press(&[Key::Char('2'), Key::Down]);
        album.add("size-cleanup", &session)?;
        session.press(&[Key::Char('4')]);
        album.add("size-drawings", &session)?;
    }
    Ok(())
}

fn health(album: &mut Album, lang: Lang, size: (i32, i32)) -> Result<(), Failure> {
    let mut session = Session::new(lang, size);
    session.wait(0.4);
    session.scan(8);
    session.wait(0.6);
    album.add("health-checking", &session)?;
    session.finish(7);
    session.wait(0.6);
    album.add("health-halted", &session)?;
    let session = Session::settled(lang, size);
    album.add("health", &session)?;
    let mut empty = Session::new(lang, size);
    empty.roomy = true;
    empty.wait(0.6);
    empty.finish(14);
    empty.hear(Msg::Startup(Vec::new()));
    empty.wait(12.0);
    album.add("health-full-moon", &empty)
}

fn cleanup(album: &mut Album, lang: Lang, size: (i32, i32)) -> Result<(), Failure> {
    let mut early = Session::new(lang, size);
    early.press(&[Key::Char('2')]);
    early.scan(5);
    early.wait(0.6);
    album.add("cleanup-checking", &early)?;
    let mut session = Session::settled(lang, size);
    session.press(&[Key::Char('2')]);
    album.add("cleanup", &session)?;
    session.press(&[Key::Down, Key::Down]);
    album.add("cleanup-row", &session)?;
    session.press(&[Key::Right]);
    album.add("cleanup-details", &session)?;
    session.press(&[Key::Left, Key::End, Key::Right, Key::Down, Key::Down, Key::Char(' ')]);
    album.add("cleanup-hold", &session)?;
    let mut empty = Session::new(lang, size);
    empty.finish(14);
    empty.press(&[Key::Char('2')]);
    album.add("cleanup-empty", &empty)
}

fn cleaning(album: &mut Album, lang: Lang, size: (i32, i32)) -> Result<(), Failure> {
    let mut session = Session::settled(lang, size);
    session.press(&[Key::Char('2'), Key::Char('a'), Key::Enter]);
    album.add("cleaning-1-ask", &session)?;
    session.press(&[Key::Enter]);
    let half = session.cleaned.iter().map(|f| f.bytes).sum::<u64>() * 3 / 5;
    session.hear(Msg::CleanProgress(half));
    session.wait(0.6);
    album.add("cleaning-2-running", &session)?;
    session.cleaned(true);
    album.add("cleaning-3-moved", &session)?;
    session.press(&[Key::Char('x')]);
    album.add("cleaning-4-sure", &session)?;
    session.press(&[Key::Esc, Key::Esc]);
    album.add("cleaning-5-waiting", &session)?;
    session.press(&[Key::Char('1')]);
    session.wait(3.0);
    album.add("cleaning-6-health", &session)?;
    session.press(&[Key::Char('2'), Key::Char('x'), Key::Right, Key::Enter]);
    session.hear(Msg::Purged { record: 7, bytes: 9 << 30, failed: 0 });
    session.wait(0.6);
    album.add("cleaning-7-purged", &session)
}

fn startup(album: &mut Album, lang: Lang, size: (i32, i32)) -> Result<(), Failure> {
    let mut session = Session::settled(lang, size);
    session.press(&[Key::Char('3')]);
    album.add("startup", &session)?;
    session.press(&[Key::Char(' ')]);
    album.add("startup-pinned", &session)?;
    session.press(&[Key::End, Key::Up, Key::Up, Key::Up, Key::Up, Key::Right]);
    album.add("startup-unknown", &session)?;
    let mut early = Session::new(lang, size);
    early.press(&[Key::Char('3')]);
    album.add("startup-reading", &early)?;
    early.hear(Msg::Startup(Vec::new()));
    early.wait(0.3);
    album.add("startup-none", &early)
}

fn drawings(album: &mut Album, lang: Lang, size: (i32, i32)) -> Result<(), Failure> {
    let mut session = Session::settled(lang, size);
    session.press(&[Key::Char('4')]);
    album.add("drawings", &session)?;
    session.press(&[Key::Down, Key::Down, Key::Down]);
    album.add("drawings-older", &session)?;
    session.press(&[Key::Enter]);
    album.add("drawings-ask", &session)?;
    session.press(&[Key::Esc, Key::End]);
    if size.0 < 100 {
        session.app.input(Input::Click { x: 0, y: 0, double: false }, session.now);
    }
    album.add("drawings-blank", &session)?;
    session.press(&"/mong".chars().map(Key::Char).collect::<Vec<_>>());
    album.add("drawings-search", &session)?;
    session.press(&"xyz".chars().map(Key::Char).collect::<Vec<_>>());
    album.add("drawings-no-match", &session)?;
    let mut early = Session::new(lang, size);
    early.press(&[Key::Char('4')]);
    album.add("drawings-looking", &early)?;
    early.hear(Msg::DrawingsFinished);
    early.wait(0.3);
    album.add("drawings-none", &early)
}

fn overlays(album: &mut Album, lang: Lang, size: (i32, i32)) -> Result<(), Failure> {
    let mut session = Session::settled(lang, size);
    session.press(&[Key::Char('?')]);
    album.add("help", &session)?;
    session.press(&[Key::Esc, Key::Char('n')]);
    album.add("log-empty", &session)?;
    session.hear(Msg::Journal(data::journal()));
    session.wait(0.2);
    album.add("log", &session)?;
    session.press(&[Key::Esc, Key::Char('2'), Key::Char('2')]);
    let to_game = [Key::Down; 24];
    for key in to_game {
        session.app.input(Input::Key(key), session.now);
        session.wait(0.02);
        let on_app = (0..session.canvas.height()).any(|y| {
            let line = session.canvas.line(y);
            line.contains("▌") && line.contains("Red Dead")
        });
        if on_app {
            break;
        }
    }
    session.press(&[Key::Enter]);
    album.add("uninstall", &session)
}
