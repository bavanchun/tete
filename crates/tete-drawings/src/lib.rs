//! Revit and AutoCAD files: where they are, which release saved them and what
//! they look like.
//!
//! Every file is treated as hostile: reads are bounded, offsets are checked and
//! a damaged file is an error, never a crash. Nothing is ever written.

mod background;
mod budget;
mod dwg;
mod error;
mod finder;
mod lines;
mod picture;
mod read;
mod rvt;
mod scale;
mod search;

#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod hostile;

pub use error::ReadError;
pub use finder::{Root, find};
pub use lines::sketch;
pub use read::preview;
pub use scale::fit;
pub use search::{fold, matches};
