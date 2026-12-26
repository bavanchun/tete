//! Decoding the two kinds of picture that drawings carry.

use std::io::Cursor;

use image::codecs::bmp::BmpDecoder;
use image::codecs::png::PngDecoder;
use image::{DynamicImage, ImageDecoder, Limits};
use tete_core::Image;

use crate::ReadError;

/// Previews are thumbnails. Anything wider or taller comes from a damaged file.
const MAX_SIDE: u32 = 4096;

pub(crate) const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub(crate) fn png(bytes: &[u8]) -> Result<Image, ReadError> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(u64::from(MAX_SIDE) * u64::from(MAX_SIDE) * 4);
    pixels(PngDecoder::with_limits(Cursor::new(bytes), limits)?)
}

/// A BMP as Windows keeps it in memory: without the file header.
pub(crate) fn dib(bytes: &[u8]) -> Result<Image, ReadError> {
    pixels(BmpDecoder::new_without_file_header(Cursor::new(bytes))?)
}

fn pixels(decoder: impl ImageDecoder) -> Result<Image, ReadError> {
    let (width, height) = decoder.dimensions();
    let sides = 1..=MAX_SIDE;
    if !sides.contains(&width) || !sides.contains(&height) {
        return Err(ReadError::Damaged);
    }
    let rgba = DynamicImage::from_decoder(decoder)?.into_rgba8().into_raw();
    Ok(Image { width, height, rgba })
}
