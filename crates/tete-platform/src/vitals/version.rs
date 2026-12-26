//! What a program file says about itself.

/// The text of a version resource. A field the maker left empty is `None`.
#[derive(Debug, Clone, Default)]
pub struct VersionInfo {
    pub description: Option<String>,
    pub product: Option<String>,
    pub company: Option<String>,
}

#[cfg(windows)]
pub use resource::read;

/// UTF-16 text as Windows stores it in bytes, up to the first terminator.
#[cfg(windows)]
pub fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

/// Only Windows keeps names inside program files.
#[cfg(not(windows))]
pub fn read(_path: &std::path::Path) -> Option<VersionInfo> {
    None
}

#[cfg(windows)]
mod resource {
    use std::ffi::c_void;
    use std::path::Path;

    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows::core::HSTRING;

    use super::{VersionInfo, utf16};

    /// Language and code page pairs to try when the file does not list its own.
    const COMMON_TRANSLATIONS: [(u16, u16); 3] =
        [(0x0409, 0x04B0), (0x0409, 0x04E4), (0x0000, 0x04B0)];

    /// `path` must be absolute, or another file of the same name may answer.
    pub fn read(path: &Path) -> Option<VersionInfo> {
        let block = load(path)?;
        translations(&block)
            .into_iter()
            .chain(COMMON_TRANSLATIONS)
            .find_map(|translation| {
                let info = VersionInfo {
                    description: text(&block, translation, "FileDescription"),
                    product: text(&block, translation, "ProductName"),
                    company: text(&block, translation, "CompanyName"),
                };
                (info.description.is_some() || info.product.is_some() || info.company.is_some())
                    .then_some(info)
            })
    }

    fn load(path: &Path) -> Option<Vec<u8>> {
        let path = HSTRING::from(path);
        // SAFETY: the path is a terminated string that outlives the call.
        let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        // SAFETY: the buffer is `size` bytes long, as the call is told.
        unsafe { GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()) }.ok()?;
        Some(block)
    }

    /// The value behind `key`: where it starts inside `block`, and its length
    /// as the system counts it (bytes, or characters for text).
    fn query(block: &[u8], key: &str) -> Option<(usize, usize)> {
        let key = HSTRING::from(key);
        let mut value: *mut c_void = std::ptr::null_mut();
        let mut length = 0u32;
        // SAFETY: `block` was filled by `GetFileVersionInfoW`, and the two
        // out pointers are valid for the duration of the call.
        let found =
            unsafe { VerQueryValueW(block.as_ptr().cast(), &key, &mut value, &mut length) };
        let offset = (value as usize).checked_sub(block.as_ptr() as usize)?;
        (found.as_bool() && offset < block.len()).then_some((offset, length as usize))
    }

    fn translations(block: &[u8]) -> Vec<(u16, u16)> {
        let Some((offset, bytes)) = query(block, r"\VarFileInfo\Translation") else {
            return Vec::new();
        };
        let Some(table) = block.get(offset..offset + bytes) else {
            return Vec::new();
        };
        table
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[a, b, c, d]| (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d])))
            .collect()
    }

    fn text(block: &[u8], (language, page): (u16, u16), field: &str) -> Option<String> {
        let key = format!(r"\StringFileInfo\{language:04x}{page:04x}\{field}");
        let (offset, characters) = query(block, &key)?;
        let end = block.len().min(offset + characters * 2);
        let text = utf16(&block[offset..end]).trim().to_owned();
        (!text.is_empty()).then_some(text)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_system_program_says_who_made_it() {
            let system = std::env::var_os("SystemRoot").map(std::path::PathBuf::from);
            let kernel = system.map(|root| root.join("System32").join("kernel32.dll"));
            let info = kernel.and_then(|path| read(&path));
            let company = info.and_then(|info| info.company);
            assert!(company.is_some_and(|name| name.contains("Microsoft")));
        }

        #[test]
        fn a_missing_file_says_nothing() {
            assert!(read(Path::new(r"C:\no\such\program.exe")).is_none());
        }
    }
}
