//! Searching without marks and without upper case, so that `do an` finds
//! `Đồ án`.

use unicode_normalization::UnicodeNormalization;

pub fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .flat_map(|c| if matches!(c, 'đ' | 'Đ') { 'd'.to_lowercase() } else { c.to_lowercase() })
        .collect()
}

/// Does the folded text contain every word of the folded query?
pub fn matches(folded: &str, query: &str) -> bool {
    query.split_whitespace().all(|word| folded.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_case_do_not_matter() {
        let name = fold("Đồ án BTCT 2 - Nhà 5 TẦNG.rvt");
        assert_eq!(name, "do an btct 2 - nha 5 tang.rvt");
        assert!(matches(&name, &fold("nhà  ĐỒ")));
        assert!(matches(&name, &fold("nha\u{300}")));
        assert!(matches(&name, ""));
        assert!(!matches(&name, &fold("nha cau")));
    }
}
