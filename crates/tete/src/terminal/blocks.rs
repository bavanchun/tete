//! Dots as characters, for terminals that cannot show pictures.
//!
//! A character cell has two colours, so a tile of eight dots is reduced to the
//! quarter block that comes closest.

use tete_ui::Rgb;
use tete_ui::canvas::Tile;

/// Which quarters take the foreground: top left 1, top right 2, bottom left 4,
/// bottom right 8. The other eight shapes are these with swapped colours.
const SHAPES: [(u8, char); 8] =
    [(0, ' '), (1, '▘'), (2, '▝'), (3, '▀'), (4, '▖'), (5, '▌'), (6, '▞'), (8, '▗')];

/// The best character for a tile, its foreground and its background.
pub fn block(tile: &Tile) -> (char, Rgb, Rgb) {
    let quarters = [
        average(&[tile[0], tile[2]]),
        average(&[tile[1], tile[3]]),
        average(&[tile[4], tile[6]]),
        average(&[tile[5], tile[7]]),
    ];
    let mut best = (' ', quarters[0], quarters[0]);
    let mut least = u32::MAX;
    for (mask, shape) in SHAPES {
        let (front, back) = split(&quarters, mask);
        let error: u32 =
            (0..4).map(|i| distance(quarters[i], if mask >> i & 1 == 1 { front } else { back })).sum();
        if error < least {
            least = error;
            best = (shape, front, back);
        }
    }
    best
}

fn split(quarters: &[Rgb; 4], mask: u8) -> (Rgb, Rgb) {
    let mut sides = [[Rgb::default(); 4]; 2];
    let mut count = [0; 2];
    for (i, &color) in quarters.iter().enumerate() {
        let side = usize::from(mask >> i & 1);
        sides[side][count[side]] = color;
        count[side] += 1;
    }
    (average(&sides[1][..count[1]]), average(&sides[0][..count[0]]))
}

fn average(colors: &[Rgb]) -> Rgb {
    let n = colors.len().max(1) as u32;
    let sum = colors.iter().fold([0u32; 3], |sum, c| {
        [sum[0] + u32::from(c.0), sum[1] + u32::from(c.1), sum[2] + u32::from(c.2)]
    });
    Rgb((sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8)
}

fn distance(a: Rgb, b: Rgb) -> u32 {
    let part = |x: u8, y: u8| u32::from(x.abs_diff(y)).pow(2);
    part(a.0, b.0) + part(a.1, b.1) + part(a.2, b.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: Rgb = Rgb(0, 0, 0);
    const LIGHT: Rgb = Rgb(200, 200, 200);

    fn tile(quarters: [Rgb; 4]) -> Tile {
        let [a, b, c, d] = quarters;
        [a, b, a, b, c, d, c, d]
    }

    #[test]
    fn two_colours_are_reproduced_exactly() {
        for mask in 0..16u8 {
            let quarters: [Rgb; 4] = std::array::from_fn(|i| if mask >> i & 1 == 1 { LIGHT } else { DARK });
            let (shape, front, back) = block(&tile(quarters));
            let covered = SHAPES.iter().find(|s| s.1 == shape).map(|s| s.0).unwrap();
            for (i, &want) in quarters.iter().enumerate() {
                assert_eq!(if covered >> i & 1 == 1 { front } else { back }, want, "mask {mask}");
            }
        }
    }
}
