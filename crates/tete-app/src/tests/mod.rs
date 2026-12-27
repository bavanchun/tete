//! Whole sessions, played without a terminal.

mod clicks;
mod data;
mod flows;
mod fuzz;
mod looks;
mod others;
mod put_back;

use tete_core::{Area, Finding, Lang, Phrase, RecordState};
use tete_ui::{Canvas, Key};

use crate::{App, Cmd, Input, Msg, Options, Settings};

/// One frame, in seconds.
const FRAME: f64 = 1.0 / 60.0;

struct Session {
    app: App,
    canvas: Canvas,
    now: f64,
    /// Everything that was asked for and not looked at yet.
    asked: Vec<Cmd>,
}

impl Session {
    fn new(lang: Lang) -> Self {
        Self::with(Options {
            settings: Settings { lang, still: false, pins: data::PINS.map(String::from).to_vec() },
            ..Options::default()
        })
    }

    fn with(options: Options) -> Self {
        let app = App::new(options, 0.0);
        let mut session = Self { app, canvas: Canvas::new(120, 30), now: 0.0, asked: Vec::new() };
        session.frame();
        session
    }

    /// The PC is known and nothing moves any more.
    fn settled(lang: Lang) -> Self {
        let mut session = Self::new(lang);
        session.learn();
        session.asked.clear();
        session
    }

    fn learn(&mut self) {
        self.hear(Msg::Machine(data::machine()));
        self.hear(Msg::Vitals(data::vitals(0)));
        self.scan(Area::ALL.len());
        self.finish(Area::ALL.len());
        self.hear(Msg::Startup(data::startup()));
        self.hear(Msg::Drawings(data::drawings()));
        self.hear(Msg::DrawingsFinished);
        self.wait(6.0);
    }

    fn resize(&mut self, w: i32, h: i32) {
        self.canvas = Canvas::new(w, h);
        self.app.input(Input::Resized, self.now);
        self.frame();
    }

    fn frame(&mut self) {
        self.app.draw(&mut self.canvas, self.now);
        self.app.shown(self.now);
        self.asked.extend(self.app.commands());
        self.now += FRAME;
    }

    fn wait(&mut self, seconds: f64) {
        // Everything that moves is at rest at both ends, and once in between.
        self.frame();
        self.now += seconds / 2.0;
        self.frame();
        self.now += seconds / 2.0;
        self.frame();
        self.frame();
    }

    fn hear(&mut self, msg: Msg) {
        self.app.update(msg, self.now);
        self.frame();
    }

    fn scan(&mut self, areas: usize) {
        for area in Area::ALL.into_iter().take(areas) {
            self.hear(Msg::ScanEntered(area));
            for finding in data::findings().into_iter().filter(|f| f.area == area) {
                self.hear(Msg::Found(Box::new(finding)));
            }
        }
    }

    fn finish(&mut self, areas_done: usize) {
        let stopped = areas_done < Area::ALL.len();
        self.hear(Msg::ScanFinished { at: data::at(25, 8, 20), areas_done, skipped: 2, stopped });
    }

    fn key(&mut self, key: Key) {
        self.app.input(Input::Key(key), self.now);
        self.frame();
    }

    /// Presses one key for every character.
    fn keys(&mut self, keys: &str) {
        for c in keys.chars() {
            self.key(Key::Char(c));
        }
    }

    fn click(&mut self, x: i32, y: i32, double: bool) {
        self.app.input(Input::Click { x, y, double }, self.now);
        self.frame();
    }

    /// Clicks the first place that shows this text.
    fn click_on(&mut self, text: &str) {
        let (x, y) =
            self.find(text).unwrap_or_else(|| panic!("{text} is not on the screen:\n{}", self.text()));
        self.click(x, y, false);
    }

    fn find(&self, text: &str) -> Option<(i32, i32)> {
        (0..self.canvas.height()).find_map(|y| {
            let line = self.canvas.line(y);
            line.find(text).map(|at| (tete_ui::text::width(&line[..at]), y))
        })
    }

    fn sees(&self, text: &str) -> bool {
        self.find(text).is_some()
    }

    fn text(&self) -> String {
        (0..self.canvas.height()).map(|y| self.canvas.line(y) + "\n").collect()
    }

    fn asked(&mut self) -> Vec<Cmd> {
        std::mem::take(&mut self.asked)
    }

    /// Lets the cleaning that was asked for succeed, apart from `stay`.
    fn answer_clean(&mut self, stay: &[&str]) -> Vec<Finding> {
        let asked = self.asked();
        let Some(Cmd::Clean(findings)) = asked.iter().find(|c| matches!(c, Cmd::Clean(_))) else {
            panic!("nothing was asked to be cleaned: {asked:?}");
        };
        let (kept, moved): (Vec<_>, Vec<_>) =
            findings.iter().cloned().partition(|f| stay.contains(&f.id.as_str()));
        let record = data::recycled(9, &moved.iter().collect::<Vec<_>>(), RecordState::Open);
        self.hear(Msg::Journal(vec![record]));
        let why = Phrase::new("đang được dùng", "in use");
        self.hear(Msg::CleanFinished {
            moved: moved.iter().map(|f| f.id.clone()).collect(),
            kept: kept.into_iter().map(|f| (f.id, why.clone())).collect(),
            bytes: moved.iter().map(|f| f.bytes).sum(),
            record: (!moved.is_empty()).then_some(9),
        });
        self.wait(1.0);
        moved
    }
}

const BOTH: [Lang; 2] = [Lang::Vi, Lang::En];
