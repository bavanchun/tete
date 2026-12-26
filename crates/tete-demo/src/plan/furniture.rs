//! The symbols for furniture and fittings.

use std::f32::consts::TAU;

use super::FINE;
use super::building::outline;
use super::layout::{Dir, Item};
use super::raster::{Point, Raster, Rect};

/// A rectangle seen from one of its sides: `u` runs along that side and `v`
/// away from it, so each symbol is written once for all four directions.
#[derive(Clone, Copy)]
struct Facing {
    rect: Rect,
    side: Dir,
}

impl Facing {
    /// The length of the side and the depth behind it.
    fn size(self) -> (f32, f32) {
        let [left, top, right, bottom] = self.rect;
        match self.side {
            Dir::Up | Dir::Down => (right - left, bottom - top),
            Dir::Left | Dir::Right => (bottom - top, right - left),
        }
    }

    fn point(self, u: f32, v: f32) -> Point {
        let [left, top, right, bottom] = self.rect;
        match self.side {
            Dir::Up => (left + u, top + v),
            Dir::Down => (right - u, bottom - v),
            Dir::Left => (left + v, bottom - u),
            Dir::Right => (right - v, top + u),
        }
    }

    fn part(self, u0: f32, v0: f32, u1: f32, v1: f32) -> Rect {
        let (a, b) = (self.point(u0, v0), self.point(u1, v1));
        [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
    }
}

/// The stroke widths in pixels that the symbols share.
#[derive(Clone, Copy)]
struct Symbol {
    facing: Facing,
    weight: f32,
}

impl Symbol {
    fn frame(self, pen: &mut Raster, u0: f32, v0: f32, u1: f32, v1: f32) {
        outline(pen, self.facing.part(u0, v0, u1, v1), self.weight, FINE);
    }

    fn stroke(self, pen: &mut Raster, from: (f32, f32), to: (f32, f32)) {
        let (from, to) = (self.facing.point(from.0, from.1), self.facing.point(to.0, to.1));
        pen.line(from, to, self.weight, 0.0, FINE);
    }

    fn round(self, pen: &mut Raster, (u, v): (f32, f32), (along, away): (f32, f32)) {
        let radii = match self.facing.side {
            Dir::Up | Dir::Down => (along, away),
            Dir::Left | Dir::Right => (away, along),
        };
        pen.arc(self.facing.point(u, v), radii, 0.0, TAU, self.weight, FINE);
    }
}

pub fn draw(pen: &mut Raster, item: Item) {
    let weight = pen.weight(1.2);
    let symbol = |rect, side| Symbol { facing: Facing { rect, side }, weight };
    match item {
        Item::Bed { at, head } => bed(pen, symbol(at, head)),
        Item::Sofa { at, back } => sofa(pen, symbol(at, back)),
        Item::Table { at, chairs } => {
            let upright = at[3] - at[1] > at[2] - at[0];
            table(pen, symbol(at, if upright { Dir::Left } else { Dir::Up }), chairs);
        }
        Item::Desk { at, chair } => desk(pen, symbol(at, chair)),
        Item::Toilet { wall: (x, y), tank } => {
            let rect = match tank {
                Dir::Up => [x - 8.0, y, x + 8.0, y + 24.0],
                Dir::Down => [x - 8.0, y - 24.0, x + 8.0, y],
                Dir::Left => [x, y - 8.0, x + 24.0, y + 8.0],
                Dir::Right => [x - 24.0, y - 8.0, x, y + 8.0],
            };
            toilet(pen, symbol(rect, tank));
        }
        Item::Basin { at: (x, y) } => basin(pen, symbol([x - 9.0, y - 7.0, x + 9.0, y + 7.0], Dir::Up)),
        Item::Kitchen { at } => {
            let upright = at[3] - at[1] > at[2] - at[0];
            kitchen(pen, symbol(at, if upright { Dir::Left } else { Dir::Up }));
        }
    }
}

/// An outline, two pillows at the head and the turned-down blanket.
fn bed(pen: &mut Raster, symbol: Symbol) {
    let (width, length) = symbol.facing.size();
    symbol.frame(pen, 0.0, 0.0, width, length);
    let half = width / 2.0;
    symbol.frame(pen, 4.0, 4.0, half - 2.0, 15.0);
    symbol.frame(pen, half + 2.0, 4.0, width - 4.0, 15.0);
    symbol.stroke(pen, (0.0, 21.0), (width, 21.0));
    symbol.stroke(pen, (0.0, 36.0), (15.0, 21.0));
}

/// The back, two arms and two seats.
fn sofa(pen: &mut Raster, symbol: Symbol) {
    let (width, depth) = symbol.facing.size();
    symbol.frame(pen, 0.0, 0.0, width, depth);
    symbol.stroke(pen, (0.0, 8.0), (width, 8.0));
    for u in [8.0, width / 2.0, width - 8.0] {
        symbol.stroke(pen, (u, 8.0), (u, depth));
    }
}

fn table(pen: &mut Raster, symbol: Symbol, chairs: bool) {
    let (width, depth) = symbol.facing.size();
    symbol.frame(pen, 0.0, 0.0, width, depth);
    if chairs {
        for u in [width * 0.27, width * 0.73] {
            symbol.frame(pen, u - 6.0, -11.0, u + 6.0, -3.0);
            symbol.frame(pen, u - 6.0, depth + 3.0, u + 6.0, depth + 11.0);
        }
    }
}

fn desk(pen: &mut Raster, symbol: Symbol) {
    let (width, depth) = symbol.facing.size();
    symbol.frame(pen, 0.0, 0.0, width, depth);
    let middle = width / 2.0;
    symbol.frame(pen, middle - 6.0, -11.0, middle + 6.0, -3.0);
}

fn toilet(pen: &mut Raster, symbol: Symbol) {
    symbol.frame(pen, 1.0, 1.0, 15.0, 8.0);
    symbol.round(pen, (8.0, 16.0), (6.0, 8.0));
}

fn basin(pen: &mut Raster, symbol: Symbol) {
    let (width, depth) = symbol.facing.size();
    symbol.frame(pen, 0.0, 0.0, width, depth);
    symbol.round(pen, (width / 2.0, depth / 2.0), (5.5, 4.5));
}

fn kitchen(pen: &mut Raster, symbol: Symbol) {
    let (length, depth) = symbol.facing.size();
    symbol.frame(pen, 0.0, 0.0, length, depth);
    // Both shrink on a short counter, so that they never run into each other.
    let sink = (length / 4.0).min(18.0);
    symbol.frame(pen, 3.0, 4.0, 3.0 + sink, depth - 4.0);
    let burner = (depth / 2.0 - 4.0).min((length - sink - 10.0) / 4.5).min(6.0);
    for u in [length - 6.0 - 3.0 * burner, length - 4.0 - burner] {
        symbol.round(pen, (u, depth / 2.0), (burner, burner));
    }
}
