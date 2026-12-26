//! Opening a drawing and handing it to the reader for its kind.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use tete_core::{DrawingKind, Image};

use crate::{ReadError, dwg, rvt};

/// The preview that Revit or AutoCAD stored inside the file.
///
/// `Ok(None)` means the file was read and holds no picture we can show.
pub fn preview(path: &Path, kind: DrawingKind) -> Result<Option<Image>, ReadError> {
    let file = File::open(path)?;
    match kind {
        DrawingKind::Revit => rvt::preview(file),
        DrawingKind::AutoCad => dwg::preview(&mut BufReader::new(file)),
    }
}

/// `None` whenever the file does not tell, or cannot be read.
pub(crate) fn release(path: &Path, kind: DrawingKind) -> Option<u16> {
    let mut file = File::open(path).ok()?;
    let release = match kind {
        DrawingKind::Revit => rvt::release(file),
        DrawingKind::AutoCad => dwg::release(&mut file),
    };
    release.ok().flatten()
}
