//! Pictures inside the terminal.
//!
//! Sixel is an old format of text: each character paints a column of six
//! pixels in one colour, `$` returns to the start of the band and `-` moves to
//! the next one.

use std::io::Write as _;

use tete_ui::Rgb;

/// Pixels of one text cell, as the terminal counts them for pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellSize {
    pub width: u32,
    pub height: u32,
}

const BAND: u32 = 6;
/// The palette size that terminals agree on.
const COLORS: usize = 256;

/// Reuses its buffers from picture to picture.
#[derive(Debug, Default)]
pub struct Encoder {
    palette: Vec<[u8; 3]>,
    indexed: Vec<u8>,
    bits: Vec<u8>,
    used: Vec<u8>,
}

/// Colour channels in sixel are percentages.
fn percent(color: Rgb) -> [u8; 3] {
    [color.0, color.1, color.2].map(|c| ((u32::from(c) * 100 + 127) / 255) as u8)
}

impl Encoder {
    /// Writes a picture made of `cols` × `rows` equal blocks that fills
    /// `width` × `height` pixels. The cursor has to be at its top left cell.
    pub fn write(
        &mut self,
        out: &mut Vec<u8>,
        (width, height): (u32, u32),
        (cols, rows): (u32, u32),
        color: impl Fn(u32, u32) -> Rgb,
    ) {
        if width == 0 || height == 0 || cols == 0 || rows == 0 {
            return;
        }
        self.index((cols, rows), color);
        // Writing to a Vec cannot fail.
        let _ = write!(out, "\x1bP0;1;0q\"1;1;{width};{height}");
        for (i, [r, g, b]) in self.palette.iter().enumerate() {
            let _ = write!(out, "#{i};2;{r};{g};{b}");
        }
        for top in (0..height).step_by(BAND as usize) {
            if top > 0 {
                out.push(b'-');
            }
            self.band(out, top, (width, height), (cols, rows));
        }
        out.extend_from_slice(b"\x1b\\");
    }

    fn index(&mut self, (cols, rows): (u32, u32), color: impl Fn(u32, u32) -> Rgb) {
        self.palette.clear();
        self.indexed.clear();
        for y in 0..rows {
            for x in 0..cols {
                let wanted = percent(color(x, y));
                // Neighbours usually share a colour, so look at the last one first.
                let last = self.indexed.last().copied().filter(|&i| self.palette[usize::from(i)] == wanted);
                let index = last.unwrap_or_else(|| self.slot(wanted));
                self.indexed.push(index);
            }
        }
    }

    fn slot(&mut self, wanted: [u8; 3]) -> u8 {
        if let Some(i) = self.palette.iter().position(|&c| c == wanted) {
            return i as u8;
        }
        if self.palette.len() < COLORS {
            self.palette.push(wanted);
            return (self.palette.len() - 1) as u8;
        }
        let distance = |c: &[u8; 3]| -> u32 {
            c.iter().zip(&wanted).map(|(a, b)| u32::from(a.abs_diff(*b)).pow(2)).sum()
        };
        (0..COLORS).min_by_key(|&i| distance(&self.palette[i])).unwrap_or(0) as u8
    }

    fn band(&mut self, out: &mut Vec<u8>, top: u32, (width, height): (u32, u32), (cols, rows): (u32, u32)) {
        let lines = BAND.min(height - top);
        // The rows of blocks that this band touches, and which pixels they own.
        let mut touched: [(u32, u8); BAND as usize] = [(0, 0); BAND as usize];
        let mut count = 0;
        for line in 0..lines {
            let row = (top + line) * rows / height;
            if count > 0 && touched[count - 1].0 == row {
                touched[count - 1].1 |= 1 << line;
            } else {
                touched[count] = (row, 1 << line);
                count += 1;
            }
        }
        let touched = &touched[..count];

        self.used.clear();
        self.used.resize(self.palette.len(), 0);
        for &(row, _) in touched {
            let start = (row * cols) as usize;
            for &i in &self.indexed[start..start + cols as usize] {
                self.used[usize::from(i)] = 1;
            }
        }
        let mut first = true;
        for color in 0..self.palette.len() {
            if self.used[color] == 0 {
                continue;
            }
            self.bits.clear();
            self.bits.resize(cols as usize, 0);
            for &(row, mask) in touched {
                let start = (row * cols) as usize;
                let line = &self.indexed[start..start + cols as usize];
                for (bits, &i) in self.bits.iter_mut().zip(line) {
                    *bits |= if usize::from(i) == color { mask } else { 0 };
                }
            }
            if !first {
                out.push(b'$');
            }
            first = false;
            let _ = write!(out, "#{color}");
            runs(out, &self.bits, width, cols);
        }
    }
}

