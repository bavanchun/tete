//! The property table of a Windows Installer package.
//!
//! A package is a compound file. Its tables are streams whose names are packed
//! two letters to a character, and whose cells are numbers into a shared pool
//! of texts.

use std::io::{Read, Seek};

use cfb::CompoundFile;

use super::Product;

const ALPHABET: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz._";
const PAIRS: u32 = 0x3800;
const SINGLES: u32 = 0x4800;
const TABLE_MARK: u32 = 0x4840;
/// Pools of real packages stay far below this.
const MOST_BYTES: u64 = 64 << 20;

pub fn product(file: impl Read + Seek) -> Option<Product> {
    let mut package = CompoundFile::open(file).ok()?;
    let pool = Pool::new(&stream(&mut package, "_StringPool")?, stream(&mut package, "_StringData")?)?;
    let table = stream(&mut package, "Property")?;

    // All keys come first, then all values.
    let (keys, values) = table.split_at(table.len() / 2);
    let value = |wanted: &str| {
        keys.chunks_exact(pool.width)
            .position(|key| pool.text(key).as_deref() == Some(wanted))
            .and_then(|row| pool.text(values.chunks_exact(pool.width).nth(row)?))
    };
    Product::new(value("ProductName")?, value("ProductVersion")?)
}

fn stream<F: Read + Seek>(package: &mut CompoundFile<F>, table: &str) -> Option<Vec<u8>> {
    let path = package
        .read_root_storage()
        .find(|entry| entry.is_stream() && table_name(entry.name()).as_deref() == Some(table))?
        .path()
        .to_owned();
    let mut bytes = Vec::new();
    let stream = package.open_stream(path).ok()?;
    (stream.len() <= MOST_BYTES).then_some(())?;
    stream.take(MOST_BYTES).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn table_name(packed: &str) -> Option<String> {
    let mut letters = packed.chars().map(u32::from);
    if letters.next() != Some(TABLE_MARK) {
        return None;
    }
    let letter = |index: u32| char::from(ALPHABET[(index & 0x3F) as usize]);
    let mut name = String::new();
    for code in letters {
        match code {
            PAIRS..SINGLES => {
                name.push(letter(code - PAIRS));
                name.push(letter((code - PAIRS) >> 6));
            }
            SINGLES..TABLE_MARK => name.push(letter(code - SINGLES)),
            _ => name.push(char::from_u32(code)?),
        }
    }
    Some(name)
}

struct Pool {
    data: Vec<u8>,
    /// Start and end of each text. The first one is a placeholder.
    spans: Vec<(usize, usize)>,
    /// Bytes per number in a table cell.
    width: usize,
}

impl Pool {
    fn new(index: &[u8], data: Vec<u8>) -> Option<Self> {
        const WIDE_NUMBERS: u16 = 0x8000;
        let mut pairs = index
            .as_chunks()
            .0
            .iter()
            .map(|&[a, b, c, d]| (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d])));
        let (_, flags) = pairs.next()?;
        let mut spans = vec![(0, 0)];
        let mut at = 0_usize;
        while let Some((length, uses)) = pairs.next() {
            let mut length = usize::from(length);
            if length == 0 && uses != 0 {
                // Too long for one entry: the next one holds the real length.
                let (low, high) = pairs.next()?;
                length = usize::from(high) << 16 | usize::from(low);
            }
            let end = at.checked_add(length)?;
            spans.push((at, end));
            at = end;
        }
        Some(Self { data, spans, width: if flags & WIDE_NUMBERS == 0 { 2 } else { 3 } })
    }

    /// Old packages use a local code page. Names in one are not read
    /// correctly, and then simply match no installed app.
    fn text(&self, cell: &[u8]) -> Option<String> {
        let number = cell.iter().rev().fold(0_usize, |number, byte| number << 8 | usize::from(*byte));
        let (start, end) = *self.spans.get(number)?;
        Some(String::from_utf8_lossy(self.data.get(start..end)?).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use super::*;

    fn pack(table: &str) -> String {
        let code = |c: char| ALPHABET.iter().position(|a| char::from(*a) == c).unwrap() as u32;
        let letters: Vec<u32> = table.chars().map(code).collect();
        std::iter::once(TABLE_MARK)
            .chain(letters.chunks(2).map(|pair| match pair {
                [low, high] => PAIRS + (high << 6) + low,
                _ => SINGLES + pair[0],
            }))
            .map(|c| char::from_u32(c).unwrap())
            .collect()
    }

    fn package(texts: &[&str], rows: &[(u16, u16)]) -> Cursor<Vec<u8>> {
        let mut index = vec![0xE9, 0xFD, 0, 0];
        for text in texts {
            index.extend((text.len() as u16).to_le_bytes());
            index.extend(1u16.to_le_bytes());
        }
        let keys = rows.iter().flat_map(|row| row.0.to_le_bytes());
        let values = rows.iter().flat_map(|row| row.1.to_le_bytes());
        let mut package = CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        for (name, bytes) in [
            ("_StringPool", index),
            ("_StringData", texts.concat().into_bytes()),
            ("Property", keys.chain(values).collect()),
        ] {
            let mut stream = package.create_stream(format!("/{}", pack(name))).unwrap();
            stream.write_all(&bytes).unwrap();
            stream.flush().unwrap();
        }
        package.into_inner()
    }

    #[test]
    fn name_and_version_are_read() {
        let texts = ["ProductName", "Trình vẽ", "ProductVersion", "2.5.1"];
        let product = product(package(&texts, &[(3, 4), (1, 2)])).unwrap();
        assert_eq!(product.name, "Trình vẽ");
        assert_eq!(product.version, "2.5.1");
    }

    #[test]
    fn a_package_without_a_version_says_nothing() {
        assert_eq!(product(package(&["ProductName", "Trình vẽ"], &[(1, 2), (9, 9)])), None);
        assert_eq!(product(Cursor::new(vec![0; 2048])), None);
    }
}
