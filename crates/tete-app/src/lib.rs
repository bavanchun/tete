//! The interface: its state, its four screens and its dialogs.
//!
//! Everything here is a function of messages, input and time, so a test can
//! play a whole session without a terminal.

mod acts;
mod dialogs;
mod fold;
mod input;
mod layout;
pub mod message;
mod screens;
mod state;
#[cfg(test)]
mod tests;
mod widgets;
mod words;

pub use message::{Cmd, Msg, Settings};

use tete_scene::Scene;
use tete_ui::{Canvas, Key, Motion, Rect, color};

use acts::{Act, Spot};
use input::Reader;
use layout::Layout;
use state::State;
use widgets::{Ui, footer, header, toast};

/// What the user did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    Key(Key),
    /// Position in cells.
    Click {
        x: i32,
        y: i32,
        double: bool,
    },
    Hover(Option<(i32, i32)>),
    /// Positive scrolls down.
    Wheel(i32),
    Resized,
    /// The window gained or lost the keyboard.
    Focus(bool),
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub settings: Settings,
    /// Invented data. The header says so.
    pub demo: bool,
    /// The system asks programs to move as little as possible.
    pub calm: bool,
}

/// The whole interface.
pub struct App {
    state: State,
    motion: Motion,
    scene: Scene,
    reader: Reader,
    /// What the last frame offered to the mouse. Later ones lie on top.
    spots: Vec<(Rect, Spot)>,
    /// The text of the last frame, so that tests can see whether it was
    /// readable.
    #[cfg(test)]
    written: Vec<(i32, i32, String)>,
}

impl App {
    /// Queues the commands that load everything the first screen needs.
    pub fn new(options: Options, now: f64) -> Self {
        Self {
            motion: Motion::new(options.calm),
            state: State::new(options, now),
            scene: Scene::default(),
            reader: Reader::default(),
            spots: Vec::new(),
            #[cfg(test)]
            written: Vec::new(),
        }
    }

    /// `now` is in seconds and never runs backwards.
    pub fn input(&mut self, input: Input, now: f64) {
        self.state.now = now;
        match input {
            Input::Key(key) => {
                self.state.touch();
                let typing = self.state.drawings.typing && self.state.overlay.is_none();
                if let Some(act) = self.reader.read(key, typing, now) {
                    self.state.act(act);
                }
            }
            Input::Click { x, y, double } => {
                self.state.touch();
                let hit = self.spots.iter().rev().find(|(area, _)| area.contains(x, y));
                if let Some(spot) = hit.map(|(_, spot)| spot.clone()) {
                    self.state.click(spot, double);
                }
            }
            Input::Wheel(by) => {
                self.state.touch();
                self.state.act(Act::Move(by));
            }
            Input::Hover(at) => {
                self.state.touch();
                self.state.hover = at;
            }
            Input::Resized => self.motion.settle(),
            Input::Focus(focused) => self.state.focus(focused),
        }
    }

    pub fn update(&mut self, msg: Msg, now: f64) {
        self.state.now = now;
        self.state.hear(msg);
    }

    /// May ask for something, like the preview of the selected drawing, so take
    /// the commands after drawing as well.
    pub fn draw(&mut self, canvas: &mut Canvas, now: f64) {
        let size = (canvas.width(), canvas.height());
        self.state.tick(size, now);
        self.motion.begin(now);
        screens::follow(&mut self.motion, &self.state);
        canvas.clear(color::BG);

        let state = &self.state;
        let mut ui = Ui::new(canvas, &mut self.motion, &mut self.spots, state.lang(), state.hover);
        if Layout::fits(size) {
            screens::draw(&mut ui, &mut self.scene, state);
            header::draw(&mut ui, state);
            footer::draw(&mut ui, state);
            toast::draw(&mut ui, state);
            dialogs::draw(&mut ui, state);
        } else {
            screens::too_small(&mut ui, state);
        }
        #[cfg(test)]
        {
            self.written = std::mem::take(&mut ui.written);
        }
        if let Some(due) = self.state.due() {
            self.motion.wake_in((due - now).max(0.0));
        }
    }

    /// Call it once the last frame is really on the screen. Clicks that delete
    /// something count only after their question could be read.
    pub fn shown(&mut self, now: f64) {
        let visible = Layout::fits(self.state.size);
        if let Some(overlay) = &mut self.state.overlay {
            overlay.look(visible, now);
        }
    }

    /// When the next frame is due if nothing else happens. `None`: sleep.
    pub fn wake(&self) -> Option<f64> {
        self.motion.wake()
    }

    /// Takes the commands that piled up since the last call.
    pub fn commands(&mut self) -> Vec<Cmd> {
        self.state.take_commands()
    }
}
