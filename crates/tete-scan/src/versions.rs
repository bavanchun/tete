//! Comparing product names and version numbers.

use std::cmp::Ordering;

use tete_core::host::InstalledApp;

use crate::product::Product;

/// Words that installers add to the name of what they install.
const FILLER: [&str; 9] =
    ["setup", "installer", "install", "version", "bit", "win", "windows10", "edition", "user"];

/// Words that mark a version as not finished yet.
const TRIALS: [&str; 10] =
    ["alpha", "beta", "rc", "pre", "preview", "dev", "nightly", "canary", "insider", "snapshot"];

/// What may follow the numbers without making it another version: a note in
/// brackets, the number of a build, and the mark of Git for Windows.
const HARMLESS: [&str; 3] = ["(", "+", "windows"];

/// `2.1-beta.1`: the numbers it starts with, and what follows them.
struct Version<'a> {
    numbers: Vec<u64>,
    rest: &'a str,
}

/// What the part after the numbers says about a version.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rest {
    /// It is the version with these numbers.
    Finished,
    /// It comes before that version.
    Trial,
    /// A repaired one, a later one, or something else altogether.
    Unclear,
}

impl<'a> Version<'a> {
    fn of(text: &'a str) -> Self {
        let mut rest = text.trim().trim_start_matches(['v', 'V']);
        let mut numbers = Vec::new();
        loop {
            let part = rest.trim_start();
            let end = part.find(|c: char| !c.is_ascii_digit()).unwrap_or(part.len());
            let (digits, after) = part.split_at(end);
            let Ok(number) = digits.parse() else { break };
            numbers.push(number);
            rest = after;
            match after.trim_start().strip_prefix(['.', ',']) {
                Some(next) => rest = next,
                None => break,
            }
        }
        Self { numbers, rest: rest.trim() }
    }

    fn rest(&self) -> Rest {
        let rest = self.rest.to_lowercase();
        let tail = rest.trim_start_matches(|c: char| c == '-' || c == '_' || c.is_whitespace());
        let end = tail.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(tail.len());
        let (word, after) = tail.split_at(end);
        // As in `rc1` and `b3`.
        let short = ["a", "b"].contains(&word) && after.starts_with(|c: char| c.is_ascii_digit());
        let mentions_trial = || rest.split(|c: char| !c.is_alphabetic()).any(|word| TRIALS.contains(&word));
        if TRIALS.contains(&word) || short {
            Rest::Trial
        } else if rest.is_empty() || HARMLESS.iter().any(|start| rest.starts_with(start)) && !mentions_trial()
        {
            Rest::Finished
        } else {
            Rest::Unclear
        }
    }
}

/// Compares `1.4.322` and `1.10` number by number. `None` if one of them has
/// no number to start with, or if the numbers are the same and what follows
/// them does not say which one is newer.
pub fn compare(a: &str, b: &str) -> Option<Ordering> {
    let (a, b) = (Version::of(a), Version::of(b));
    if a.numbers.is_empty() || b.numbers.is_empty() {
        return None;
    }
    let length = a.numbers.len().max(b.numbers.len());
    let at = |list: &[u64], index: usize| list.get(index).copied().unwrap_or(0);
    let order = (0..length)
        .map(|index| at(&a.numbers, index).cmp(&at(&b.numbers, index)))
        .find(|order| order.is_ne());
    order.or_else(|| match (a.rest(), b.rest()) {
        _ if a.rest.to_lowercase() == b.rest.to_lowercase() => Some(Ordering::Equal),
        (Rest::Trial, Rest::Finished) => Some(Ordering::Less),
        (Rest::Finished, Rest::Trial) => Some(Ordering::Greater),
        // Two different builds of one version, unless one of them says nothing.
        (Rest::Finished, Rest::Finished) => {
            (a.rest.is_empty() || b.rest.is_empty()).then_some(Ordering::Equal)
        }
        _ => None,
    })
}

/// The words of a product name without versions, architectures and filler.
pub fn plain_name(name: &str) -> String {
    let lowered = name.to_lowercase();
    lowered
        .split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '+' || c == '#'))
        .filter(|word| {
            !word.is_empty()
                && !FILLER.contains(word)
                && architecture(word).is_none()
                && !(word.starts_with(|c: char| c.is_ascii_digit()) && word.contains('.'))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn architecture(word: &str) -> Option<u8> {
    match word {
        "x64" | "amd64" | "win64" | "64" | "x86_64" => Some(64),
        "x86" | "win32" | "32" => Some(32),
        "arm64" => Some(65),
        _ => None,
    }
}

fn architecture_in(name: &str) -> Option<u8> {
    name.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '_')).find_map(architecture)
}

