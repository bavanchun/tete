//! The structure: walls and what is set into them, stairs, beams, footings.

use std::f32::consts::{PI, TAU};

use super::layout::{Door, Layout, Run};
use super::raster::{Paint, Point, Raster, Rect};
use super::{FAINT, FINE, SOLID};

#[derive(Clone, Copy)]
struct Wall {
    thickness: f32,
    /// The width of each of its two drawn faces.
    face: f32,
}

const OUTSIDE: Wall = Wall { thickness: 11.0, face: 2.6 };
const INSIDE: Wall = Wall { thickness: 8.0, face: 2.2 };

impl Wall {
    /// The widths in pixels of the whole wall and of the paper between its faces.
    fn weights(self, pen: &Raster) -> (f32, f32) {
        let whole = pen.weight(self.thickness);
        (whole, whole - 2.0 * pen.weight(self.face))
    }
}

pub const COLUMN: f32 = 16.0;
const WINDOW: f32 = 42.0;
const TREAD: f32 = 10.0;
const TILE: f32 = 11.0;
const HATCH: f32 = 8.0;
const POSTS: f32 = 15.0;

/// What lies on the floor and is drawn under everything else.
pub fn floors(pen: &mut Raster, layout: &Layout) {
    let weight = pen.weight(1.0);
    for &[left, top, right, bottom] in &layout.tiled {
        for x in steps(left, right, TILE) {
            pen.line((x, top), (x, bottom), weight, 0.0, FAINT);
        }
        for y in steps(top, bottom, TILE) {
            pen.line((left, y), (right, y), weight, 0.0, FAINT);
        }
    }
    for &[left, top, right, bottom] in &layout.hatched {
        outline(pen, [left, top, right, bottom], weight, FINE);
        // Slanted lines, each with the same sum of x and y all along.
        for sum in steps(left + top, right + bottom, HATCH) {
            let (from, to) = (left.max(sum - bottom), right.min(sum - top));
            pen.line((from, sum - from), (to, sum - to), weight, 0.0, FINE);
        }
    }
}

pub fn structure(pen: &mut Raster, layout: &Layout) {
    beams(pen, layout);
    footings(pen, layout);
    walls(pen, layout);
    for &window in &layout.windows {
        draw_window(pen, layout, window);
    }
    for &door in &layout.doors {
        draw_door(pen, layout, door);
    }
    layout.stairs.iter().for_each(|&stair| draw_stair(pen, stair));
    layout.shafts.iter().for_each(|&shaft| draw_shaft(pen, shaft));
    railings(pen, layout);
    columns(pen, layout);
}

/// All faces first and all the paper between them afterwards, so that walls
/// join without a seam.
fn walls(pen: &mut Raster, layout: &Layout) {
    let outside = layout.walls.iter().map(|&run| (run, OUTSIDE));
    let inside = layout.partitions.iter().map(|&run| (run, INSIDE));
    let runs: Vec<(Run, Wall)> = outside.chain(inside).collect();
    for &([x0, y0, x1, y1], wall) in &runs {
        let (whole, _) = wall.weights(pen);
        pen.line((x0, y0), (x1, y1), whole, whole / 2.0, SOLID);
    }
    for &([x0, y0, x1, y1], wall) in &runs {
        let (_, core) = wall.weights(pen);
        if core >= 1.0 {
            pen.line((x0, y0), (x1, y1), core, core / 2.0, Paint::Paper);
        }
    }
}

/// Is this point on an outside wall that runs level (or upright)?
fn on_outside_wall(layout: &Layout, (x, y): Point, level: bool) -> bool {
    layout.walls.iter().any(|&[x0, y0, x1, y1]| {
        if level {
            y0 == y1 && y0 == y && (x0..=x1).contains(&x)
        } else {
            x0 == x1 && x0 == x && (y0..=y1).contains(&y)
        }
    })
}

/// The short strokes that close the two cut ends of an opening.
fn jambs(pen: &mut Raster, ends: [Point; 2], level: bool, wall: Wall) {
    let half = wall.thickness / 2.0;
    let (dx, dy) = if level { (0.0, half) } else { (half, 0.0) };
    let weight = pen.weight(1.6);
    for (x, y) in ends {
        pen.line((x - dx, y - dy), (x + dx, y + dy), weight, 0.0, SOLID);
    }
}

fn draw_window(pen: &mut Raster, layout: &Layout, (x, y): Point) {
    let level = on_outside_wall(layout, (x, y), true);
    let (dx, dy) = if level { (WINDOW / 2.0, 0.0) } else { (0.0, WINDOW / 2.0) };
    let (from, to) = ((x - dx, y - dy), (x + dx, y + dy));
    let (whole, core) = OUTSIDE.weights(pen);
    pen.line(from, to, whole + 2.0, 0.0, Paint::Paper);
    pen.line(from, to, whole, 0.0, FINE);
    if core >= 1.0 {
        pen.line(from, to, core, 0.0, Paint::Paper);
    }
    let glass = pen.weight(1.1);
    pen.line(from, to, glass, 0.0, FINE);
    jambs(pen, [from, to], level, OUTSIDE);
}

