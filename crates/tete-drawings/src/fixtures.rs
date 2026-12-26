//! Minimal drawings built in code, and temporary folders to put them in.

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use cfb::CompoundFile;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};

use crate::{dwg, rvt};

/// Where [`dwg`] puts the preview table.
pub(crate) const TABLE: usize = 0x80;
/// The first entry of the table: a code, a start and a size.
pub(crate) const FIRST_RECORD: usize = TABLE + 16 + 4 + 1;
const ENTRY: usize = 9;

/// A DWG with the given preview records.
pub(crate) fn dwg(code: &str, records: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut file = code.as_bytes().to_vec();
    file.resize(0x0D, 0);
    file.extend((TABLE as i32).to_le_bytes());
    file.resize(TABLE, 0);
    file.extend(dwg::SENTINEL);
    file.extend([0; 4]);
    file.push(records.len() as u8);
    let mut start = FIRST_RECORD + ENTRY * records.len();
    for (kind, bytes) in records {
        file.push(*kind);
        file.extend((start as u32).to_le_bytes());
        file.extend((bytes.len() as u32).to_le_bytes());
        start += bytes.len();
    }
    for (_, bytes) in records {
        file.extend(bytes);
    }
    file
}

/// A white PNG with one black pixel in the top left corner.
pub(crate) fn png(width: u32, height: u32) -> Vec<u8> {
    let mut pixels = vec![255; (width * height * 3) as usize];
    pixels[..3].fill(0);
    let mut file = Vec::new();
    PngEncoder::new(&mut file).write_image(&pixels, width, height, ExtendedColorType::Rgb8).unwrap();
    file
}

/// A valid PNG header that promises far more than the file holds.
pub(crate) fn png_claiming(width: u32, height: u32) -> Vec<u8> {
    let mut file = png(1, 1);
    file[16..20].copy_from_slice(&width.to_be_bytes());
    file[20..24].copy_from_slice(&height.to_be_bytes());
    let checksum = crc32(&file[12..29]);
    file[29..33].copy_from_slice(&checksum.to_be_bytes());
    file
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1)))
    })
}

/// The same picture as [`png`], as an eight-bit BMP without its file header.
pub(crate) fn dib(width: i32, height: i32) -> Vec<u8> {
    let row = (width as usize).next_multiple_of(4);
    let mut file = Vec::new();
    file.extend(40u32.to_le_bytes());
    file.extend(width.to_le_bytes());
    file.extend(height.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(8u16.to_le_bytes());
    file.resize(40, 0);
    // The palette: black first, then white.
    file.extend([0; 4]);
    file.extend([255, 255, 255, 0].repeat(255));
    let mut pixels = vec![1; row * height as usize];
    // Rows run from the bottom up.
    pixels[row * (height as usize - 1)] = 0;
    file.extend(pixels);
    file
}

/// The `BasicFileInfo` stream: some binary fields, then UTF-16 text.
pub(crate) fn file_info(text: &str) -> Vec<u8> {
    let mut info = vec![14, 0, 0, 0, 0];
    info.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    info
}

pub(crate) fn rvt(info: &[u8], preview: Option<&[u8]>) -> Vec<u8> {
    let mut compound = CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    let streams = [(rvt::INFO, Some(info)), (rvt::PREVIEW, preview)];
    for (name, bytes) in streams {
        if let Some(bytes) = bytes {
            let mut stream = compound.create_stream(name).unwrap();
            stream.write_all(bytes).unwrap();
            stream.flush().unwrap();
        }
    }
    compound.flush().unwrap();
    compound.into_inner().into_inner()
}

/// A new folder of the test's own, removed when the test ends.
pub(crate) struct Folder(PathBuf);

impl Folder {
    pub(crate) fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let path = std::env::temp_dir().join(format!(
            "tete-drawings-{}-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed),
            now.as_nanos()
        ));
        // Fails if it exists, so what is removed later was made here.
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    pub(crate) fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = name.split('/').fold(self.0.clone(), |path, part| path.join(part));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // A leftover folder in the temporary directory does no harm.
        let _ = fs::remove_dir_all(&self.0);
    }
}
