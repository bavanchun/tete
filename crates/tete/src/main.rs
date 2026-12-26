//! Tê Tê, a calm caretaker for your PC, right in the terminal.

mod args;
mod config;
mod pc;
mod runtime;
mod terminal;
mod timings;

use std::io::{self, IsTerminal, stdin, stdout};
use std::process::ExitCode;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Instant;

use tete_app::{Cmd, Msg, Options, Settings};
use tete_demo::Demo;
use tete_platform::dirs;

use args::{Args, Look, Mode};
use config::Config;
use pc::Pc;
use runtime::{Backend, Event, Runtime};
use terminal::{CellSize, Pixels, Session};
use timings::Timings;

fn main() -> ExitCode {
    let launched = Instant::now();
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(mistake) => {
            eprintln!("tete: {mistake}\nTry: tete --help");
            return ExitCode::from(2);
        }
    };
    match args.mode {
        Mode::Help => print!("{}", args::HELP),
        Mode::Version => println!("tete {}", env!("CARGO_PKG_VERSION")),
        Mode::ResetTerminal => terminal::reset(),
        Mode::Run => match run(&args, launched) {
            Ok(timings) if args.timings => print!("{timings}"),
            Ok(_) => {}
            Err(error) => {
                eprintln!("tete: {error}");
                return ExitCode::FAILURE;
            }
        },
    }
    ExitCode::SUCCESS
}

fn run(args: &Args, launched: Instant) -> io::Result<Timings> {
    if !stdin().is_terminal() || !stdout().is_terminal() {
        return Err(io::Error::other("Tê Tê needs a terminal window"));
    }
    let (out, events) = channel();
    // Opened before the terminal changes, so that a failure can be read.
    let (mut backend, stored): (Box<dyn Backend>, Settings) = if args.demo {
        let demo = Demo::new(messages(out.clone()));
        (Box::new(Invented(demo)), Settings { pins: Demo::pins(), ..Settings::default() })
    } else {
        let folder = dirs::data().ok_or_else(|| io::Error::other("there is no folder for Tê Tê's files"))?;
        let config = Config::new(folder.clone());
        let stored = config.load();
        (Box::new(Pc::new(out.clone(), Config::new(folder))?), stored)
    };
    let session = Session::start()?;
    let pixels = match args.look {
        Some(Look::Pictures) => Pixels::Sixel(CellSize { width: 10, height: 20 }),
        Some(Look::Characters) => Pixels::Blocks,
        None => terminal::probe()?,
    };
    // After the terminal was asked about itself: both read from it.
    runtime::listen(out);
    let options = Options { settings: settings(args, stored), demo: args.demo, calm: false };
    let timings = Runtime::new(options, pixels, launched).run(&events, backend.as_mut());
    drop(session);
    timings
}

fn settings(args: &Args, stored: Settings) -> Settings {
    Settings { lang: args.lang.unwrap_or(stored.lang), still: args.still || stored.still, ..stored }
}

/// A channel for messages only, which ends in the channel for all events.
fn messages(out: Sender<Event>) -> Sender<Msg> {
    let (sender, receiver) = channel();
    thread::spawn(move || {
        for msg in receiver {
            if out.send(Event::Message(msg)).is_err() {
                return;
            }
        }
    });
    sender
}

struct Invented(Demo);

impl Backend for Invented {
    fn run(&mut self, cmd: Cmd) {
        self.0.run(cmd);
    }
}
