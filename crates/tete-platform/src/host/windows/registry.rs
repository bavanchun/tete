//! Reading the registry. There is deliberately no way to write to it here.

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};

use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS,
    WIN32_ERROR,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, REG_EXPAND_SZ, REG_MULTI_SZ, REG_SZ,
    REG_VALUE_TYPE, RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW,
};
use windows::core::{PCWSTR, PWSTR};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hive {
    Machine,
    User,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    Text(OsString),
    List(Vec<OsString>),
    Number(u32),
    /// A type that nobody here needs.
    Other,
}

impl Value {
    pub fn text(self) -> Option<OsString> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// An open key. In every method `Ok(None)` means "certainly not there", and an
/// error means "could not find out".
pub(crate) struct Key(HKEY);

impl Key {
    pub fn open(hive: Hive, path: &str) -> io::Result<Option<Self>> {
        let root = match hive {
            Hive::Machine => HKEY_LOCAL_MACHINE,
            Hive::User => HKEY_CURRENT_USER,
        };
        open(root, OsStr::new(path))
    }

    pub fn child(&self, name: impl AsRef<OsStr>) -> io::Result<Option<Self>> {
        open(self.0, name.as_ref())
    }

    /// Names of the keys directly below this one.
    pub fn children(&self) -> io::Result<Vec<OsString>> {
        // The longest name that a key can have, and a terminator.
        const LONGEST: usize = 256;
        let mut names = Vec::new();
        loop {
            let mut buffer = [0u16; LONGEST];
            let mut length = LONGEST as u32;
            // SAFETY: the key is open, and `length` tells the size of `buffer`.
            let result = unsafe {
                RegEnumKeyExW(
                    self.0,
                    names.len() as u32,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &raw mut length,
                    None,
                    None,
                    None,
                    None,
                )
            };
            match result {
                ERROR_SUCCESS => names.push(OsString::from_wide(&buffer[..length as usize])),
                ERROR_NO_MORE_ITEMS => return Ok(names),
                other => return Err(failure(other)),
            }
        }
    }

    pub fn value(&self, name: impl AsRef<OsStr>) -> io::Result<Option<Value>> {
        let name = wide(name.as_ref());
        let mut kind = REG_VALUE_TYPE::default();
        let mut data = vec![0u8; 512];
        loop {
            let mut size = data.len() as u32;
            // SAFETY: the key is open, the name is null-terminated, and `size`
            // tells the size of `data`.
            let result = unsafe {
                RegQueryValueExW(
                    self.0,
                    PCWSTR(name.as_ptr()),
                    None,
                    Some(&raw mut kind),
                    Some(data.as_mut_ptr()),
                    Some(&raw mut size),
                )
            };
            match result {
                ERROR_SUCCESS => {
                    data.truncate(size as usize);
                    return Ok(Some(decode(kind, &data)));
                }
                // Another program may make it longer between two calls.
                ERROR_MORE_DATA => data.resize((size as usize).max(data.len() * 2), 0),
                ERROR_FILE_NOT_FOUND => return Ok(None),
                other => return Err(failure(other)),
            }
        }
    }

    /// The text of a value, or `None` if it is absent or not text.
    pub fn text(&self, name: impl AsRef<OsStr>) -> io::Result<Option<OsString>> {
        Ok(self.value(name)?.and_then(Value::text))
    }

    pub fn number(&self, name: impl AsRef<OsStr>) -> io::Result<Option<u32>> {
        Ok(match self.value(name)? {
            Some(Value::Number(number)) => Some(number),
            _ => None,
        })
    }

