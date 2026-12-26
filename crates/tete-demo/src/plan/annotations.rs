//! What a draughtsman writes around the building: grid axes, dimensions, names.

use std::f32::consts::TAU;

use super::layout::Layout;
use super::lettering::{Reading, write};
use super::raster::{Point, Raster};
use super::{AXIS, FINE, SOLID};

/// The centre line of the grid marks above and to the left of the building.
const TOP_MARKS: f32 = 20.0;
const LEFT_MARKS: f32 = 22.0;
const MARK: f32 = 13.0;
/// Dash and dot, with the gaps between them.
const CHAIN: [f32; 4] = [14.0, 4.0, 3.0, 4.0];
/// Where the two rows of dimensions run, counted from the last axis.
const BAYS: f32 = 46.0;
const OVERALL: f32 = 76.0;
/// The sheet is at 1:30, so to speak: one unit is this many millimetres.
const MILLIMETRES: f32 = 30.0;
const FIGURE: f32 = 10.0;

/// Dash-dot lines with a number above each upright one and a letter beside each
/// level one.
pub fn axes(pen: &mut Raster, layout: &Layout) {
    let (Some(&right), Some(&bottom)) = (layout.xs.last(), layout.ys.last()) else {
        return;
    };
    for (number, &x) in (1..).zip(&layout.xs) {
        chain_line(pen, (x, TOP_MARKS + MARK), (x, bottom + 22.0));
        mark(pen, (x, TOP_MARKS), &u32::to_string(&number));
    }
    // Letters count upwards from the bottom of the sheet.
    let letters = ('A'..='Z').take(layout.ys.len()).collect::<Vec<_>>();
    for (&y, letter) in layout.ys.iter().zip(letters.into_iter().rev()) {
        chain_line(pen, (LEFT_MARKS + MARK, y), (right + 20.0, y));
        mark(pen, (LEFT_MARKS, y), letter.encode_utf8(&mut [0; 4]));
    }
}

/// The bays and the whole length, below and to the right.
pub fn dimensions(pen: &mut Raster, layout: &Layout) {
    let (xs, ys) = (&layout.xs, &layout.ys);
    let (&[left, .., right], &[top, .., bottom]) = (xs.as_slice(), ys.as_slice()) else {
        return;
    };
    let thin = pen.weight(1.0);
    for &x in xs {
        pen.line((x, bottom + 30.0), (x, bottom + OVERALL + 6.0), thin, 0.0, AXIS);
    }
    for &y in ys {
        pen.line((right + 28.0, y), (right + OVERALL - 4.0, y), thin, 0.0, AXIS);
    }
    row(pen, xs, bottom + BAYS);
    row(pen, &[left, right], bottom + OVERALL);
    // A little closer than the rows below, to stay on the sheet.
    column(pen, ys, right + BAYS - 6.0);
    column(pen, &[top, bottom], right + OVERALL - 6.0);
}

pub fn labels(pen: &mut Raster, layout: &Layout) {
    for &(at, name) in &layout.labels {
        write(pen, name, at, 10.0, Reading::Across, SOLID);
    }
}

fn mark(pen: &mut Raster, centre: Point, text: &str) {
    let weight = pen.weight(1.6);
    pen.arc(centre, (MARK, MARK), 0.0, TAU, weight, FINE);
    write(pen, text, centre, 11.0, Reading::Across, SOLID);
}

fn chain_line(pen: &mut Raster, from: Point, to: Point) {
    let weight = pen.weight(1.2);
    let length = (to.0 - from.0).hypot(to.1 - from.1);
    let point = |at: f32| {
        let t = at / length;
        (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
    };
    let mut at = 0.0;
    for (n, piece) in CHAIN.into_iter().cycle().enumerate() {
        if at >= length {
            break;
        }
        if n % 2 == 0 {
            pen.line(point(at), point((at + piece).min(length)), weight, 0.0, AXIS);
        }
        at += piece;
    }
}

/// A level dimension line: a slanted tick at each place, a figure in each bay.
fn row(pen: &mut Raster, places: &[f32], y: f32) {
    let (thin, thick) = (pen.weight(1.0), pen.weight(2.0));
    if let [first, .., last] = places {
        pen.line((first - 8.0, y), (last + 8.0, y), thin, 0.0, FINE);
    }
    for &x in places {
        pen.line((x - 5.0, y + 5.0), (x + 5.0, y - 5.0), thick, 0.0, SOLID);
    }
    for bay in places.windows(2) {
        let centre = ((bay[0] + bay[1]) / 2.0, y - 9.0);
        write(pen, &millimetres(bay), centre, FIGURE, Reading::Across, FINE);
    }
}

/// The same, upright, with the figures reading from the bottom up.
fn column(pen: &mut Raster, places: &[f32], x: f32) {
    let (thin, thick) = (pen.weight(1.0), pen.weight(2.0));
    if let [first, .., last] = places {
        pen.line((x, first - 8.0), (x, last + 8.0), thin, 0.0, FINE);
    }
    for &y in places {
        pen.line((x - 5.0, y + 5.0), (x + 5.0, y - 5.0), thick, 0.0, SOLID);
    }
    for bay in places.windows(2) {
        let centre = (x - 9.0, (bay[0] + bay[1]) / 2.0);
        write(pen, &millimetres(bay), centre, FIGURE, Reading::Upwards, FINE);
    }
}

fn millimetres(bay: &[f32]) -> String {
    format!("{:.0}", (bay[1] - bay[0]).abs() * MILLIMETRES)
}
