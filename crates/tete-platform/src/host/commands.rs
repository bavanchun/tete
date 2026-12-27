//! Finding the paths in a command line, as the registry has them.

use std::path::PathBuf;

/// Every absolute path that `text` may be naming.
///
/// Without quotes, a space can end a path or belong to it, and a semicolon can
/// do either anywhere. Then all readings
/// are returned: one too many only means that one more thing is left alone.
/// `variable` gives the value of `%NAME%`.
pub fn paths_in(text: &str, variable: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let text = kernel_forms(&expand(text, &variable), &variable);
    let mut found = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = next_path(rest) {
        let quoted = rest[..start].ends_with('"');
        let tail = &rest[start..];
        let end = tail.find('"').unwrap_or(tail.len());
        // Another path can follow without quotes in between.
        let end = next_path(&tail[2..end]).map_or(end, |next| next + 2);
        let closed = quoted && tail[end..].starts_with('"');
        let ends: &[char] = if closed { &[';'] } else { &[' ', '\t', ',', ';', '\''] };
        found.extend(readings(&tail[..end], ends));
        rest = &tail[end..];
    }
    found
}

/// The piece up to every sign that may end a path, and as a whole.
fn readings(piece: &str, ends: &[char]) -> impl Iterator<Item = PathBuf> {
    piece
        .match_indices(ends)
        .map(|(at, _)| at)
        .chain([piece.len()])
        .map(|end| piece[..end].trim_end())
        // A drive alone is what remains of a longer path cut at a space.
        .filter(|path| !is_drive_only(path))
        .map(PathBuf::from)
}

fn is_drive_only(path: &str) -> bool {
    let Some(rest) = path.get(3..) else {
        return true;
    };
    let bytes = path.as_bytes();
    let drive = bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
    drive && rest.split(['\\', '/']).all(|part| part.trim_matches(['.', ' ']).is_empty())
}

/// Where the next `X:\` begins.
fn next_path(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    bytes.windows(3).enumerate().find_map(|(at, w)| {
        let starts = at == 0 || !bytes[at - 1].is_ascii_alphanumeric();
        let path = w[0].is_ascii_alphabetic() && w[1] == b':' && matches!(w[2], b'\\' | b'/');
        (starts && path).then_some(at)
    })
}

/// Services name their files the way the kernel does: `\SystemRoot\…`,
/// `\??\C:\…`, or relative to the Windows folder.
fn kernel_forms(text: &str, variable: &impl Fn(&str) -> Option<String>) -> String {
    let text = text.trim().trim_start_matches(r"\??\");
    let lower = text.to_ascii_lowercase();
    for (prefix, keep) in [(r"\systemroot\", 12), (r"system32\", 0), (r"syswow64\", 0)] {
        if lower.starts_with(prefix)
            && let Some(root) = variable("SystemRoot")
        {
            return format!(r"{root}\{}", &text[keep..]);
        }
    }
    text.to_owned()
}

pub(crate) fn expand(text: &str, variable: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        let (before, after) = rest.split_at(start);
        out.push_str(before);
        let value = after[1..].find('%').and_then(|end| Some((variable(&after[1..=end])?, end + 2)));
        match value {
            Some((value, used)) => {
                out.push_str(&value);
                rest = &after[used..];
            }
            None => {
                out.push('%');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(text: &str) -> Vec<String> {
        let variable = |name: &str| match name.to_ascii_lowercase().as_str() {
            "systemroot" => Some(r"C:\Windows".to_owned()),
            _ => None,
        };
        paths_in(text, variable).into_iter().map(|path| path.display().to_string()).collect()
    }

    #[test]
    fn quotes_leave_no_doubt() {
        assert_eq!(
            paths(r#""C:\Program Files\A\u.exe" /S "D:\x y""#),
            [r"C:\Program Files\A\u.exe", r"D:\x y"]
        );
        assert_eq!(paths(r#"rundll32 "C:\a b\c.dll",Remove"#), [r"C:\a b\c.dll"]);
    }

    #[test]
    fn without_quotes_every_reading_counts() {
        let found = paths(r"C:\Program Files\A\a.exe /k D:\data\x");
        assert!(found.contains(&r"C:\Program Files\A\a.exe".to_owned()));
        assert!(found.contains(&r"D:\data\x".to_owned()));
        assert!(paths(r"C:\a\b.dll,-100").contains(&r"C:\a\b.dll".to_owned()));
    }

    #[test]
    fn lists_and_single_quotes_end_a_path_too() {
        let found = paths(r"C:\Temp\pkg;D:\other");
        assert!(found.contains(&r"C:\Temp\pkg".to_owned()), "{found:?}");
        assert!(found.contains(&r"D:\other".to_owned()), "{found:?}");
        let found = paths(r#""C:\my pkg;D:\other""#);
        assert!(found.contains(&r"C:\my pkg".to_owned()), "{found:?}");
        let found = paths(r"-Command & 'C:\my tool\run.ps1'");
        assert!(found.contains(&r"C:\my tool\run.ps1".to_owned()), "{found:?}");
        assert!(paths(r#""C:\a b,D:\other""#).contains(&r"C:\a b".to_owned()));
        // The sign can be part of a name as well.
        assert!(paths(r"C:\a;b\c.exe").contains(&r"C:\a;b\c.exe".to_owned()));
        assert!(paths(r#""C:\a;b\c.exe""#).contains(&r"C:\a;b\c.exe".to_owned()));
    }

    #[test]
    fn variables_and_kernel_forms_are_resolved() {
        assert_eq!(paths(r"%SystemRoot%\x.exe"), [r"C:\Windows\x.exe"]);
        assert_eq!(paths(r"\SystemRoot\System32\d.sys"), [r"C:\Windows\System32\d.sys"]);
        assert_eq!(paths(r"system32\drivers\d.sys"), [r"C:\Windows\system32\drivers\d.sys"]);
        assert_eq!(paths(r"\??\D:\d.sys"), [r"D:\d.sys"]);
        assert_eq!(paths(r"100% D:\d.sys"), [r"D:\d.sys"]);
    }

    #[test]
    fn text_without_a_path_gives_none() {
        for text in ["", "MsiExec.exe /X{0}", "%", "%%", "http://a/b", "é:\\", "C:"] {
            assert_eq!(paths(text), [""; 0], "{text}");
        }
    }

    #[test]
    fn names_in_vietnamese_stay_whole() {
        assert_eq!(paths("\"D:\\Đồ án\\vẽ.exe\" -x"), ["D:\\Đồ án\\vẽ.exe"]);
    }

    #[test]
    fn quoted_drive_root_is_ignored() {
        assert_eq!(paths(r#""C:\""#), [""; 0]);
        assert_eq!(paths(r#""C:/""#), [""; 0]);
    }

    #[test]
    fn quoted_drive_root_variants_are_ignored() {
        for text in [r#""C:\\""#, r#""C:\ ""#, r#""C://""#, r#""C:\. ""#, r#""C:\..""#] {
            assert_eq!(paths(text), [""; 0], "{text}");
        }
    }
}
