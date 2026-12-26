//! Terminal events in the words of the interface.

use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind};
use tete_app::Input;
use tete_ui::Key;

const DOUBLE_CLICK: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Signal {
    Input(Input),
    /// Ctrl+C always works, whatever is on screen.
    Quit,
}

/// Remembers the last click, because terminals only report single ones.
#[derive(Debug, Default)]
pub struct Reader {
    clicked: Option<(u16, u16, Instant)>,
}

impl Reader {
    pub fn read(&mut self, event: &Event, now: Instant) -> Option<Signal> {
        let input = match event {
            Event::Key(key) if key.kind == KeyEventKind::Release => return None,
            Event::Key(key) if ctrl(key, 'c') => return Some(Signal::Quit),
            Event::Key(key) => Input::Key(translate(key)?),
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    let double = self.click(mouse.column, mouse.row, now);
                    Input::Click { x: i32::from(mouse.column), y: i32::from(mouse.row), double }
                }
                MouseEventKind::Moved => Input::Hover(Some((i32::from(mouse.column), i32::from(mouse.row)))),
                MouseEventKind::ScrollUp => Input::Wheel(-1),
                MouseEventKind::ScrollDown => Input::Wheel(1),
                _ => return None,
            },
            Event::Resize(..) => Input::Resized,
            Event::FocusGained => Input::Focus(true),
            Event::FocusLost => Input::Focus(false),
            Event::Paste(_) => return None,
        };
        Some(Signal::Input(input))
    }

    fn click(&mut self, x: u16, y: u16, now: Instant) -> bool {
        let double = self
            .clicked
            .is_some_and(|(lx, ly, at)| (lx, ly) == (x, y) && now.duration_since(at) < DOUBLE_CLICK);
        // A third click starts over.
        self.clicked = (!double).then_some((x, y, now));
        double
    }
}

fn ctrl(key: &KeyEvent, letter: char) -> bool {
    let plain = key.modifiers.contains(KeyModifiers::CONTROL) && !key.modifiers.contains(KeyModifiers::ALT);
    plain && matches!(key.code, KeyCode::Char(c) if c.eq_ignore_ascii_case(&letter))
}

fn translate(key: &KeyEvent) -> Option<Key> {
    if ctrl(key, 'z') {
        return Some(Key::Undo);
    }
    if ctrl(key, 'r') {
        return Some(Key::Refresh);
    }
    Some(match key.code {
        // AltGr is reported as Ctrl+Alt and does type characters.
        KeyCode::Char(c)
            if !key.modifiers.contains(KeyModifiers::CONTROL)
                || key.modifiers.contains(KeyModifiers::ALT) =>
        {
            Key::Char(c)
        }
        KeyCode::Up => Key::Up,
        KeyCode::Down => Key::Down,
        KeyCode::Left => Key::Left,
        KeyCode::Right => Key::Right,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::Tab if key.modifiers.contains(KeyModifiers::SHIFT) => Key::BackTab,
        KeyCode::Tab => Key::Tab,
        KeyCode::BackTab => Key::BackTab,
        KeyCode::Enter => Key::Enter,
        KeyCode::Esc => Key::Esc,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Delete,
        KeyCode::F(5) => Key::Refresh,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyEventState, MouseEvent};

    use super::*;

    fn press(code: KeyCode, modifiers: KeyModifiers) -> Option<Signal> {
        Reader::default().read(&Event::Key(KeyEvent::new(code, modifiers)), Instant::now())
    }

    #[test]
    fn letting_go_of_a_key_is_not_a_key() {
        let up = KeyEvent {
            code: KeyCode::Enter,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Release,
            state: KeyEventState::NONE,
        };
        assert_eq!(Reader::default().read(&Event::Key(up), Instant::now()), None);
    }

    #[test]
    fn control_combinations_never_type_letters() {
        assert_eq!(press(KeyCode::Char('c'), KeyModifiers::CONTROL), Some(Signal::Quit));
        assert_eq!(
            press(KeyCode::Char('z'), KeyModifiers::CONTROL),
            Some(Signal::Input(Input::Key(Key::Undo)))
        );
        assert_eq!(press(KeyCode::Char('x'), KeyModifiers::CONTROL), None);
        assert_eq!(
            press(KeyCode::Char('@'), KeyModifiers::CONTROL | KeyModifiers::ALT),
            Some(Signal::Input(Input::Key(Key::Char('@'))))
        );
    }

    #[test]
    fn two_quick_clicks_on_one_cell_are_a_double_click() {
        let mut reader = Reader::default();
        let start = Instant::now();
        let mut at = |x: u16, ms: u64| {
            let down = MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: x,
                row: 2,
                modifiers: KeyModifiers::NONE,
            };
            match reader.read(&Event::Mouse(down), start + Duration::from_millis(ms)) {
                Some(Signal::Input(Input::Click { double, .. })) => double,
                other => panic!("{other:?}"),
            }
        };
        assert!(!at(1, 0));
        assert!(at(1, 200));
        assert!(!at(1, 300), "the third click is a new first one");
        assert!(!at(5, 350));
        assert!(!at(5, 900));
    }
}
