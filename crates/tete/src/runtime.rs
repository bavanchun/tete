//! The loop that connects the terminal, the interface and the system.

use std::io::{self, Write as _, stdout};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::{event, terminal};
use tete_app::{App, Cmd, Input, Msg, Options};
use tete_ui::Canvas;

use crate::terminal::{Pixels, Reader, Screen, Signal};
use crate::timings::{Frame, Timings};

/// Carries out what the interface asks for and reports back with messages.
pub trait Backend {
    fn run(&mut self, cmd: Cmd);
}

pub enum Event {
    Signal(Signal),
    Message(Msg),
}

/// Frames never follow each other faster than this, except after input.
const FRAME: Duration = Duration::from_micros(16_600);

/// Reads the keyboard and the mouse until the program ends.
pub fn listen(out: Sender<Event>) {
    thread::spawn(move || {
        let mut reader = Reader::default();
        while let Ok(event) = event::read() {
            if let Some(signal) = reader.read(&event, Instant::now())
                && out.send(Event::Signal(signal)).is_err()
            {
                return;
            }
        }
    });
}

pub struct Runtime {
    app: App,
    screen: Screen,
    canvas: Canvas,
    started: Instant,
    drawn: Instant,
    timings: Timings,
}

/// What an event means for the next frame, from least to most pressing.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Urgency {
    /// It can wait for its turn.
    Soon,
    /// The user did something and wants to see it.
    Now,
    Quit,
}

enum Wake {
    Event(Event),
    Due,
    /// Nobody is left who could send anything.
    Alone,
}
impl Runtime {
    pub fn new(options: Options, pixels: Pixels, launched: Instant) -> Self {
        let started = Instant::now();
        Self {
            app: App::new(options, 0.0),
            screen: Screen::new(pixels),
            canvas: Canvas::new(0, 0),
            started,
            drawn: started,
            timings: Timings::new(launched),
        }
    }

    /// Runs until the user leaves, and returns how fast it went.
    pub fn run(mut self, events: &Receiver<Event>, backend: &mut dyn Backend) -> io::Result<Timings> {
        self.fit()?;
        while self.obey(backend) {
            self.draw()?;
            // Drawing can ask for more, such as the preview of a row.
            if !self.obey(backend) || self.gather(events)? == Urgency::Quit {
                break;
            }
        }
        backend.run(Cmd::Quit);
        Ok(self.timings)
    }

    /// Waits until there is a reason to draw, and takes in everything that
    /// belongs into the same frame.
    fn gather(&mut self, events: &Receiver<Event>) -> io::Result<Urgency> {
        let mut urgency = match wait(events, self.due()) {
            Wake::Event(event) => self.take(event)?,
            Wake::Due => return Ok(Urgency::Soon),
            Wake::Alone => return Ok(Urgency::Quit),
        };
        while urgency == Urgency::Soon {
            match wait(events, Some(self.drawn + FRAME)) {
                Wake::Event(event) => urgency = self.take(event)?,
                Wake::Due | Wake::Alone => break,
            }
        }
        while urgency == Urgency::Now
            && let Ok(event) = events.try_recv()
        {
            urgency = urgency.max(self.take(event)?);
        }
        Ok(urgency)
    }
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn due(&self) -> Option<Instant> {
        let wake = self.app.wake()?;
        let at = self.started + Duration::from_secs_f64(wake.max(0.0));
        Some(at.max(self.drawn + FRAME))
    }

    /// Hands commands on. `false` if one of them was to quit.
    fn obey(&mut self, backend: &mut dyn Backend) -> bool {
        let mut stay = true;
        for cmd in self.app.commands() {
            stay &= cmd != Cmd::Quit;
            backend.run(cmd);
        }
        stay
    }

    fn take(&mut self, event: Event) -> io::Result<Urgency> {
        let now = self.now();
        Ok(match event {
            Event::Signal(Signal::Quit) => Urgency::Quit,
            Event::Signal(Signal::Input(input)) => {
                if input == Input::Resized {
                    self.fit()?;
                }
                self.app.input(input, now);
                if matches!(input, Input::Hover(_)) { Urgency::Soon } else { Urgency::Now }
            }
            Event::Message(msg) => {
                self.app.update(msg, now);
                Urgency::Soon
            }
        })
    }

    fn fit(&mut self) -> io::Result<()> {
        let (width, height) = terminal::size()?;
        self.canvas = Canvas::new(i32::from(width), i32::from(height));
        self.screen.invalidate();
        Ok(())
    }

    fn draw(&mut self) -> io::Result<()> {
        let start = Instant::now();
        let now = self.now();
        self.app.draw(&mut self.canvas, now);
        let drawn = Instant::now();
        let bytes = self.screen.present(&mut self.canvas);
        let encoded = Instant::now();
        if !bytes.is_empty() {
            let mut out = stdout().lock();
            out.write_all(bytes)?;
            out.flush()?;
        }
        self.timings.record(Frame {
            draw: drawn - start,
            encode: encoded - drawn,
            write: encoded.elapsed(),
            bytes: bytes.len(),
        });
        self.app.shown(self.now());
        self.drawn = start;
        Ok(())
    }
}

/// Waits for an event, at most until `due`.
///
/// Timed waits on a channel are only as fine as the system's clock tick, 15 ms
/// on Windows, which is too coarse for smooth movement. The last stretch is
/// therefore slept in short, precise steps.
fn wait(events: &Receiver<Event>, due: Option<Instant>) -> Wake {
    const TICK: Duration = Duration::from_millis(18);
    const STEP: Duration = Duration::from_millis(3);
    let Some(due) = due else { return events.recv().map_or(Wake::Alone, Wake::Event) };
    loop {
        let left = due.saturating_duration_since(Instant::now());
        let event = if left > TICK * 2 {
            events.recv_timeout(left - TICK).map_err(|e| e == RecvTimeoutError::Disconnected)
        } else {
            events.try_recv().map_err(|e| e == TryRecvError::Disconnected)
        };
        match event {
            Ok(event) => return Wake::Event(event),
            Err(true) => return Wake::Alone,
            Err(false) if left.is_zero() => return Wake::Due,
            Err(false) if left <= TICK * 2 => thread::sleep(left.min(STEP)),
            Err(false) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;

    #[test]
    fn waiting_ends_on_time_or_with_an_event() {
        let (out, events) = channel();
        let start = Instant::now();
        assert!(matches!(wait(&events, Some(start + Duration::from_millis(30))), Wake::Due));
        let late = start.elapsed();
        assert!(late >= Duration::from_millis(30), "{late:?}");
        out.send(Event::Signal(Signal::Quit)).unwrap();
        assert!(matches!(wait(&events, None), Wake::Event(_)));
        drop(out);
        assert!(matches!(wait(&events, None), Wake::Alone));
        assert!(matches!(wait(&events, Some(Instant::now() + Duration::from_secs(9))), Wake::Alone));
    }
}