    /// Every value of this key.
    pub fn values(&self) -> io::Result<Vec<Value>> {
        // The longest name that a value can have, and a terminator.
        const LONGEST: usize = 16_384;
        let mut buffer = vec![0u16; LONGEST];
        let mut values = Vec::new();
        for index in 0.. {
            let mut length = LONGEST as u32;
            // SAFETY: the key is open, and `length` tells the size of `buffer`.
            let result = unsafe {
                RegEnumValueW(
                    self.0,
                    index,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &raw mut length,
                    None,
                    None,
                    None,
                    None,
                )
            };
            match result {
                ERROR_SUCCESS => {
                    let name = OsString::from_wide(&buffer[..length as usize]);
                    values.extend(self.value(name)?);
                }
                ERROR_NO_MORE_ITEMS => break,
                other => return Err(failure(other)),
            }
        }
        Ok(values)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `open` and is closed only here. There
        // is nothing useful to do if closing fails.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn open(parent: HKEY, path: &OsStr) -> io::Result<Option<Key>> {
    let path = wide(path);
    let mut key = HKEY::default();
    // SAFETY: the parent is open or predefined, the path is null-terminated,
    // and `key` is a valid place for the answer.
    let result = unsafe { RegOpenKeyExW(parent, PCWSTR(path.as_ptr()), None, KEY_READ, &raw mut key) };
    match result {
        ERROR_SUCCESS => Ok(Some(Key(key))),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        other => Err(failure(other)),
    }
}

fn failure(code: WIN32_ERROR) -> io::Error {
    io::Error::from_raw_os_error(code.0 as i32)
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn decode(kind: REG_VALUE_TYPE, data: &[u8]) -> Value {
    match kind {
        REG_SZ => Value::Text(first_text(data)),
        REG_EXPAND_SZ => {
            let raw = first_text(data);
            let text = raw
                .to_str()
                .map(|text| {
                    OsString::from(crate::host::commands::expand(text, |name| std::env::var(name).ok()))
                })
                .unwrap_or(raw);
            Value::Text(text)
        }
        // Empty entries are kept. Pending renames give them a meaning.
        REG_MULTI_SZ => {
            let units = units(data);
            let mut list: Vec<_> = units.split(|unit| *unit == 0).map(OsString::from_wide).collect();
            // One terminator belongs to the last entry, one to the list.
            for _ in 0..2 {
                if list.last().is_some_and(|last| last.is_empty()) {
                    list.pop();
                }
            }
            Value::List(list)
        }
        REG_DWORD => {
            data.first_chunk::<4>().map_or(Value::Other, |bytes| Value::Number(u32::from_le_bytes(*bytes)))
        }
        _ => Value::Other,
    }
}

fn first_text(data: &[u8]) -> OsString {
    units(data).split(|unit| *unit == 0).next().map(OsString::from_wide).unwrap_or_default()
}

fn units(data: &[u8]) -> Vec<u16> {
    data.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn text_stops_at_its_end() {
        let made = decode(REG_SZ, &bytes("a b\0rest"));
        assert_eq!(made, Value::Text("a b".into()));
        assert_eq!(decode(REG_SZ, &[]), Value::Text(OsString::new()));
        assert_eq!(decode(REG_DWORD, &[1, 0]), Value::Other);
    }

    #[test]
    fn lists_keep_empty_entries() {
        // A rename, then a deletion.
        let made = decode(REG_MULTI_SZ, &bytes("a\0b\0c\0\0\0"));
        let want = ["a", "b", "c", ""].map(OsString::from).to_vec();
        assert_eq!(made, Value::List(want));
        let made = decode(REG_MULTI_SZ, &bytes("a\0b\0\0"));
        assert_eq!(made, Value::List(["a", "b"].map(OsString::from).to_vec()));
    }

    #[test]
    fn absent_is_not_an_error() {
        let key = Key::open(Hive::User, r"Software\Tete test, does not exist");
        assert!(key.is_ok_and(|key| key.is_none()));
        let software = Key::open(Hive::User, "Software").unwrap().unwrap();
        assert!(!software.children().unwrap().is_empty());
        assert_eq!(software.value("Tete test, does not exist").unwrap(), None);
    }

    #[test]
    fn expand_sz_resolves_environment_variables() {
        let made = decode(REG_EXPAND_SZ, &bytes(r"%SystemRoot%\Test"));
        let Value::Text(text) = made else { panic!("{made:?}") };
        let text = text.to_string_lossy();
        assert!(!text.contains("%SystemRoot%"), "{text}");
        assert!(text.ends_with(r"\Test"), "{text}");
    }
}
