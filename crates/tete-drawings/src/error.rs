use std::{error, fmt, io};

use image::ImageError;

/// Why a drawing could not be read.
#[derive(Debug)]
pub enum ReadError {
    /// The disk or the permissions got in the way.
    Io(io::Error),
    /// The file is cut short, garbled or not what its name says.
    Damaged,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(cause) => write!(f, "could not read the file: {cause}"),
            Self::Damaged => f.write_str("the file is damaged or not a drawing"),
        }
    }
}

impl error::Error for ReadError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Io(cause) => Some(cause),
            Self::Damaged => None,
        }
    }
}

impl From<io::Error> for ReadError {
    fn from(cause: io::Error) -> Self {
        use io::ErrorKind::{InvalidData, InvalidInput, UnexpectedEof};

        // These say something about the bytes, not about the disk.
        match cause.kind() {
            InvalidData | InvalidInput | UnexpectedEof => Self::Damaged,
            _ => Self::Io(cause),
        }
    }
}

impl From<ImageError> for ReadError {
    fn from(cause: ImageError) -> Self {
        match cause {
            ImageError::IoError(cause) => cause.into(),
            _ => Self::Damaged,
        }
    }
}
