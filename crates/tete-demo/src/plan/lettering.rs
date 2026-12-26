//! Figures and letters made of straight strokes, the way a plotter writes them.

use super::raster::{Paint, Point, Raster};

/// Which way a line of text reads.
#[derive(Debug, Clone, Copy)]
pub enum Reading {
    Across,
    Upwards,
}

/// Writes `text` centred on a point, with characters `height` units high.
pub fn write(pen: &mut Raster, text: &str, centre: Point, height: f32, reading: Reading, paint: Paint) {
    let unit = height / 6.0;
    let advance = 5.6 * unit;
    let length = advance * text.chars().count() as f32 - 1.6 * unit;
    let weight = pen.weight(height * 0.14);
    for (n, character) in text.chars().enumerate() {
        let left = n as f32 * advance - length / 2.0;
        let place = |(x, y): (u8, u8)| {
            let (dx, dy) = (left + f32::from(x) * unit, f32::from(y) * unit - height / 2.0);
            match reading {
                Reading::Across => (centre.0 + dx, centre.1 + dy),
                Reading::Upwards => (centre.0 + dy, centre.1 - dx),
            }
        };
        for stroke in strokes(character) {
            for pair in stroke.windows(2) {
                pen.line(place(pair[0]), place(pair[1]), weight, weight / 2.0, paint);
            }
        }
    }
}

/// A character as strokes on a grid 4 wide and 6 high. Only those that the
/// plans use.
fn strokes(character: char) -> &'static [&'static [(u8, u8)]] {
    match character {
        '0' => &[&[(1, 0), (3, 0), (4, 1), (4, 5), (3, 6), (1, 6), (0, 5), (0, 1), (1, 0)]],
        '1' => &[&[(1, 1), (2, 0), (2, 6)], &[(1, 6), (3, 6)]],
        '2' => &[&[(0, 1), (1, 0), (3, 0), (4, 1), (4, 2), (0, 6), (4, 6)]],
        '3' => &[&[(0, 0), (4, 0), (2, 2), (3, 2), (4, 3), (4, 5), (3, 6), (1, 6), (0, 5)]],
        '4' => &[&[(3, 6), (3, 0), (0, 4), (4, 4)]],
        '5' => &[&[(4, 0), (0, 0), (0, 3), (3, 3), (4, 4), (4, 5), (3, 6), (0, 6)]],
        '6' => &[&[(3, 0), (1, 0), (0, 2), (0, 5), (1, 6), (3, 6), (4, 5), (4, 4), (3, 3), (0, 3)]],
        '7' => &[&[(0, 0), (4, 0), (1, 6)]],
        '8' => &[
            &[(1, 0), (3, 0), (4, 1), (4, 2), (3, 3), (1, 3), (0, 2), (0, 1), (1, 0)],
            &[(1, 3), (0, 4), (0, 5), (1, 6), (3, 6), (4, 5), (4, 4), (3, 3)],
        ],
        '9' => &[&[(4, 3), (1, 3), (0, 2), (0, 1), (1, 0), (3, 0), (4, 1), (4, 4), (3, 6), (1, 6)]],
        'A' => &[&[(0, 6), (2, 0), (4, 6)], &[(1, 4), (3, 4)]],
        'B' => &[
            &[(0, 0), (3, 0), (4, 1), (4, 2), (3, 3), (0, 3)],
            &[(3, 3), (4, 4), (4, 5), (3, 6), (0, 6), (0, 0)],
        ],
        'C' => &[&[(4, 1), (3, 0), (1, 0), (0, 1), (0, 5), (1, 6), (3, 6), (4, 5)]],
        'D' => &[&[(0, 0), (2, 0), (4, 2), (4, 4), (2, 6), (0, 6), (0, 0)]],
        'M' => &[&[(0, 6), (0, 0), (2, 3), (4, 0), (4, 6)]],
        'S' => &[&[
            (4, 1),
            (3, 0),
            (1, 0),
            (0, 1),
            (0, 2),
            (1, 3),
            (3, 3),
            (4, 4),
            (4, 5),
            (3, 6),
            (1, 6),
            (0, 5),
        ]],
        _ => &[],
    }
}
