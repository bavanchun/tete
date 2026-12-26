//! AutoCAD drawings: a version code at the very start, and further in a table
//! that points at the preview picture.

use std::io::{Read, Seek, SeekFrom};

use tete_core::Image;

use crate::budget::MAX_READ;
use crate::{ReadError, picture};

/// Where the header keeps the position of the preview table.
const SEEKER_AT: usize = 0x0D;
/// Marks the start of the preview table.
pub(crate) const SENTINEL: [u8; 16] =
    [0x1F, 0x25, 0x6D, 0x07, 0xD4, 0x36, 0x28, 0x28, 0x9D, 0x57, 0xCA, 0x3F, 0x9D, 0x44, 0x10, 0x2B];
/// The first format whose header has the preview position.
const FIRST_WITH_PREVIEW: &[u8] = b"AC1012";

pub(crate) const BMP: u8 = 2;
pub(crate) const PNG: u8 = 6;

/// One picture listed in the preview table.
struct Record {
    code: u8,
    start: u32,
    size: u32,
}

/// The file format, by the year of the AutoCAD that introduced it.
pub(crate) fn release(file: &mut impl Read) -> Result<Option<u16>, ReadError> {
    let code: [u8; 6] = take(file)?;
    ensure_drawing(&code)?;
    Ok(match &code {
        b"AC1006" => Some(1988),
        b"AC1009" => Some(1992),
        b"AC1012" => Some(1994),
        b"AC1014" => Some(1997),
        b"AC1015" => Some(2000),
        b"AC1018" => Some(2004),
        b"AC1021" => Some(2007),
        b"AC1024" => Some(2010),
        b"AC1027" => Some(2013),
        b"AC1032" => Some(2018),
        _ => None,
    })
}

pub(crate) fn preview(file: &mut (impl Read + Seek)) -> Result<Option<Image>, ReadError> {
    let header: [u8; SEEKER_AT + 4] = take(file)?;
    ensure_drawing(&header)?;
    if !header.starts_with(b"AC10") || &header[..6] < FIRST_WITH_PREVIEW {
        return Ok(None);
    }
    let [.., a, b, c, d] = header;
    let table = i32::from_le_bytes([a, b, c, d]);
    let Ok(table @ 1..) = u64::try_from(table) else {
        return Ok(None);
    };
    let Some(record) = best_record(file, table)? else {
        return Ok(None);
    };
    let bytes = contents(file, &record)?;
    let image = match record.code {
        PNG => picture::png(&bytes)?,
        _ => picture::dib(&bytes)?,
    };
    Ok(Some(image))
}

fn ensure_drawing(header: &[u8]) -> Result<(), ReadError> {
    if header.starts_with(b"AC") { Ok(()) } else { Err(ReadError::Damaged) }
}

/// PNG if there is one, else BMP. The other kinds (header data, WMF) are of no
/// use to us.
fn best_record(file: &mut (impl Read + Seek), table: u64) -> Result<Option<Record>, ReadError> {
    file.seek(SeekFrom::Start(table))?;
    if take::<16>(file)? != SENTINEL {
        return Err(ReadError::Damaged);
    }
    let [_, _, _, _, count] = take(file)?;
    let mut best: Option<Record> = None;
    for _ in 0..count {
        let [code, a, b, c, d, e, f, g, h] = take(file)?;
        let record =
            Record { code, start: u32::from_le_bytes([a, b, c, d]), size: u32::from_le_bytes([e, f, g, h]) };
        let wanted = record.code == PNG || (record.code == BMP && best.is_none());
        if wanted && record.size > 0 {
            best = Some(record);
        }
    }
    Ok(best)
}

fn contents(file: &mut (impl Read + Seek), record: &Record) -> Result<Vec<u8>, ReadError> {
    let size = u64::from(record.size);
    if size > MAX_READ {
        return Err(ReadError::Damaged);
    }
    file.seek(SeekFrom::Start(record.start.into()))?;
    let mut bytes = Vec::new();
    file.take(size).read_to_end(&mut bytes)?;
    if bytes.len() as u64 == size { Ok(bytes) } else { Err(ReadError::Damaged) }
}

