//! Where one item of the Recycle Bin can be found, as text.

use std::path::PathBuf;

use tete_core::{Identity, TrashRef};

/// No Windows path can contain it.
const SEPARATOR: char = '|';

/// Enough to find an item again after a restart, and to notice if something
/// else has taken its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub identity: Identity,
    /// `X:\$Recycle.Bin\<user>\$R….ext`
    pub item: PathBuf,
    pub original: PathBuf,
}

impl Address {
    /// `None` if a path cannot be written as text without loss.
    pub fn encode(&self) -> Option<TrashRef> {
        let Identity { volume, file } = self.identity;
        let item = self.item.to_str()?;
        let original = self.original.to_str()?;
        Some(TrashRef(format!("{volume:x}|{file:x}|{item}|{original}")))
    }

    /// `None` unless it describes an item inside a Recycle Bin. The text comes
    /// from a file that anyone may have edited.
    pub fn decode(text: &TrashRef) -> Option<Self> {
        let mut parts = text.0.split(SEPARATOR);
        let mut next = || parts.next();
        let address = Self {
            identity: Identity {
                volume: u64::from_str_radix(next()?, 16).ok()?,
                file: u128::from_str_radix(next()?, 16).ok()?,
            },
            item: PathBuf::from(next()?),
            original: PathBuf::from(next()?),
        };
        (parts.next().is_none() && Place::of(address.item.to_str()?).is_some()).then_some(address)
    }

    pub fn place(&self) -> Option<Place<'_>> {
        Place::of(self.item.to_str()?)
    }
}

/// The parts of a path that is directly inside a user's Recycle Bin.
#[derive(Debug, PartialEq, Eq)]
pub struct Place<'a> {
    pub user: &'a str,
    /// The folder of that user's bin.
    folder: &'a str,
    /// What follows `$R`.
    tail: &'a str,
}

impl<'a> Place<'a> {
    pub fn of(item: &'a str) -> Option<Self> {
        let mut parts = item.split('\\');
        let (drive, bin, user, name) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        let is_drive = matches!(drive.as_bytes(), [letter, b':'] if letter.is_ascii_alphabetic());
        let tail = name.strip_prefix("$R")?;
        // Windows makes these names itself, so anything unusual is a forgery.
        let is_plain = !tail.is_empty()
            && !tail.contains(['/', ':', '*', '?', '"', '<', '>'])
            && !tail.ends_with(['.', ' ']);
        (parts.next().is_none()
            && is_drive
            && bin.eq_ignore_ascii_case("$Recycle.Bin")
            && user.starts_with("S-1-")
            && is_plain)
            .then(|| Self {
                user,
                folder: &item[..item.len() - name.len() - 1],
                tail,
            })
    }

    /// The small file beside the item that tells where it came from.
    pub fn note(&self) -> PathBuf {
        PathBuf::from(format!(r"{}\$I{}", self.folder, self.tail))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: &str = r"C:\$Recycle.Bin\S-1-5-21-1\$RABC123.txt";

    fn address(item: &str) -> Address {
        Address {
            identity: Identity {
                volume: 0xabc,
                file: u128::MAX,
            },
            item: PathBuf::from(item),
            original: PathBuf::from("D:\\Đồ án\\a.txt"),
        }
    }

    #[test]
    fn survives_being_written_down() {
        let before = address(ITEM);
        assert_eq!(Address::decode(&before.encode().unwrap()), Some(before));
    }

    #[test]
    fn the_note_lies_beside_the_item() {
        let place = Place::of(ITEM).unwrap();
        assert_eq!(place.user, "S-1-5-21-1");
        assert_eq!(
            place.note(),
            PathBuf::from(r"C:\$Recycle.Bin\S-1-5-21-1\$IABC123.txt")
        );
    }

    #[test]
    fn nothing_outside_a_bin_has_an_address() {
        for item in [
            r"C:\Users\someone\$Rabc.txt",
            r"C:\$Recycle.Bin\S-1-5-21-1",
            r"C:\$Recycle.Bin\S-1-5-21-1\$R",
            r"C:\$Recycle.Bin\S-1-5-21-1\$IABC.txt",
            r"C:\$Recycle.Bin\S-1-5-21-1\$RABC\inside.txt",
            r"C:\$Recycle.Bin\..\$RABC.txt",
            r"C:\$Recycle.Bin\S-1-5-21-1\$R/../../x",
            r"C:\$Recycle.Bin\S-1-5-21-1\$RA.txt:stream",
            r"\\server\$Recycle.Bin\S-1-5-21-1\$RABC.txt",
            "",
        ] {
            let text = TrashRef(format!("1|2|{item}|C:\\a"));
            assert_eq!(Address::decode(&text), None, "{item}");
        }
        for text in ["", "1|2", "x|2|C:\\a|C:\\b", "a"] {
            assert_eq!(Address::decode(&TrashRef(text.into())), None, "{text}");
        }
        let extra = TrashRef(format!("1|2|{ITEM}|C:\\a|C:\\b"));
        assert_eq!(Address::decode(&extra), None);
    }
}
