//! Searching the way people type: without Vietnamese marks and in any case.

use tete_core::{Drawing, DrawingKind};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Folds Vietnamese marks and case, for searching: "Đồ án" becomes "do an".
pub fn fold(text: &str) -> String {
    text.nfd()
        .filter(|&c| !is_combining_mark(c))
        .flat_map(char::to_lowercase)
        // Unicode does not treat the stroke of "đ" as a mark.
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect()
}

/// Whether every word of the query occurs in the name, the folder, the release
/// or the program.
pub fn matches(drawing: &Drawing, query: &str) -> bool {
    let program = match drawing.kind {
        DrawingKind::Revit => "revit",
        DrawingKind::AutoCad => "autocad",
    };
    let release = drawing.release.map(|year| year.to_string());
    let text =
        fold(&format!("{} {} {} {program}", drawing.name, drawing.folder, release.unwrap_or_default()));
    fold(query).split_whitespace().all(|word| text.contains(word))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::SystemTime;

    use super::*;

    fn drawing() -> Drawing {
        Drawing {
            path: PathBuf::new(),
            name: "Khung trục 3 - bố trí thép.dwg".to_owned(),
            kind: DrawingKind::AutoCad,
            release: Some(2018),
            bytes: 0,
            modified: SystemTime::UNIX_EPOCH,
            folder: "D:\\Đồ án\\BTCT 2".to_owned(),
            sample: false,
            backups: 0,
        }
    }

    #[test]
    fn folding_drops_marks_and_case() {
        assert_eq!(fold("Đồ án"), "do an");
        assert_eq!(fold("ĐƯỜNG đi"), "duong di");
        // The same name with its marks stored apart.
        assert_eq!(fold("o\u{302}\u{300}"), "o");
    }

    #[test]
    fn every_word_must_be_somewhere() {
        for query in ["", "thep", "THÉP khung", "do an autocad", "2018 btct dwg"] {
            assert!(matches(&drawing(), query), "{query}");
        }
        for query in ["revit", "thep mong", "2027"] {
            assert!(!matches(&drawing(), query), "{query}");
        }
    }
}
