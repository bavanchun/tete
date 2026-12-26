//! Large digits, 10 × 14 dots: bevelled, lit from above, with a drop shadow.

use tete_ui::canvas::{DOTS_X, DOTS_Y};
use tete_ui::{Canvas, Rgb};

use crate::palette::MOON;

const SHADOW: Rgb = Rgb::hex(0x050c12);
/// Cells from one digit to the next, and cells that the last one takes up.
const ADVANCE: i32 = 7;
const WIDTH: i32 = 5;

type Shape = [&'static str; 7];

#[rustfmt::skip]
const SHAPES: [Shape; 10] = [
    [
        " ### ",
        "#   #",
        "#   #",
        "#   #",
        "#   #",
        "#   #",
        " ### ",
    ],
    [
        "  #  ",
        " ##  ",
        "  #  ",
        "  #  ",
        "  #  ",
        "  #  ",
        " ### ",
    ],
    [
        "#### ",
        "    #",
        "    #",
        " ### ",
        "#    ",
        "#    ",
        " ####",
    ],
    [
        "#### ",
        "    #",
        "    #",
        " ### ",
        "    #",
        "    #",
        "#### ",
    ],
    [
        "#   #",
        "#   #",
        "#   #",
        " ####",
        "    #",
        "    #",
        "    #",
    ],
    [
        "#####",
        "#    ",
        "#    ",
        "#### ",
        "    #",
        "    #",
        "#### ",
    ],
    [
        " ### ",
        "#    ",
        "#    ",
        "#### ",
        "#   #",
        "#   #",
        " ### ",
    ],
    [
        "#### ",
        "    #",
        "    #",
        "    #",
        "    #",
        "    #",
        "    #",
    ],
    [
        " ### ",
        "#   #",
        "#   #",
        " ### ",
        "#   #",
        "#   #",
        " ### ",
    ],
    [
        " ### ",
        "#   #",
        "#   #",
        " ####",
        "    #",
        "    #",
        " ### ",
    ],
];

pub fn draw(canvas: &mut Canvas, x: i32, row: i32, number: &str) -> i32 {
    let shapes = number.chars().filter_map(|c| SHAPES.get(c.to_digit(10)? as usize));
    let mut end = x;
    for (i, shape) in (0..).zip(shapes) {
        let left = x + i * ADVANCE;
        draw_one(canvas, left * DOTS_X, row * DOTS_Y + 1, shape);
        end = left + WIDTH;
    }
    end
}

fn draw_one(canvas: &mut Canvas, x: i32, y: i32, shape: &Shape) {
    canvas.dots(x, y, 12, 16, |i, j, _| {
        if solid(shape, i, j) {
            return Some(
                MOON[match j {
                    ..4 => 0,
                    4..9 => 1,
                    _ => 2,
                }],
            );
        }
        solid(shape, i - 1, j - 1).then_some(SHADOW)
    });
}

/// Every stroke is two dots wide. Outer corners are cut, inner ones filled.
fn solid(shape: &Shape, i: i32, j: i32) -> bool {
    let on = |a: i32, b: i32| {
        let row = usize::try_from(b).ok().and_then(|b| shape.get(b));
        let dot = row.and_then(|row| row.as_bytes().get(usize::try_from(a).ok()?));
        dot == Some(&b'#')
    };
    let (a, b) = (i >> 1, j >> 1);
    let (side, end) = (if i & 1 == 1 { 1 } else { -1 }, if j & 1 == 1 { 1 } else { -1 });
    let (beside, above) = (on(a + side, b), on(a, b + end));
    if on(a, b) { beside || above || on(a + side, b + end) } else { beside && above }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reports_the_column_after_the_last_digit() {
        let mut canvas = Canvas::new(40, 4);
        assert_eq!(draw(&mut canvas, 4, 0, ""), 4);
        assert_eq!(draw(&mut canvas, 4, 0, "7"), 9);
        assert_eq!(draw(&mut canvas, 4, 0, "100"), 23);
    }

    #[test]
    fn digits_differ() {
        let pictures: Vec<_> = ('0'..='9')
            .map(|digit| {
                let mut canvas = Canvas::new(6, 4);
                draw(&mut canvas, 0, 0, &digit.to_string());
                (0..24).map(|i| canvas.tile(i % 6, i / 6).copied()).collect::<Vec<_>>()
            })
            .collect();
        for (i, picture) in pictures.iter().enumerate() {
            assert!(!pictures[..i].contains(picture), "{i}");
        }
    }
}
