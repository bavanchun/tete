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
    let top = Record::read(&info, 0)?;
    let version = text(&top, "ProductVersion")
        .filter(|version| version.starts_with(|c: char| c.is_ascii_digit()))
        .or_else(|| fixed_version(top.value))?;
    Product::new(text(&top, "ProductName")?, version)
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
        // How many there are stands right before the first of them.
        if u64::from(self.u32(directories - 4)?) <= RESOURCES {
            return None;
        }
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

/// One piece of a version resource: two lengths, a type, a key, a value, and
/// further records. Everything starts on a multiple of four bytes, counted
/// from the start of the resource.
struct Record<'a> {
    info: &'a [u8],
    key: String,
    value: &'a [u8],
    /// Where the records inside it begin.
    inside: usize,
    end: usize,
}

impl<'a> Record<'a> {
    const HEADER: usize = 6;

    fn read(info: &'a [u8], at: usize) -> Option<Self> {
        let number = |at: usize| Some(u16::from_le_bytes(*info.get(at..)?.first_chunk()?));
        let end = at.checked_add(number(at)?.into())?;
        let length = usize::from(number(at + 2)?);
        let is_text = number(at + 4)? == 1;
        let start = at + Self::HEADER;
        let units = units(info.get(start..end)?);
        let (key, _) = units.split_at(units.iter().position(|unit| *unit == 0)?);
        let key_end = start + (key.len() + 1) * 2;
        // Nothing but the key: there may be no filling after it either.
        let value_start = key_end.next_multiple_of(4).min(end);
        // The length of a text counts characters, though some tools count bytes.
        let value_end = value_start + if is_text { length * 2 } else { length };
        if !is_text && value_end > end {
            return None;
        }
        let value_end = value_end.min(end);
        Some(Self {
            info,
            key: String::from_utf16_lossy(key),
            value: info.get(value_start..value_end)?,
            inside: value_end.next_multiple_of(4),
            end,
        })
    }

    /// The records directly inside, up to the first one that is damaged.
    fn records(&self) -> impl Iterator<Item = Self> + use<'a> {
        let (info, end) = (self.info, self.end);
        let mut at = self.inside;
        std::iter::from_fn(move || {
            let record = (at < end).then(|| Self::read(info, at))?.filter(|record| record.end <= end)?;
            at = record.end.next_multiple_of(4);
            Some(record)
        })
    }
}

fn units(bytes: &[u8]) -> Vec<u16> {
    bytes.as_chunks().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect()
}

/// The text stored under `key`, in the first language that has one.
fn text(top: &Record, key: &str) -> Option<String> {
    top.records()
        .filter(|record| record.key == "StringFileInfo")
        .flat_map(|texts| texts.records())
        .flat_map(|language| language.records())
        .filter(|record| record.key == key)
        .find_map(|record| {
            let units: Vec<u16> = units(record.value).into_iter().take_while(|unit| *unit != 0).collect();
            (!units.is_empty()).then(|| String::from_utf16_lossy(&units))
        })
}

