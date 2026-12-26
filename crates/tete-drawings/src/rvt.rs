//! Revit models: compound files with one stream that describes the model and
//! one that holds its preview.

use std::io::{Read, Seek, SeekFrom};

use cfb::CompoundFile;
use tete_core::Image;

use crate::budget::{Budget, MAX_READ};
use crate::{ReadError, picture};

pub(crate) const INFO: &str = "BasicFileInfo";
pub(crate) const PREVIEW: &str = "RevitPreview4.0";

/// Larger than any real model. The parser keeps a table that grows with the
/// size of the file, so the size needs a limit too.
const MAX_MODEL: u64 = 4 << 30;
/// The year follows its label closely.
const YEAR_WITHIN: usize = 32;

/// The release that saved the model.
pub(crate) fn release(file: impl Read + Seek) -> Result<Option<u16>, ReadError> {
    Ok(stream(file, INFO)?.and_then(|info| year_in(&info)))
}

pub(crate) fn preview(file: impl Read + Seek) -> Result<Option<Image>, ReadError> {
    let Some(bytes) = stream(file, PREVIEW)? else {
        return Ok(None);
    };
    // A short header of Revit's own comes before the picture.
    let start =
        bytes.windows(picture::PNG_SIGNATURE.len()).position(|window| window == picture::PNG_SIGNATURE);
    start.map(|at| picture::png(&bytes[at..])).transpose()
}

/// Reads one stream of the compound file, or `None` if it has no such stream.
fn stream(mut file: impl Read + Seek, name: &str) -> Result<Option<Vec<u8>>, ReadError> {
    if file.seek(SeekFrom::End(0))? > MAX_MODEL {
        return Err(ReadError::Damaged);
    }
    let mut compound = CompoundFile::open(Budget::new(file))?;
    if !compound.is_stream(name) {
        return Ok(None);
    }
    let stream = compound.open_stream(name)?;
    let length = stream.len();
    if length > MAX_READ {
        return Err(ReadError::Damaged);
    }
    let mut bytes = Vec::new();
    stream.take(length).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// Newer models say `Format: 2027`, older ones `Autodesk Revit 2019 (Build:`.
fn year_in(info: &[u8]) -> Option<u16> {
    // The text is UTF-16 and begins wherever the binary fields before it end,
    // so it may sit on either an even or an odd byte.
    let texts: Vec<String> = (0..2).filter_map(|shift| info.get(shift..)).map(utf16).collect();
    ["Format: ", "Autodesk Revit "]
        .iter()
        .find_map(|label| texts.iter().find_map(|text| year_after(text, label)))
}

fn utf16(bytes: &[u8]) -> String {
    let (pairs, _) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
    String::from_utf16_lossy(&units)
}

fn year_after(text: &str, label: &str) -> Option<u16> {
    text.match_indices(label).find_map(|(at, _)| {
        let digits: String = text[at + label.len()..]
            .chars()
            // Looking no further keeps a hostile text from taking for ever.
            .take(YEAR_WITHIN)
            // Old releases name the discipline first: `Revit Structure 2013`.
            .skip_while(|&c| c.is_ascii_alphabetic() || c == ' ')
            .take_while(char::is_ascii_digit)
            .collect();
        let year = digits.parse().ok()?;
        (2000..2100).contains(&year).then_some(year)
    })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::fixtures;

    fn model(info: &str, preview: Option<&[u8]>) -> Cursor<Vec<u8>> {
        Cursor::new(fixtures::rvt(&fixtures::file_info(info), preview))
    }

    #[test]
    fn reads_the_release_of_newer_and_older_models() {
        for (info, year) in [
            ("Worksharing: Not enabled\r\nFormat: 2027\r\nBuild: 20260219_1515(x64)", Some(2027)),
            ("Revit Build: Autodesk Revit 2019 (Build: 20180216_1515(x64))", Some(2019)),
            ("Revit Build: Autodesk Revit Structure 2013 (Build: 1)", Some(2013)),
            ("Autodesk Revit\u{10}RevitApplication\r\nRevit Build: 20080126_1900", None),
        ] {
            assert_eq!(release(model(info, None)).unwrap(), year, "{info}");
        }
    }

    #[test]
    fn finds_the_release_on_either_byte_boundary() {
        for padding in [0, 1] {
            let mut info = vec![0; padding];
            info.extend("Format: 2024\r\n".encode_utf16().flat_map(u16::to_le_bytes));
            assert_eq!(year_in(&info), Some(2024), "padding {padding}");
        }
    }

    #[test]
    fn a_label_repeated_without_end_is_read_quickly() {
        let info = fixtures::file_info(&"Autodesk Revit ".repeat(100_000));
        assert_eq!(year_in(&info), None);
    }

    #[test]
    fn reads_the_picture_behind_its_header() {
        let mut stored = vec![0x62, 0x19, 0x22, 0x05, 9, 9, 9];
        stored.extend(fixtures::png(8, 6));
        let image = preview(model("Format: 2027", Some(&stored))).unwrap().unwrap();
        assert_eq!((image.width, image.height), (8, 6));
    }

    #[test]
    fn a_model_without_a_picture_has_no_preview() {
        assert!(preview(model("Format: 2027", None)).unwrap().is_none());
        let header_only = model("Format: 2027", Some(&[0x62, 0x19, 0x22, 0x05]));
        assert!(preview(header_only).unwrap().is_none());
    }

    #[test]
    fn a_picture_that_claims_to_be_gigantic_is_refused() {
        let stored = fixtures::png_claiming(100_000, 100_000);
        let outcome = preview(model("Format: 2027", Some(&stored)));
        assert!(matches!(outcome, Err(ReadError::Damaged)));
    }

    #[test]
    fn empty_renamed_and_truncated_files_are_damaged() {
        let whole = fixtures::rvt(&fixtures::file_info("Format: 2027"), None);
        for bytes in [&b""[..], b"not a compound file", &whole[..600]] {
            assert!(matches!(release(Cursor::new(bytes)), Err(ReadError::Damaged)));
            assert!(matches!(preview(Cursor::new(bytes)), Err(ReadError::Damaged)));
        }
    }
}
