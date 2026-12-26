//! Revit and AutoCAD files.

use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawingKind {
    Revit,
    AutoCad,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawing {
    pub path: PathBuf,
    /// File name with its extension.
    pub name: String,
    pub kind: DrawingKind,
    /// The release that saved it, or for a DWG the file format: 2027, 2018.
    pub release: Option<u16>,
    pub bytes: u64,
    pub modified: SystemTime,
    /// The folder, shortened for people: `Downloads`, `D:\Đồ án`.
    pub folder: String,
    /// Shipped with Autodesk software rather than made by the user.
    pub sample: bool,
    /// Numbered copies that Revit left beside it.
    pub backups: u32,
}

/// An RGBA picture, rows from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A preview reduced to line work: how much ink there is at each point, from 0
/// for paper to 255 for the strongest line. The interface picks the colours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sketch {
    pub width: u32,
    pub height: u32,
    pub ink: Vec<u8>,
}
