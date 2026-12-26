//! The few registry calls that startup entries need. The only value ever
//! written is the one that records whether an entry is switched off.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, KEY_READ, KEY_SET_VALUE, REG_BINARY, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE,
    REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegEnumValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, Result};

pub struct Key(HKEY);

pub struct Value {
    pub kind: REG_VALUE_TYPE,
    pub data: Vec<u8>,
}

impl Value {
    pub fn text(&self) -> Option<String> {
        (self.kind == REG_SZ || self.kind == REG_EXPAND_SZ)
            .then(|| crate::vitals::version::utf16(&self.data))
    }

    pub fn binary(&self) -> Option<&[u8]> {
        (self.kind == REG_BINARY).then_some(self.data.as_slice())
    }
}

impl Key {
    /// `Ok(None)` when the key is certainly not there. `view` picks the 64 or
    /// 32 bit side of the registry, or neither.
    pub fn open(hive: HKEY, path: &str, view: REG_SAM_FLAGS) -> Result<Option<Self>> {
        let mut key = HKEY::default();
        // SAFETY: the hive is predefined, the path is terminated, and `key` is
        // a valid place for the answer.
        let code = unsafe {
            RegOpenKeyExW(
                hive,
                &HSTRING::from(path),
                None,
                KEY_READ | view,
                &mut key,
            )
        };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        code.ok()?;
        Ok(Some(Self(key)))
    }

    /// Opens a key for writing values, making it first if need be.
    pub fn create(hive: HKEY, path: &str) -> Result<Self> {
        let mut key = HKEY::default();
        // SAFETY: as in `open`.
        unsafe {
            RegCreateKeyExW(
                hive,
                &HSTRING::from(path),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_SET_VALUE,
                None,
                &mut key,
                None,
            )
        }
        .ok()?;
        Ok(Self(key))
    }

    pub fn value(&self, name: &str) -> Result<Option<Value>> {
        let name = HSTRING::from(name);
        let mut kind = REG_VALUE_TYPE::default();
        let mut data = vec![0u8; 512];
        loop {
            let mut size = data.len() as u32;
            // SAFETY: the key is open, the name is terminated, and `size` tells
            // the size of `data`.
            let code = unsafe {
                RegQueryValueExW(
                    self.0,
                    &name,
                    None,
                    Some(&mut kind),
                    Some(data.as_mut_ptr()),
                    Some(&mut size),
                )
            };
            match code {
                ERROR_FILE_NOT_FOUND => return Ok(None),
                // `size` now says how much room the value needs.
                ERROR_MORE_DATA => data.resize(size as usize, 0),
                code => {
                    code.ok()?;
                    data.truncate(size as usize);
                    return Ok(Some(Value { kind, data }));
                }
            }
        }
    }

    /// Every value with its name. Stops quietly at the first that cannot be read.
    pub fn values(&self) -> Vec<(String, Value)> {
        // The longest name that a value can have, and a terminator.
        let mut name = vec![0u16; 16_384];
        let mut values = Vec::new();
        for index in 0.. {
            let mut length = name.len() as u32;
            // SAFETY: the key is open, and `length` tells the size of `name`.
            let code = unsafe {
                RegEnumValueW(
                    self.0,
                    index,
                    Some(PWSTR(name.as_mut_ptr())),
                    &mut length,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if code != ERROR_SUCCESS {
                break;
            }
            let name = String::from_utf16_lossy(&name[..length as usize]);
            if let Ok(Some(value)) = self.value(&name) {
                values.push((name, value));
            }
        }
        values
    }

    pub fn set_binary(&self, name: &str, data: &[u8]) -> Result<()> {
        // SAFETY: the key was opened for writing and the name is terminated.
        unsafe { RegSetValueExW(self.0, &HSTRING::from(name), None, REG_BINARY, Some(data)) }.ok()
    }
}

/// What tests need to build and remove a key of their own.
#[cfg(test)]
impl Key {
    pub fn set_text(&self, name: &str, text: &str) -> Result<()> {
        let data: Vec<u8> = text
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        // SAFETY: the key was opened for writing and the name is terminated.
        unsafe { RegSetValueExW(self.0, &HSTRING::from(name), None, REG_SZ, Some(&data)) }.ok()
    }

    pub fn delete_tree(hive: HKEY, path: &str) -> Result<()> {
        // SAFETY: the hive is predefined and the path is terminated.
        unsafe {
            windows::Win32::System::Registry::RegDeleteTreeW(hive, &HSTRING::from(path))
        }
        .ok()
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by this module and is closed only here.
        // There is nothing useful to do if closing fails.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
