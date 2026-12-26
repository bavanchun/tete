//! How much of one file we are willing to read.

use std::io::{self, Read, Seek, SeekFrom};

/// A preview and the tables that lead to it are far smaller than this.
pub(crate) const MAX_READ: u64 = 32 << 20;

/// Stops a damaged file from keeping its parser reading without end.
pub(crate) struct Budget<R> {
    inner: R,
    left: u64,
}

impl<R> Budget<R> {
    pub(crate) fn new(inner: R) -> Self {
        Self { inner, left: MAX_READ }
    }
}

impl<R: Read> Read for Budget<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 && !buffer.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let allowed = usize::try_from(self.left).map_or(buffer.len(), |n| n.min(buffer.len()));
        let read = self.inner.read(&mut buffer[..allowed])?;
        self.left -= read as u64;
        Ok(read)
    }
}

impl<R: Seek> Seek for Budget<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.inner.seek(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_stops_at_the_budget() {
        let mut reader = Budget::new(io::repeat(1));
        let mut bytes = Vec::new();
        let outcome = reader.read_to_end(&mut bytes);
        assert_eq!(bytes.len() as u64, MAX_READ);
        assert_eq!(outcome.unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}