fn take<const N: usize>(file: &mut impl Read) -> Result<[u8; N], ReadError> {
    let mut bytes = [0; N];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::fixtures;

    fn open(bytes: &[u8]) -> Result<Option<Image>, ReadError> {
        preview(&mut Cursor::new(bytes))
    }

    fn damaged(bytes: &[u8]) -> bool {
        matches!(open(bytes), Err(ReadError::Damaged))
    }

    #[test]
    fn the_version_code_gives_the_format_year() {
        for (code, year) in [
            ("AC1032", Some(2018)),
            ("AC1027", Some(2013)),
            ("AC1024", Some(2010)),
            ("AC1021", Some(2007)),
            ("AC1018", Some(2004)),
            ("AC1015", Some(2000)),
            ("AC1014", Some(1997)),
            ("AC1099", None),
        ] {
            assert_eq!(release(&mut code.as_bytes()).unwrap(), year, "{code}");
        }
    }

    #[test]
    fn reads_a_png_preview() {
        let file = fixtures::dwg("AC1032", &[(PNG, fixtures::png(8, 6))]);
        let image = open(&file).unwrap().unwrap();
        assert_eq!((image.width, image.height), (8, 6));
        assert_eq!(image.rgba.len(), 8 * 6 * 4);
    }

    #[test]
    fn reads_a_bmp_preview_without_file_header() {
        let file = fixtures::dwg("AC1021", &[(1, vec![0; 80]), (BMP, fixtures::dib(5, 3))]);
        let image = open(&file).unwrap().unwrap();
        assert_eq!((image.width, image.height), (5, 3));
        // The fixture draws one black pixel in the top left corner on white.
        assert_eq!(image.rgba[..4], [0, 0, 0, 255]);
        assert_eq!(image.rgba[4..8], [255, 255, 255, 255]);
    }

    #[test]
    fn prefers_png_over_bmp() {
        let records = [(BMP, fixtures::dib(5, 3)), (PNG, fixtures::png(8, 6))];
        let image = open(&fixtures::dwg("AC1032", &records)).unwrap().unwrap();
        assert_eq!(image.width, 8);
    }

    #[test]
    fn a_drawing_without_a_usable_picture_has_no_preview() {
        let only_header = fixtures::dwg("AC1024", &[(1, vec![0; 80])]);
        let only_wmf = fixtures::dwg("AC1024", &[(3, vec![0; 40])]);
        let too_old = fixtures::dwg("AC1009", &[(PNG, fixtures::png(8, 6))]);
        let mut no_table = fixtures::dwg("AC1032", &[]);
        no_table[SEEKER_AT..SEEKER_AT + 4].fill(0);
        for file in [only_header, only_wmf, too_old, no_table] {
            assert!(open(&file).unwrap().is_none());
        }
    }

    #[test]
    fn every_truncation_is_an_error() {
        let file = fixtures::dwg("AC1032", &[(PNG, fixtures::png(8, 6))]);
        // The last chunk of a PNG carries no pixels, so it may be missing.
        for length in 0..file.len() - 16 {
            assert!(open(&file[..length]).is_err(), "cut at {length}");
        }
    }

    #[test]
    fn offsets_and_lengths_past_the_end_are_errors() {
        let good = fixtures::dwg("AC1032", &[(PNG, fixtures::png(8, 6))]);
        let start = fixtures::FIRST_RECORD + 1;
        for (at, value) in [
            (SEEKER_AT, i32::MAX as u32),
            (start, u32::MAX),
            (start + 4, u32::MAX),
            (start + 4, MAX_READ as u32),
            (start + 4, 3),
        ] {
            let mut file = good.clone();
            file[at..at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(damaged(&file), "{value} written at {at}");
        }
    }

    #[test]
    fn a_wrong_sentinel_is_an_error() {
        let mut file = fixtures::dwg("AC1032", &[(PNG, fixtures::png(8, 6))]);
        file[fixtures::TABLE] ^= 0xFF;
        assert!(damaged(&file));
    }

    #[test]
    fn a_picture_that_claims_to_be_gigantic_is_refused() {
        for (width, height) in [(100_000, 100_000), (4097, 1), (1, u32::MAX)] {
            let png = fixtures::png_claiming(width, height);
            assert!(damaged(&fixtures::dwg("AC1032", &[(PNG, png)])));
        }
        for (width, height) in [(60_000, 60_000), (4097, 1), (1, i32::MIN), (-5, 5)] {
            let mut dib = fixtures::dib(5, 3);
            dib[4..8].copy_from_slice(&i32::to_le_bytes(width));
            dib[8..12].copy_from_slice(&i32::to_le_bytes(height));
            assert!(damaged(&fixtures::dwg("AC1021", &[(BMP, dib)])));
        }
    }

    #[test]
    fn empty_and_renamed_files_are_damaged() {
        for file in [&b""[..], b"Ghi chu do an, khong phai ban ve.\r\n"] {
            assert!(damaged(file));
            assert!(release(&mut Cursor::new(file)).is_err());
        }
    }
}
