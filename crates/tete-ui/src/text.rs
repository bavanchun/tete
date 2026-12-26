//! Measuring and shortening text. Everything counts in terminal cells.

use std::borrow::Cow;

use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};
use unicode_width::UnicodeWidthChar;

/// Composed form, so that `ê` is one character. Only ever used for display:
/// a path must reach the disk exactly as the disk spelled it.
pub fn compose(text: &str) -> Cow<'_, str> {
    if is_nfc_quick(text.chars()) == IsNormalized::Yes {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.nfc().collect())
    }
}

/// Cells taken by one character: 0, 1 or 2.
pub fn cells(c: char) -> i32 {
    // Control characters are drawn as a visible stand-in.
    c.width().map_or(1, |w| w as i32)
}

pub fn width(text: &str) -> i32 {
    compose(text).chars().map(cells).sum()
}

/// The longest start of `text` that fits.
fn head(text: &str, max: i32) -> &str {
    let mut used = 0;
    for (at, c) in text.char_indices() {
        used += cells(c);
        if used > max {
            return &text[..at];
        }
    }
    text
}

fn tail(text: &str, max: i32) -> &str {
    let mut used = 0;
    for (at, c) in text.char_indices().rev() {
        used += cells(c);
        if used > max {
            return &text[at + c.len_utf8()..];
        }
    }
    text
}

/// Shortens at the end: `Leftover tempo…`.
pub fn cut(text: &str, max: i32) -> Cow<'_, str> {
    let text = compose(text);
    if width(&text) <= max {
        return text;
    }
    if max < 1 {
        return Cow::Borrowed("");
    }
    Cow::Owned(format!("{}…", head(&text, max - 1)))
}

/// Shortens in the middle, for names whose end matters: `Đồ án B…tầng.rvt`.
pub fn cut_middle(text: &str, max: i32) -> Cow<'_, str> {
    let text = compose(text);
    if width(&text) <= max {
        return text;
    }
    if max < 1 {
        return Cow::Borrowed("");
    }
    let right = (max - 1) * 2 / 5;
    Cow::Owned(format!("{}…{}", head(&text, max - 1 - right), tail(&text, right)))
}

/// Breaks into lines at spaces. A single word that is too long gets cut.
pub fn wrap(text: &str, max: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0;
    for word in compose(text).split_whitespace() {
        let word = cut(word, max);
        let w = width(&word);
        if used > 0 && used + 1 + w > max {
            lines.push(std::mem::take(&mut line));
            used = 0;
        }
        if used > 0 {
            line.push(' ');
            used += 1;
        }
        line.push_str(&word);
        used += w;
    }
    if used > 0 {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_do_not_widen_vietnamese() {
        assert_eq!(width("Tê Tê"), 5);
        assert_eq!(width("Te\u{302} Te\u{302}"), 5);
        assert_eq!(width("日本"), 4);
    }

    #[test]
    fn cutting_stays_within_the_limit() {
        for max in 0..12 {
            for text in ["Bộ nhớ đệm đồ họa", "日本語の名前", "a", ""] {
                assert!(width(&cut(text, max)) <= max);
                assert!(width(&cut_middle(text, max)) <= max);
            }
        }
        assert_eq!(cut("Bộ nhớ đệm", 6), "Bộ nh…");
        assert_eq!(cut_middle("Nhà 5 tầng.rvt", 10), "Nhà 5 …rvt");
    }

    #[test]
    fn wrapping_keeps_every_word() {
        let lines = wrap("Đổi ý thì bấm U để lấy lại", 10);
        assert!(lines.iter().all(|l| width(l) <= 10));
        assert_eq!(lines.join(" "), "Đổi ý thì bấm U để lấy lại");
        assert!(wrap("  ", 10).is_empty());
    }
}
