//! Borrowing the terminal and giving it back the way it was.

use std::io::{self, Write as _, stdout};
use std::sync::Once;

use crossterm::event::{DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen, SetTitle};
use crossterm::{cursor, execute};
use tete_ui::{Rgb, color};

/// The terminal belongs to Tê Tê while this value lives.
pub struct Session(());

impl Session {
    pub fn start() -> io::Result<Self> {
        restore_on_panic();
        terminal::enable_raw_mode()?;
        // From here on, dropping the value undoes whatever was done.
        let session = Self(());
        execute!(
            stdout(),
            EnterAlternateScreen,
            cursor::Hide,
            EnableMouseCapture,
            EnableFocusChange,
            SetTitle("Tê Tê")
        )?;
        // The rim around the cells takes the background colour as well.
        let Rgb(r, g, b) = color::BG;
        write!(stdout(), "\x1b]11;rgb:{r:02x}/{g:02x}/{b:02x}\x1b\\")?;
        stdout().flush()?;
        Ok(session)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        reset();
    }
}

/// Puts the terminal back in order. Harmless if it already is.
pub fn reset() {
    // There is nobody left to tell if this fails.
    let _ = write!(stdout(), "\x1b[?2026l\x1b[0m\x1b]111\x1b\\");
    let _ = execute!(stdout(), DisableFocusChange, DisableMouseCapture, cursor::Show, LeaveAlternateScreen);
    let _ = terminal::disable_raw_mode();
}

/// A panic message on the alternate screen would vanish with it.
fn restore_on_panic() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let report = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            reset();
            report(info);
        }));
    });
}