/// The version in numbers. All zeros mean that nobody filled it in.
fn fixed_version(fixed: &[u8]) -> Option<String> {
    let fields = fixed.strip_prefix(&FIXED_INFO)?.get(12..20)?;
    let [minor, major, revision, build] = *units(fields).as_slice() else { return None };
    (fields != [0; 8]).then(|| format!("{major}.{minor}.{build}.{revision}"))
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

    /// One record of a version resource: lengths, type, key, value and what
    /// belongs to it, each starting on a multiple of four.
    fn record(key: &str, value: &[u8], length: usize, is_text: bool, inside: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = vec![0; 6];
        bytes.extend(wide(key));
        for part in std::iter::once(value).chain(inside.iter().map(Vec::as_slice)) {
            bytes.resize(bytes.len().next_multiple_of(4), 0);
            bytes.extend(part);
        }
        let total = bytes.len() as u16;
        put(&mut bytes, 0, &total.to_le_bytes());
        put(&mut bytes, 2, &(length as u16).to_le_bytes());
        put(&mut bytes, 4, &u16::from(is_text).to_le_bytes());
        bytes
    }

    fn version_resource(fixed: [u16; 4], texts: &[(&str, &str)]) -> Vec<u8> {
        let texts: Vec<Vec<u8>> = texts
            .iter()
            .map(|(key, text)| match text.encode_utf16().count() {
                0 => record(key, &[], 0, true, &[]),
                length => record(key, &wide(text), length + 1, true, &[]),
            })
            .collect();
        let table = record("040904B0", &[], 0, true, &texts);
        let mut info = vec![0; 52];
        put(&mut info, 0, &FIXED_INFO);
        for (at, part) in [18, 16, 22, 20].into_iter().zip(fixed) {
            put(&mut info, at, &part.to_le_bytes());
        }
        let length = info.len();
        record("VS_VERSION_INFO", &info, length, false, &[record("StringFileInfo", &[], 0, true, &[table])])
    }

    /// The smallest program that carries a name and a version, padded to
    /// `size` bytes.
    pub fn program(name: &str, version: &str, size: usize) -> Vec<u8> {
        with_resource(&version_resource([0; 4], &[("ProductName", name), ("ProductVersion", version)]), size)
    }

    fn with_resource(info: &[u8], size: usize) -> Vec<u8> {
        const HEADER: usize = 0x80;
        const SECTION: usize = 0x200;
        const ADDRESS: u32 = 0x1000;

        let mut image = vec![0; size.max(0x1000)];
        put(&mut image, 0, b"MZ");
        put(&mut image, 0x3C, &(HEADER as u32).to_le_bytes());
        put(&mut image, HEADER, b"PE\0\0");
        put(&mut image, HEADER + 6, &1u16.to_le_bytes());
        put(&mut image, HEADER + 20, &0xF0u16.to_le_bytes());
        let options = HEADER + 24;
        put(&mut image, options, &0x20Bu16.to_le_bytes());
        put(&mut image, options + 108, &16u32.to_le_bytes());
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
        put(&mut image, SECTION + 0x100, info);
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

    fn read(fixed: [u16; 4], texts: &[(&str, &str)]) -> Option<(String, String)> {
        let file = with_resource(&version_resource(fixed, texts), 0);
        product(Cursor::new(file)).map(|product| (product.name, product.version))
    }

    #[test]
    fn an_empty_text_does_not_borrow_from_its_neighbour() {
        let after = ("ProductZ", "9.9");
        assert_eq!(read([1, 2, 3, 4], &[("ProductName", ""), ("ProductVersion", "2.5"), after]), None);
        let found = read([1, 2, 3, 4], &[("ProductName", "Trình vẽ"), ("ProductVersion", ""), after]);
        assert_eq!(found, Some(("Trình vẽ".into(), "1.2.3.4".into())));
        // Nobody filled in the numbers either.
        assert_eq!(read([0; 4], &[("ProductName", "Trình vẽ"), ("ProductVersion", ""), after]), None);
    }

    #[test]
    fn only_the_key_itself_counts() {
        let texts = [("Comments", "ProductName"), ("OldProductName", "Khác"), ("ProductName", "Trình vẽ")];
        let found = read([1, 2, 3, 4], &texts);
        assert_eq!(found, Some(("Trình vẽ".into(), "1.2.3.4".into())));
    }

    #[test]
    fn a_header_without_a_place_for_resources_has_none() {
        let mut file = program("Trình vẽ", "2.5.1", 0);
        put(&mut file, 0x80 + 24 + 108, &2u32.to_le_bytes());
        assert_eq!(product(Cursor::new(file)), None);
    }

    #[test]
    fn records_that_contradict_themselves_say_nothing() {
        let texts = [("ProductName", "Trình vẽ"), ("ProductVersion", "2.5")];
        let whole = version_resource([1, 2, 3, 4], &texts);
        for (at, value) in [(0, 0u16), (0, 5), (0, u16::MAX), (2, u16::MAX)] {
            let mut info = whole.clone();
            put(&mut info, at, &value.to_le_bytes());
            assert_eq!(product(Cursor::new(with_resource(&info, 0))), None, "{value} at {at}");
        }
    }
}
