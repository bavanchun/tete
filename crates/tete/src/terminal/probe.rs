//! Asks the terminal what it can show.

use std::io::{self, Write as _, stdout};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};

use super::screen::Pixels;
use super::sixel::CellSize;

/// A terminal answers within a few milliseconds. One that does not know the
/// question stays silent.
const PATIENCE: Duration = Duration::from_millis(250);

/// Has to run in raw mode, before anything else reads the keyboard.
///
/// On Windows the answer arrives as if it had been typed. Elsewhere crossterm
/// keeps it to itself, so characters are used there unless asked otherwise.
pub fn probe() -> io::Result<Pixels> {
    if !cfg!(windows) {
        return Ok(Pixels::Blocks);
    }
    // Every terminal answers the second question, which ends the wait.
    write!(stdout(), "\x1b[16t\x1b[c")?;
    stdout().flush()?;
    let deadline = Instant::now() + PATIENCE;
    let mut answer = String::new();
    while !answer.ends_with('c') {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || !event::poll(left)? {
            break;
        }
        if let Event::Key(key) = event::read()?
            && key.kind != KeyEventKind::Release
        {
            match key.code {
                KeyCode::Char(c) => answer.push(c),
                KeyCode::Esc => answer.push('\x1b'),
                _ => {}
            }
        }
    }
    Ok(understand(&answer))
}

/// `ESC [ 6 ; height ; width t` is the size of a cell, and `4` among the
/// attributes in `ESC [ ? … c` means that pictures work.
fn understand(answer: &str) -> Pixels {
    let mut size = None;
    let mut pictures = false;
    for part in answer.split("[").skip(1) {
        if let Some(body) = part.strip_prefix("6;").and_then(|p| p.split_once('t')) {
            size = body.0.split_once(';').and_then(|(h, w)| {
                let (height, width) = (h.parse().ok()?, w.parse().ok()?);
                (4..=100).contains(&width).then_some(())?;
                (8..=200).contains(&height).then_some(CellSize { width, height })
            });
        } else if let Some((body, _)) = part.strip_prefix('?').and_then(|p| p.split_once('c')) {
            pictures = body.split(';').skip(1).any(|attribute| attribute == "4");
        }
    }
    match size {
        Some(cell) if pictures => Pixels::Sixel(cell),
        _ => Pixels::Blocks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_need_both_answers() {
        let cell = CellSize { width: 10, height: 20 };
        assert_eq!(understand("\x1b[6;20;10t\x1b[?61;4;6;7c"), Pixels::Sixel(cell));
        assert_eq!(understand("\x1b[?61;4;6;7c"), Pixels::Blocks);
        assert_eq!(understand("\x1b[6;20;10t\x1b[?61;6;14c"), Pixels::Blocks);
        assert_eq!(understand("\x1b[6;20;10t\x1b[?4;6c"), Pixels::Blocks);
        assert_eq!(understand("\x1b[6;0;0t\x1b[?61;4c"), Pixels::Blocks);
        assert_eq!(understand("what?"), Pixels::Blocks);
        assert_eq!(understand(""), Pixels::Blocks);
    }
}
