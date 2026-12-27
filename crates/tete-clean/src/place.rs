//! Comparing where paths lie, no matter how they are spelled.

use std::path::{Component, Path};

use unicode_normalization::UnicodeNormalization;

/// A path reduced to what makes it the same place: no difference between
/// capitals, between composed and decomposed accents, or between `name` and
/// `name.`, and `..` is followed.
///
/// It errs towards "same", so it may only be used to refuse things, never to
/// allow them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place(Vec<String>);

impl Place {
    pub fn of(path: &Path) -> Self {
        let mut names = Vec::new();
        // How many names belong to the drive, which has nothing above it.
        let mut top = 0;
        for part in path.components() {
            match part {
                Component::Prefix(drive) => {
                    let drive = fold(&drive.as_os_str().to_string_lossy());
                    names.push(drive.trim_start_matches(r"\\?\").to_owned());
                    top = 1;
                }
                Component::Normal(name) => names.push(fold(&name.to_string_lossy())),
                Component::ParentDir => names.truncate(top.max(names.len().saturating_sub(1))),
                Component::RootDir | Component::CurDir => {}
            }
        }
        Self(names)
    }

    /// Folded names, the drive first where there is one.
    pub fn names(&self) -> &[String] {
        &self.0
    }

    /// True for the place itself as well.
    pub fn is_within(&self, other: &Self) -> bool {
        self.0.starts_with(&other.0)
    }

    /// True for the place itself and for everything directly inside it.
    pub fn is_at_most_one_below(&self, other: &Self) -> bool {
        self.is_within(other) && self.0.len() <= other.0.len() + 1
    }

    /// Would removing one of them take the other along, or part of it?
    pub fn overlaps(&self, other: &Self) -> bool {
        self.is_within(other) || other.is_within(self)
    }
}

pub fn fold(name: &str) -> String {
    let folded: String = name.nfc().flat_map(char::to_lowercase).nfc().collect();
    folded.trim_end_matches(['.', ' ']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling_does_not_hide_a_place() {
        let composed = Path::new("base").join("\u{110}\u{1ed3} \u{e1}n");
        let decomposed = Path::new("BASE").join("\u{111}o\u{302}\u{300} A\u{301}N.");
        assert_eq!(Place::of(&composed), Place::of(&decomposed));
        assert_ne!(Place::of(&composed), Place::of(Path::new("base")));
    }

    #[test]
    fn the_way_back_up_is_followed() {
        let place = |path: &str| Place::of(Path::new(path));
        assert_eq!(place("a/temp/sub/../pkg/setup.msi"), place("a/temp/pkg/setup.msi"));
        assert_eq!(place("a/b/../../temp"), place("temp"));
        assert_eq!(place("a/./b//c"), place("a/b/c"));
        if cfg!(windows) {
            assert_eq!(place(r"C:\..\..\temp"), place(r"C:\temp"));
        }
    }

    #[test]
    fn similar_names_are_not_inside_each_other() {
        let (temp, longer) = (Place::of(Path::new("a/temp")), Place::of(Path::new("a/temp2")));
        assert!(!longer.overlaps(&temp));
        assert!(Place::of(Path::new("a/temp/x")).overlaps(&temp));
        assert!(temp.overlaps(&Place::of(Path::new("a"))));
        assert!(!Place::of(Path::new("a/temp/x/y")).is_at_most_one_below(&temp));
    }
}
