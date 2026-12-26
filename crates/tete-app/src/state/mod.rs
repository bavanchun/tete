//! Everything the interface knows. Plain data and transitions, no drawing.

pub mod cleaning;
pub mod cleanup;
pub mod drawings;
pub mod health;
pub mod hear;
pub mod journal;
pub mod overlay;
pub mod pc;
pub mod previews;
pub mod scan;
pub mod startup;

use tete_core::{Lang, Phrase};
use tete_ui::Rgb;
use tete_ui::color;

use crate::layout::{Layout, keep_visible};
use crate::{Cmd, Options, Settings};
use cleanup::Cleanup;
use drawings::Drawings;
use journal::Journal;
use overlay::Overlay;
use pc::Pc;
use previews::Previews;
use scan::Scan;
use startup::Startup;

/// Without input for this long, in seconds, the scenery comes to rest.
const ATTENTION: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Health,
    Cleanup,
    Startup,
    Drawings,
}

impl Screen {
    pub const ALL: [Self; 4] = [Self::Health, Self::Cleanup, Self::Startup, Self::Drawings];

    /// The screen `by` tabs further, around the end.
    pub fn turn(self, by: i32) -> Self {
        Self::ALL[(self as i32 + by).rem_euclid(4) as usize]
    }
}

/// A short message above the key hints.
#[derive(Debug, Clone)]
pub struct Toast {
    pub text: Phrase,
    pub ink: Rgb,
    pub since: f64,
    /// Seconds until it is gone.
    pub stay: f64,
}

#[derive(Debug)]
pub struct State {
    pub settings: Settings,
    pub demo: bool,
    pub calm: bool,
    pub size: (i32, i32),
    pub now: f64,
    /// When the user last did something.
    touched: f64,
    focused: bool,
    pub hover: Option<(i32, i32)>,
    pub screen: Screen,
    /// In a narrow window the details take the place of the list.
    pub details: bool,
    pub toast: Option<Toast>,
    pub overlay: Option<Overlay>,
    pub pc: Pc,
    pub scan: Scan,
    /// The selected row of the Health screen, and the first visible one.
    pub issue: usize,
    pub issue_top: usize,
    pub cleanup: Cleanup,
    pub startup: Startup,
    pub drawings: Drawings,
    pub previews: Previews,
    pub journal: Journal,
    /// The system page for startup entries was opened, so the list may change
    /// behind our back.
    pub away: bool,
    outbox: Vec<Cmd>,
}

impl State {
    pub fn new(options: Options, now: f64) -> Self {
        Self {
            settings: options.settings,
            demo: options.demo,
            calm: options.calm,
            size: (120, 30),
            now,
            touched: now,
            focused: true,
            hover: None,
            screen: Screen::Health,
            details: false,
            toast: None,
            overlay: None,
            pc: Pc::default(),
            scan: Scan::start(),
            issue: 0,
            issue_top: 0,
            cleanup: Cleanup::default(),
            startup: Startup::default(),
            drawings: Drawings::default(),
            previews: Previews::default(),
            journal: Journal::default(),
            away: false,
            outbox: vec![Cmd::Scan { from: 0 }, Cmd::LoadStartup, Cmd::FindDrawings],
        }
    }

    pub const fn lang(&self) -> Lang {
        self.settings.lang
    }

    pub fn layout(&self) -> Layout {
        Layout::new(self.size)
    }

    pub fn is_pinned(&self, id: &str) -> bool {
        self.settings.pins.iter().any(|p| p == id)
    }

    /// Whether the scenery moves.
    pub fn lively(&self) -> bool {
        !self.calm && !self.settings.still && self.focused && self.now - self.touched < ATTENTION
    }

    pub fn touch(&mut self) {
        self.touched = self.now;
    }

    pub fn focus(&mut self, focused: bool) {
        self.focused = focused;
        if focused {
            self.touch();
            if std::mem::take(&mut self.away) {
                self.ask_for(Cmd::LoadStartup);
            }
        } else {
            self.hover = None;
        }
    }

    pub fn ask_for(&mut self, cmd: Cmd) {
        self.outbox.push(cmd);
    }

    pub fn take_commands(&mut self) -> Vec<Cmd> {
        std::mem::take(&mut self.outbox)
    }

    pub fn save(&mut self) {
        self.ask_for(Cmd::Save(self.settings.clone()));
    }

    pub fn say(&mut self, text: Phrase) {
        self.show_toast(text, color::MOON, 4.0);
    }

    pub fn warn(&mut self, text: Phrase) {
        self.show_toast(text, color::WARN, 4.0);
    }

    /// Stays longer, because the user may want to act on it.
    pub fn say_undoable(&mut self, text: Phrase) {
        self.show_toast(text, color::MOON, 6.0);
    }

    pub fn complain(&mut self, text: Phrase) {
        self.show_toast(text, color::CRITICAL, 7.0);
    }

    fn show_toast(&mut self, text: Phrase, ink: Rgb, stay: f64) {
        self.toast = Some(Toast { text, ink, since: self.now, stay });
    }

    /// Lets time pass and brings everything in line with the window.
    pub fn tick(&mut self, size: (i32, i32), now: f64) {
        self.now = now;
        self.size = size;
        self.toast.take_if(|t| now - t.since >= t.stay);
        self.scroll();
        self.look_at_drawing();
    }

    fn scroll(&mut self) {
        let layout = self.layout();
        let rows = |h: i32| h.max(1) as usize;
        let list = layout.split().list;
        self.cleanup.scroll(rows(list.h - CLEANUP_HEAD - CLEANUP_FOOT));
        self.startup.scroll(rows(list.h - STARTUP_HEAD), &self.settings.pins);
        self.drawings.scroll(rows(layout.drawings().list.h - DRAWINGS_HEAD));
        self.journal.scroll(rows(overlay::log_rows(layout.frame.h)));
        let count = self.issues().len();
        self.issue = self.issue.min(count.saturating_sub(1));
        let health = layout.health();
        let shown = rows((health.issues.h - health.lead) / 2);
        self.issue_top = keep_visible(self.issue_top, self.issue, self.issue, shown, count);
    }

    /// The details of a drawing, if they are on the screen.
    fn look_at_drawing(&mut self) {
        let layout = self.layout();
        let sheet = layout.drawings().side.or(self.details.then(|| layout.sheet()));
        let visible = self.screen == Screen::Drawings && Layout::fits(self.size);
        let (Some(sheet), true) = (sheet, visible) else { return };
        let file = self.drawings.current().map(|s| &s.file);
        let paper = layout.paper(sheet);
        let wanted = self.previews.follow(file.map(|f| f.path.as_path()), paper, self.now);
        if let (Some((width, height)), Some(file)) = (wanted, file) {
            let cmd = Cmd::Preview { path: file.path.clone(), kind: file.kind, width, height };
            self.ask_for(cmd);
        }
    }

    /// When [`State::tick`] has something to do, apart from movement.
    pub fn due(&self) -> Option<f64> {
        let toast = self.toast.as_ref().map(|t| t.since + t.stay);
        let preview = self.previews.due().filter(|_| self.screen == Screen::Drawings);
        [toast, preview].into_iter().flatten().reduce(f64::min)
    }
}

/// Rows above the list of each screen.
pub const CLEANUP_HEAD: i32 = 3;
/// An empty row and the status line.
pub const CLEANUP_FOOT: i32 = 2;
pub const STARTUP_HEAD: i32 = 2;
/// The last of them stays empty below the list.
pub const DRAWINGS_HEAD: i32 = 5;
