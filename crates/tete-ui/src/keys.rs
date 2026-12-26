//! Keys, and how to read them while a Vietnamese input method is on.
//!
//! An input method such as UniKey turns `u` followed by `x` into `ũ`: it sends
//! a Backspace, then the marked letter, and sometimes the letters after it
//! again. A program with one-letter shortcuts must see the `x` that was
//! pressed, not the letters that were sent.

use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Tab,
    BackTab,
    Enter,
    Esc,
    Backspace,
    Delete,
    Refresh,
    Undo,
}

/// Recovers the key that was pressed from what the input method sent.
#[derive(Debug, Default)]
pub struct Shortcuts {
    sent: Vec<char>,
    erased: Vec<char>,
}

impl Shortcuts {
    const MEMORY: usize = 8;

    /// Call this for every key that is not a letter, or after a pause.
    pub fn forget(&mut self) {
        self.sent.clear();
        self.erased.clear();
    }

    pub fn backspace(&mut self) {
        if let Some(c) = self.sent.pop() {
            self.erased.insert(0, c);
        }
    }

    /// The shortcut behind this character, in lower case. `None` if it only
    /// repeats something that was already handled.
    pub fn read(&mut self, c: char) -> Option<char> {
        if self.sent.len() == Self::MEMORY {
            self.sent.remove(0);
        }
        self.sent.push(c);
        if self.erased.is_empty() {
            return Some(last_key(c));
        }
        let before = self.erased.remove(0);
        if base(before) != base(c) {
            self.erased.clear();
            return Some(last_key(c));
        }
        (marks(c).len() > marks(before).len()).then(|| last_key(c))
    }
}

fn marks(c: char) -> Vec<char> {
    match c {
        'đ' | 'Đ' => vec!['đ'],
        _ => c.nfd().skip(1).collect(),
    }
}

fn base(c: char) -> char {
    match c {
        'đ' | 'Đ' => 'd',
        _ => c.nfd().next().unwrap_or(c).to_ascii_lowercase(),
    }
}

/// The key that finished this character in the Telex way of typing. Acute and
/// grave mean 1 and 2, because VNI users type them that way and no shortcut
/// uses S or F.
fn last_key(c: char) -> char {
    match marks(c).last() {
        Some('\u{301}') => '1',
        Some('\u{300}') => '2',
        Some('\u{309}') => 'r',
        Some('\u{303}') => 'x',
        Some('\u{323}') => 'j',
        Some('\u{306}' | '\u{31b}') => 'w',
        _ => base(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays what a terminal receives. `<` stands for a Backspace.
    fn play(sent: &str) -> String {
        let mut keys = Shortcuts::default();
        let mut out = String::new();
        for c in sent.chars() {
            if c == '<' {
                keys.backspace();
            } else {
                out.extend(keys.read(c));
            }
        }
        out
    }

    #[test]
    fn plain_letters_pass_through() {
        assert_eq!(play("Uxa1?"), "uxa1?");
    }

    #[test]
    fn telex_marks_give_back_the_key() {
        assert_eq!(play("u<ũ"), "ux");
        assert_eq!(play("a<â"), "aa");
        assert_eq!(play("d<đ"), "dd");
        assert_eq!(play("o<ơ"), "ow");
        assert_eq!(play("a<ạ"), "aj");
        assert_eq!(play("a<ả"), "ar");
    }

    #[test]
    fn letters_that_are_sent_again_do_not_count_twice() {
        assert_eq!(play("un<<ũn"), "unx");
        assert_eq!(play("an<<ânl"), "anal");
    }

    #[test]
    fn taking_a_mark_back_is_one_key() {
        // Pressing X twice in Telex undoes the tilde and leaves a plain x.
        assert_eq!(play("a<ã<ax"), "axx");
    }

    #[test]
    fn vni_digits_still_switch_screens() {
        assert_eq!(play("a<á"), "a1");
        assert_eq!(play("a<à"), "a2");
    }

    #[test]
    fn a_letter_composed_elsewhere_counts_once() {
        assert_eq!(play("ũ"), "x");
    }
}
