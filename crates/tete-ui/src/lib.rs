//! Drawing, motion and key handling, independent of any terminal.

pub mod canvas;
pub mod color;
pub mod geometry;
pub mod keys;
pub mod motion;
pub mod raster;
pub mod text;

pub use canvas::{Canvas, Cell, Glyph, Patch, Pen, Placed};
pub use color::Rgb;
pub use geometry::Rect;
pub use keys::{Key, Shortcuts};
pub use motion::Motion;
pub use raster::Raster;
