//! The version resource of a Windows program.

use std::io::{Read, Seek, SeekFrom};

use super::Product;

const RESOURCES: u64 = 2;
const VERSION_RESOURCE: u32 = 16;
const SUBFOLDER: u32 = 0x8000_0000;
/// Real version resources are a few hundred bytes.
const MOST_BYTES: u32 = 64 * 1024;
const MOST_ENTRIES: u16 = 4_096;
const FIXED_INFO: [u8; 4] = 0xFEEF_04BD_u32.to_le_bytes();

pub fn product(file: impl Read + Seek) -> Option<Product> {
    let info = Image(file).version_info()?;
    let version = text(&info, "ProductVersion")
        .filter(|version| version.starts_with(|c: char| c.is_ascii_digit()))
        .or_else(|| fixed_version(&info))?;
    Product::new(text(&info, "ProductName")?, version)
}

struct Image<F>(F);

struct Section {
    address: u32,
    size: u32,
    offset: u32,
}

impl<F: Read + Seek> Image<F> {
    fn bytes<const N: usize>(&mut self, at: u64) -> Option<[u8; N]> {
        let mut buffer = [0; N];
        self.0.seek(SeekFrom::Start(at)).ok()?;
        self.0.read_exact(&mut buffer).ok()?;
        Some(buffer)
    }

    fn u16(&mut self, at: u64) -> Option<u16> {
        self.bytes(at).map(u16::from_le_bytes)
    }

    fn u32(&mut self, at: u64) -> Option<u32> {
        self.bytes(at).map(u32::from_le_bytes)
    }

    fn version_info(&mut self) -> Option<Vec<u8>> {
        if self.bytes::<2>(0)? != *b"MZ" {
            return None;
        }
        let header = u64::from(self.u32(0x3C)?);
        if self.bytes::<4>(header)? != *b"PE\0\0" {
            return None;
        }
        let section_count = u64::from(self.u16(header + 6)?);
        let options_size = u64::from(self.u16(header + 20)?);
        let options = header + 24;
        let directories = match self.u16(options)? {
            0x10B => options + 96,
            0x20B => options + 112,
            _ => return None,
        };
        let resources = self.u32(directories + RESOURCES * 8)?;
        let mut sections = Vec::new();
        for index in 0..section_count {
            let at = options + options_size + index * 40;
            sections.push(Section {
                address: self.u32(at + 12)?,
                size: self.u32(at + 16)?,
                offset: self.u32(at + 20)?,
            });
        }
        let locate = |address: u32| -> Option<u64> {
            sections.iter().find_map(|section| {
                let inside = address.checked_sub(section.address)?;
                (inside < section.size).then(|| u64::from(section.offset) + u64::from(inside))
            })
        };

        let root = locate(resources)?;
        let kind = self.entry(root, 0, Some(VERSION_RESOURCE))?;
        let name = self.entry(root, kind, None)?;
        let language = self.entry(root, name, None)?;
        let leaf = root + u64::from(language & !SUBFOLDER);
        let data = locate(self.u32(leaf)?)?;
        let size = self.u32(leaf + 4)?;
        if size > MOST_BYTES {
            return None;
        }
        let mut info = vec![0; size as usize];
        self.0.seek(SeekFrom::Start(data)).ok()?;
        self.0.read_exact(&mut info).ok()?;
        Some(info)
    }