/// Run-length encodes one colour of a band. Empty space at the end is left out.
fn runs(out: &mut Vec<u8>, bits: &[u8], width: u32, cols: u32) {
    let edge = |col: usize| col as u32 * width / cols;
    let end = bits.iter().rposition(|&b| b != 0).map_or(0, |last| last + 1);
    let mut from = 0;
    while from < end {
        let mut to = from + 1;
        while to < end && bits[to] == bits[from] {
            to += 1;
        }
        let (n, sixel) = (edge(to) - edge(from), b'?' + bits[from]);
        if n > 3 {
            let _ = write!(out, "!{n}");
            out.push(sixel);
        } else {
            out.extend(std::iter::repeat_n(sixel, n as usize));
        }
        from = to;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// A small decoder, so that tests can check pixels instead of bytes.
    fn decode(data: &[u8]) -> (u32, u32, HashMap<(u32, u32), [u8; 3]>) {
        let text = std::str::from_utf8(data).unwrap();
        let body = text.strip_prefix("\x1bP0;1;0q\"1;1;").unwrap().strip_suffix("\x1b\\").unwrap();
        let mut chars = body.chars().peekable();
        let number = |chars: &mut std::iter::Peekable<std::str::Chars<'_>>| {
            let mut n = 0;
            while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
                n = n * 10 + d;
                chars.next();
            }
            n
        };
        let width = number(&mut chars);
        chars.next();
        let height = number(&mut chars);
        let (mut palette, mut pixels) = (HashMap::new(), HashMap::new());
        let (mut x, mut y, mut color, mut repeat) = (0, 0, 0, 1);
        while let Some(c) = chars.next() {
            match c {
                '#' => {
                    color = number(&mut chars);
                    if chars.peek() == Some(&';') {
                        let mut parts = [0u8; 4];
                        for part in &mut parts {
                            chars.next();
                            *part = number(&mut chars) as u8;
                        }
                        palette.insert(color, [parts[1], parts[2], parts[3]]);
                    }
                }
                '!' => repeat = number(&mut chars),
                '$' => x = 0,
                '-' => (x, y) = (0, y + BAND),
                _ => {
                    let bits = c as u32 - 63;
                    for _ in 0..repeat {
                        for line in (0..BAND).filter(|line| bits >> line & 1 == 1) {
                            assert!(pixels.insert((x, y + line), palette[&color]).is_none());
                        }
                        x += 1;
                    }
                    repeat = 1;
                }
            }
        }
        (width, height, pixels)
    }

    fn check(size: (u32, u32), blocks: (u32, u32), color: impl Fn(u32, u32) -> Rgb) {
        let mut out = Vec::new();
        Encoder::default().write(&mut out, size, blocks, &color);
        let (width, height, pixels) = decode(&out);
        assert_eq!((width, height), size);
        assert_eq!(pixels.len() as u32, width * height, "every pixel is painted once");
        for ((x, y), got) in pixels {
            // The column whose left edge is the last one at or before x.
            let col = (0..blocks.0).rev().find(|c| c * width / blocks.0 <= x).unwrap();
            assert_eq!(got, percent(color(col, y * blocks.1 / height)), "at {x},{y}");
        }
    }

    #[test]
    fn every_dot_lands_where_it_belongs() {
        let color =
            |x: u32, y: u32| Rgb((x * 37 % 256) as u8, (y * 91 % 256) as u8, ((x + y) * 13 % 256) as u8);
        check((40, 20), (8, 4), color);
        check((27, 19), (6, 4), color);
        check((100, 60), (100, 60), |x, y| Rgb((x / 10 * 25) as u8, 0, (y / 10 * 40) as u8));
    }

    #[test]
    fn too_many_colours_fall_back_to_the_nearest() {
        let mut out = Vec::new();
        Encoder::default().write(&mut out, (200, 24), (200, 24), |x, y| Rgb(x as u8, (y * 10) as u8, 90));
        let (_, _, pixels) = decode(&out);
        assert_eq!(pixels.len(), 200 * 24);
    }

    #[test]
    fn nothing_to_show_writes_nothing() {
        let mut out = Vec::new();
        Encoder::default().write(&mut out, (0, 20), (0, 4), |_, _| Rgb::default());
        assert!(out.is_empty());
    }
}