fn draw_door(pen: &mut Raster, layout: &Layout, door: Door) {
    let (hinge, width) = (door.hinge, door.width);
    let (ux, uy) = door.along.vector();
    let (vx, vy) = door.into.vector();
    let level = uy == 0.0;
    let wall = if on_outside_wall(layout, hinge, level) { OUTSIDE } else { INSIDE };
    let latch = (hinge.0 + ux * width, hinge.1 + uy * width);
    let (whole, _) = wall.weights(pen);
    pen.line(hinge, latch, whole + 2.0, 0.0, Paint::Paper);
    jambs(pen, [hinge, latch], level, wall);

    let (leaf, swing) = (pen.weight(2.4), pen.weight(1.1));
    pen.line(hinge, (hinge.0 + vx * width, hinge.1 + vy * width), leaf, 0.0, SOLID);
    let closed = uy.atan2(ux);
    // The quarter turn from closed to open, whichever way round it is shorter.
    let turn = (vy.atan2(vx) - closed + PI).rem_euclid(TAU) - PI;
    pen.arc(hinge, (width, width), closed, turn, swing, FINE);
}

/// Treads across the longer side and an arrow that points up the flight.
fn draw_stair(pen: &mut Raster, [left, top, right, bottom]: Rect) {
    let weight = pen.weight(1.2);
    outline(pen, [left, top, right, bottom], weight, FINE);
    let upright = bottom - top > right - left;
    let (start, end, middle) =
        if upright { (bottom, top, (left + right) / 2.0) } else { (left, right, (top + bottom) / 2.0) };
    let point = |along: f32, aside: f32| {
        if upright { (middle + aside, along) } else { (along, middle + aside) }
    };
    let half = if upright { (right - left) / 2.0 } else { (bottom - top) / 2.0 };
    for at in steps(start.min(end), start.max(end), TREAD) {
        pen.line(point(at, -half), point(at, half), weight, 0.0, FINE);
    }
    let way = (end - start).signum();
    let tip = end - way * 4.0;
    pen.line(point(start + way * 4.0, 0.0), point(tip, 0.0), weight, 0.0, SOLID);
    for side in [-6.0, 6.0] {
        pen.line(point(tip - way * 9.0, side), point(tip, 0.0), weight, 0.0, SOLID);
    }
}

fn draw_shaft(pen: &mut Raster, [left, top, right, bottom]: Rect) {
    let weight = pen.weight(1.4);
    outline(pen, [left, top, right, bottom], weight, FINE);
    pen.line((left, top), (right, bottom), weight, 0.0, FINE);
    pen.line((left, bottom), (right, top), weight, 0.0, FINE);
}

fn beams(pen: &mut Raster, layout: &Layout) {
    let weight = pen.weight(1.2);
    for &(run, half) in &layout.beams {
        twin_lines(pen, run, half, weight);
    }
}

fn railings(pen: &mut Raster, layout: &Layout) {
    let weight = pen.weight(1.0);
    for &[x0, y0, x1, y1] in &layout.railings {
        twin_lines(pen, [x0, y0, x1, y1], 2.5, weight);
        let level = y0 == y1;
        let (from, to) = if level { (x0, x1) } else { (y0, y1) };
        for at in steps(from, to, POSTS) {
            let (x, y) = if level { (at, y0) } else { (x0, at) };
            pen.fill([x - 2.0, y - 3.5, x + 2.0, y + 3.5], SOLID);
        }
    }
}

/// A footing seen from above, with the edges of its sloped top running to the
/// column.
fn footings(pen: &mut Raster, layout: &Layout) {
    let (edge, slope) = (pen.weight(2.0), pen.weight(1.0));
    for &[left, top, right, bottom] in &layout.footings {
        pen.fill([left, top, right, bottom], Paint::Paper);
        outline(pen, [left, top, right, bottom], edge, SOLID);
        let (cx, cy) = ((left + right) / 2.0, (top + bottom) / 2.0);
        let neck = COLUMN / 2.0 + 3.0;
        outline(pen, [cx - neck, cy - neck, cx + neck, cy + neck], slope, FINE);
        for (x, dx) in [(left, -neck), (right, neck)] {
            for (y, dy) in [(top, -neck), (bottom, neck)] {
                pen.line((x, y), (cx + dx, cy + dy), slope, 0.0, FINE);
            }
        }
    }
}

/// A column at every crossing of the grid.
fn columns(pen: &mut Raster, layout: &Layout) {
    let half = COLUMN / 2.0;
    for &x in &layout.xs {
        for &y in &layout.ys {
            pen.fill([x - half, y - half, x + half, y + half], SOLID);
        }
    }
}

/// Two lines beside a level or upright run.
fn twin_lines(pen: &mut Raster, [x0, y0, x1, y1]: Run, half: f32, weight: f32) {
    let (dx, dy) = if y0 == y1 { (0.0, half) } else { (half, 0.0) };
    for side in [-1.0, 1.0] {
        let (dx, dy) = (dx * side, dy * side);
        pen.line((x0 + dx, y0 + dy), (x1 + dx, y1 + dy), weight, 0.0, FINE);
    }
}

pub fn outline(pen: &mut Raster, [left, top, right, bottom]: Rect, weight: f32, paint: Paint) {
    let reach = weight / 2.0;
    pen.line((left, top), (right, top), weight, reach, paint);
    pen.line((right, top), (right, bottom), weight, reach, paint);
    pen.line((left, bottom), (right, bottom), weight, reach, paint);
    pen.line((left, top), (left, bottom), weight, reach, paint);
}

/// The places strictly between two ends, `step` apart from the first.
fn steps(from: f32, to: f32, step: f32) -> impl Iterator<Item = f32> {
    (1..).map(move |n| from + n as f32 * step).take_while(move |&at| at < to - 2.0)
}