    /// Where the entry called `id`, or the first one, of a resource folder
    /// leads to.
    fn entry(&mut self, root: u64, folder: u32, id: Option<u32>) -> Option<u32> {
        let at = root + u64::from(folder & !SUBFOLDER);
        let count = self.u16(at + 12)?.checked_add(self.u16(at + 14)?)?;
        for index in 0..u64::from(count.min(MOST_ENTRIES)) {
            let entry = at + 16 + index * 8;
            if id.is_none_or(|id| self.u32(entry) == Some(id)) {
                return self.u32(entry + 4);
            }
        }
        None
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

/// The text stored under `key`. Keys and texts are UTF-16 and end with a zero;
/// zeros fill the space between them.
fn text(info: &[u8], key: &str) -> Option<String> {
    let key: Vec<u8> = key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    let after = info.get(find(info, &key)? + key.len()..)?;
    let units: Vec<u16> = after
        .as_chunks()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .skip_while(|unit| *unit == 0)
        .take_while(|unit| *unit != 0)
        .collect();
    (!units.is_empty()).then(|| String::from_utf16_lossy(&units))
}

fn fixed_version(info: &[u8]) -> Option<String> {
    let fields = info.get(find(info, &FIXED_INFO)? + 16..)?;
    let part = |at: usize| Some(u16::from_le_bytes([*fields.get(at)?, *fields.get(at + 1)?]));
    Some(format!("{}.{}.{}.{}", part(2)?, part(0)?, part(6)?, part(4)?))
}

#[cfg(test)]
pub mod tests {
    use std::io::Cursor;

    use super::*;

    fn wide(text: &str) -> Vec<u8> {
        text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }

    fn put(image: &mut [u8], at: usize, bytes: &[u8]) {
        image[at..at + bytes.len()].copy_from_slice(bytes);
    }

    /// The smallest program that carries a name and a version, padded to
    /// `size` bytes.
    pub fn program(name: &str, version: &str, size: usize) -> Vec<u8> {
        const HEADER: usize = 0x80;
        const SECTION: usize = 0x200;
        const ADDRESS: u32 = 0x1000;

        let mut info = vec![0; 6];
        info.extend(wide("VS_VERSION_INFO"));
        info.extend([0; 2]);
        info.extend(FIXED_INFO);
        info.extend([0; 48]);
        info.extend(wide("ProductName"));
        info.extend([0; 2]);
        info.extend(wide(name));
        info.extend([0; 6]);
        info.extend(wide("ProductVersion"));
        info.extend(wide(version));

        let mut image = vec![0; size.max(0x1000)];
        put(&mut image, 0, b"MZ");
        put(&mut image, 0x3C, &(HEADER as u32).to_le_bytes());
        put(&mut image, HEADER, b"PE\0\0");
        put(&mut image, HEADER + 6, &1u16.to_le_bytes());
        put(&mut image, HEADER + 20, &0xF0u16.to_le_bytes());
        let options = HEADER + 24;
        put(&mut image, options, &0x20Bu16.to_le_bytes());
        put(&mut image, options + 112 + 16, &ADDRESS.to_le_bytes());
        let table = options + 0xF0;
        put(&mut image, table + 12, &ADDRESS.to_le_bytes());
        put(&mut image, table + 16, &0xE00u32.to_le_bytes());
        put(&mut image, table + 20, &(SECTION as u32).to_le_bytes());

        for (level, id) in [VERSION_RESOURCE, 1, 1033].into_iter().enumerate() {
            let folder = SECTION + level * 24;
            let next = ((level as u32 + 1) * 24) | if level < 2 { SUBFOLDER } else { 0 };
            put(&mut image, folder + 14, &1u16.to_le_bytes());
            put(&mut image, folder + 16, &id.to_le_bytes());
            put(&mut image, folder + 20, &next.to_le_bytes());
        }
        put(&mut image, SECTION + 72, &(ADDRESS + 0x100).to_le_bytes());
        put(&mut image, SECTION + 76, &(info.len() as u32).to_le_bytes());
        put(&mut image, SECTION + 0x100, &info);
        image
    }

    #[test]
    fn name_and_version_are_read() {
        let file = Cursor::new(program("Trình vẽ", "2.5.1", 0));
        let product = product(file).unwrap();
        assert_eq!(product.name, "Trình vẽ");
        assert_eq!(product.version, "2.5.1");
    }

    #[test]
    fn broken_programs_say_nothing() {
        let whole = program("Trình vẽ", "2.5.1", 0);
        for cut in [0, 1, 0x40, 0x90, 0x210, 0x300] {
            assert_eq!(product(Cursor::new(&whole[..cut])), None, "cut at {cut}");
        }
        assert_eq!(product(Cursor::new(vec![0xFF; 4096])), None);
    }
}
