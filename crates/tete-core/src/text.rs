//! Text in both languages, and the way each language writes numbers.

use std::borrow::Cow;

use chrono::{DateTime, Datelike, Local, Timelike};

/// A language the interface can speak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Vi,
    En,
}

impl Lang {
    /// Picks the variant that belongs to this language.
    pub fn pick<T>(self, vi: T, en: T) -> T {
        match self {
            Self::Vi => vi,
            Self::En => en,
        }
    }

    pub fn other(self) -> Self {
        self.pick(Self::En, Self::Vi)
    }

    pub fn code(self) -> &'static str {
        self.pick("vi", "en")
    }

    /// A number with a fixed count of decimals: `12,4` or `12.4`.
    pub fn decimal(self, value: f64, places: usize) -> String {
        let text = format!("{value:.places$}");
        self.pick(text.replace('.', ","), text)
    }

    /// A whole number with grouped thousands: `1.234` or `1,234`.
    pub fn count(self, value: u64) -> String {
        let digits = value.to_string();
        let mut out = String::with_capacity(digits.len() + digits.len() / 3);
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(self.pick('.', ','));
            }
            out.push(digit);
        }
        out
    }

    /// A size the way Explorer counts it, in steps of 1024.
    pub fn size(self, bytes: u64) -> String {
        const KB: f64 = 1024.0;
        const MB: f64 = KB * 1024.0;
        const GB: f64 = MB * 1024.0;
        let b = bytes as f64;
        if b >= 1000.0 * MB {
            format!("{} GB", self.decimal(b / GB, 1))
        } else if b >= 9.95 * MB {
            format!("{:.0} MB", b / MB)
        } else if b >= MB {
            format!("{} MB", self.decimal(b / MB, 1))
        } else if b > 0.0 {
            format!("{:.0} KB", (b / KB).max(1.0))
        } else {
            "0 KB".to_owned()
        }
    }

    /// Whole gigabytes, for totals: `476`.
    pub fn gigabytes(self, bytes: u64, places: usize) -> String {
        self.decimal(bytes as f64 / (1u64 << 30) as f64, places)
    }

    /// `26/12/2026` or `26 Dec 2026`.
    pub fn date(self, at: DateTime<Local>) -> String {
        const MONTHS: [&str; 12] =
            ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        match self {
            Self::Vi => format!("{:02}/{:02}/{}", at.day(), at.month(), at.year()),
            Self::En => format!("{} {} {}", at.day(), MONTHS[at.month0() as usize], at.year()),
        }
    }

    /// `08:20`.
    pub fn time(self, at: DateTime<Local>) -> String {
        format!("{:02}:{:02}", at.hour(), at.minute())
    }

    /// A count with its noun. Vietnamese nouns do not change.
    pub fn many(self, n: u64, vi: &str, one: &str, more: &str) -> String {
        let noun = match self {
            Self::Vi => vi,
            Self::En if n == 1 => one,
            Self::En => more,
        };
        format!("{} {noun}", self.count(n))
    }
}

/// One piece of text written in both languages.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Phrase {
    pub vi: Cow<'static, str>,
    pub en: Cow<'static, str>,
}

impl Phrase {
    pub const fn new(vi: &'static str, en: &'static str) -> Self {
        Self { vi: Cow::Borrowed(vi), en: Cow::Borrowed(en) }
    }

    /// For text with values in it. The closure runs once per language.
    pub fn with(write: impl Fn(Lang) -> String) -> Self {
        Self { vi: Cow::Owned(write(Lang::Vi)), en: Cow::Owned(write(Lang::En)) }
    }

    /// A name that is the same in both languages.
    pub fn same(name: impl Into<String>) -> Self {
        let name = name.into();
        Self { vi: Cow::Owned(name.clone()), en: Cow::Owned(name) }
    }

    pub fn get(&self, lang: Lang) -> &str {
        lang.pick(&self.vi, &self.en)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_the_language() {
        assert_eq!(Lang::Vi.count(1_234_567), "1.234.567");
        assert_eq!(Lang::En.count(999), "999");
        assert_eq!(Lang::En.count(1_000), "1,000");
        assert_eq!(Lang::Vi.decimal(12.35, 1), "12,3");
    }

    #[test]
    fn sizes_read_like_explorer() {
        assert_eq!(Lang::En.size(0), "0 KB");
        assert_eq!(Lang::En.size(12), "1 KB");
        assert_eq!(Lang::Vi.size(3 << 20), "3,0 MB");
        assert_eq!(Lang::En.size(162 << 20), "162 MB");
        assert_eq!(Lang::Vi.size(5_820 << 20), "5,7 GB");
        assert_eq!(Lang::En.size(1_020 << 20), "1.0 GB");
    }

    #[test]
    fn only_english_nouns_change() {
        assert_eq!(Lang::En.many(1, "mục", "item", "items"), "1 item");
        assert_eq!(Lang::En.many(2, "mục", "item", "items"), "2 items");
        assert_eq!(Lang::Vi.many(2, "mục", "item", "items"), "2 mục");
    }
}