/// The installed app that makes this installer unnecessary: the same product
/// in the same or a newer version.
pub fn covered_by<'a>(product: &Product, installed: &'a [InstalledApp]) -> Option<&'a InstalledApp> {
    let name = plain_name(&product.name);
    if name.chars().count() < 3 {
        return None;
    }
    installed.iter().find(|app| {
        !app.hidden
            && plain_name(&app.name) == name
            && match (architecture_in(&app.name), architecture_in(&product.name)) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            }
            && compare(&app.version, &product.version).is_some_and(Ordering::is_ge)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, version: &str) -> InstalledApp {
        InstalledApp { name: name.into(), version: version.into(), ..InstalledApp::default() }
    }

    fn product(name: &str, version: &str) -> Product {
        Product { name: name.into(), version: version.into() }
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert_eq!(compare("1.10", "1.9.5"), Some(Ordering::Greater));
        assert_eq!(compare("8.0.34", "8.0.34.0"), Some(Ordering::Equal));
        assert_eq!(compare("v2.1-beta", "2.1"), Some(Ordering::Less));
        assert_eq!(compare("", "1"), None);
        assert_eq!(compare("unknown", "1"), None);
    }

    #[test]
    fn a_comma_separates_numbers_as_well() {
        assert_eq!(compare("1, 9, 0, 0", "1.9"), Some(Ordering::Equal));
        assert_eq!(compare("1,10", "1.9.5"), Some(Ordering::Greater));
        assert_eq!(compare("1, 8, 0, 0", "1.9"), Some(Ordering::Less));
        let installed = [app("Trình vẽ", "1, 8, 0, 0")];
        assert!(covered_by(&product("Trình vẽ", "1.9"), &installed).is_none());
        assert!(covered_by(&product("Trình vẽ", "1.8"), &installed).is_some());
    }

    #[test]
    fn what_follows_the_numbers_may_leave_the_question_open() {
        for (a, b) in [
            ("2.1", "2.1-hotfix"),
            ("2.1", "2.1 SP1"),
            ("2.1", "2.1-1"),
            ("2.1", "2.1a"),
            ("2.1", "2.1 (beta 2)"),
            ("2.1-beta", "2.1-hotfix"),
            ("2.1+77", "2.1+78"),
            ("2.1.windows.1", "2.1.windows.2"),
        ] {
            assert_eq!((compare(a, b), compare(b, a)), (None, None), "{a} {b}");
        }
        assert_eq!(compare("2.1-hotfix", "2.1-HOTFIX"), Some(Ordering::Equal));
        assert_eq!(compare("2.1-hotfix", "2.2"), Some(Ordering::Less));
        // A repaired installer is not the one that is installed.
        let installed = [app("Trình vẽ", "2.1")];
        assert!(covered_by(&product("Trình vẽ", "2.1-hotfix"), &installed).is_none());
    }

    #[test]
    fn an_installer_is_covered_by_the_same_or_a_newer_version() {
        let installed = [app("Trình vẽ - 8.0.34 (x64)", "8.0.34.100")];
        assert!(covered_by(&product("Trình vẽ Setup", "8.0.34"), &installed).is_some());
        assert!(covered_by(&product("Trình vẽ Setup", "8.0.35"), &installed).is_none());
        assert!(covered_by(&product("Trình vẽ (x86)", "8.0.1"), &installed).is_none());
        assert!(covered_by(&product("Trình vẽ Pro", "8.0.1"), &installed).is_none());
        assert!(covered_by(&product("Setup", "1.0"), &installed).is_none());
    }

    #[test]
    fn a_hidden_entry_proves_nothing() {
        let mut hidden = app("Trình vẽ", "9");
        hidden.hidden = true;
        assert!(covered_by(&product("Trình vẽ", "1"), &[hidden]).is_none());
    }

    #[test]
    fn a_trial_version_comes_before_the_finished_one() {
        for trial in
            ["2.1-beta.1", "2.1-beta", "2.1.0-rc.2", "2.1rc1", "2.1b3", "2.1 Beta 2", "2.1.preview.4"]
        {
            assert_eq!(compare(trial, "2.1"), Some(Ordering::Less), "{trial}");
            assert_eq!(compare("2.1", trial), Some(Ordering::Greater), "{trial}");
            assert_eq!(compare(trial, "2.0.9"), Some(Ordering::Greater), "{trial}");
            assert_eq!(compare(trial, trial), Some(Ordering::Equal), "{trial}");
        }
        assert_eq!(compare("2.1-beta.2", "2.1-beta.10"), None);
        for finished in ["2.1 (x64)", "2.1.0 (WinBuild.160101.0800)", "2.1.windows.1", "2.1+77"] {
            assert_eq!(compare(finished, "2.1"), Some(Ordering::Equal), "{finished}");
        }
    }

    #[test]
    fn a_trial_version_does_not_cover_the_finished_installer() {
        let installed = [app("Trình vẽ", "2.1-beta.1")];
        assert!(covered_by(&product("Trình vẽ", "2.1"), &installed).is_none());
        assert!(covered_by(&product("Trình vẽ", "2.1.1"), &installed).is_none());
        assert!(covered_by(&product("Trình vẽ", "2.0"), &installed).is_some());
    }
}
