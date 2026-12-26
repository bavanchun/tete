//! Comparing product names and version numbers.

use std::cmp::Ordering;

use tete_core::host::InstalledApp;

use crate::product::Product;

/// Words that installers add to the name of what they install.
const FILLER: [&str; 9] =
    ["setup", "installer", "install", "version", "bit", "win", "windows10", "edition", "user"];

/// Compares `1.4.322` and `1.10` number by number. `None` if one of them has
/// no number to start with.
pub fn compare(a: &str, b: &str) -> Option<Ordering> {
    let (a, b) = (numbers(a), numbers(b));
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let length = a.len().max(b.len());
    let at = |list: &[u64], index: usize| list.get(index).copied().unwrap_or(0);
    (0..length)
        .map(|index| at(&a, index).cmp(&at(&b, index)))
        .find(|order| order.is_ne())
        .or(Some(Ordering::Equal))
}

fn numbers(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map_while(|part| {
            let digits = part.trim().split(|c: char| !c.is_ascii_digit()).next()?;
            digits.parse().ok()
        })
        .collect()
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
        assert_eq!(compare("v2.1-beta", "2.1"), Some(Ordering::Equal));
        assert_eq!(compare("", "1"), None);
        assert_eq!(compare("unknown", "1"), None);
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
}
