//! From keys to acts.

use tete_ui::{Key, Shortcuts};

use crate::acts::Act;
use crate::state::Screen;

/// A step that reaches the end of any list.
const FAR: i32 = i32::MAX / 2;
const PAGE: i32 = 10;
/// An input method sends its Backspace and the letters after it at once. After
/// this many seconds the Backspace was a real one.
const PAUSE: f64 = 0.3;

#[derive(Debug, Default)]
pub struct Reader {
    shortcuts: Shortcuts,
    /// When a Backspace came, if it was the last key.
    erased: Option<f64>,
}

impl Reader {
    /// `typing` means that characters belong to the search field.
    pub fn read(&mut self, key: Key, typing: bool, now: f64) -> Option<Act> {
        if typing {
            self.shortcuts.forget();
            match key {
                Key::Char(c) => return Some(Act::Type(c)),
                Key::Backspace => return Some(Act::Erase),
                _ => {}
            }
        }
        match key {
            Key::Char(' ') => self.other(Act::Toggle),
            Key::Char(c) => self.letter(c, now),
            Key::Backspace => {
                self.shortcuts.backspace();
                self.erased = Some(now);
                None
            }
            Key::Up => self.other(Act::Move(-1)),
            Key::Down => self.other(Act::Move(1)),
            Key::Left => self.other(Act::Side(-1)),
            Key::Right => self.other(Act::Side(1)),
            Key::PageUp => self.other(Act::Move(-PAGE)),
            Key::PageDown => self.other(Act::Move(PAGE)),
            Key::Home => self.other(Act::Move(-FAR)),
            Key::End => self.other(Act::Move(FAR)),
            Key::Tab => self.other(Act::Turn(1)),
            Key::BackTab => self.other(Act::Turn(-1)),
            Key::Enter => self.other(Act::Enter),
            Key::Esc => self.other(Act::Esc),
            Key::Refresh => self.other(Act::Recheck),
            Key::Undo => self.other(Act::Undo),
            Key::Delete => {
                self.shortcuts.forget();
                None
            }
        }
    }

    fn other(&mut self, act: Act) -> Option<Act> {
        self.shortcuts.forget();
        self.erased = None;
        Some(act)
    }

    fn letter(&mut self, c: char, now: f64) -> Option<Act> {
        if self.erased.take().is_some_and(|at| now - at > PAUSE) {
            self.shortcuts.forget();
        }
        Some(match self.shortcuts.read(c)? {
            '1' => Act::Go(Screen::Health),
            '2' => Act::Go(Screen::Cleanup),
            '3' => Act::Go(Screen::Startup),
            '4' => Act::Go(Screen::Drawings),
            'a' => Act::TickEasy,
            'l' => Act::Language,
            'm' => Act::Still,
            'n' => Act::Log,
            'o' => Act::Reveal,
            'p' => Act::Pin,
            'q' => Act::Quit,
            'r' => Act::Recheck,
            'u' => Act::Undo,
            'x' => Act::Purge,
            '/' => Act::Find,
            '?' => Act::Help,
            other => Act::Other(other),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(keys: &[(Key, f64)]) -> Vec<Act> {
        let mut reader = Reader::default();
        keys.iter().filter_map(|&(key, at)| reader.read(key, false, at)).collect()
    }

    #[test]
    fn an_input_method_does_not_get_in_the_way() {
        let telex = [(Key::Char('u'), 0.0), (Key::Backspace, 1.0), (Key::Char('ũ'), 1.001)];
        assert_eq!(play(&telex), [Act::Undo, Act::Purge]);
    }

    #[test]
    fn a_real_backspace_does_not_swallow_the_next_key() {
        let keys = [(Key::Char('n'), 0.0), (Key::Backspace, 1.0), (Key::Char('n'), 2.0)];
        assert_eq!(play(&keys), [Act::Log, Act::Log]);
    }

    #[test]
    fn the_search_field_gets_every_character_as_it_is() {
        let mut reader = Reader::default();
        assert_eq!(reader.read(Key::Char('ũ'), true, 0.0), Some(Act::Type('ũ')));
        assert_eq!(reader.read(Key::Char(' '), true, 0.0), Some(Act::Type(' ')));
        assert_eq!(reader.read(Key::Down, true, 0.0), Some(Act::Move(1)));
    }
}
