//! What a floor plan is made of, measured in the units of the sheet.

use super::raster::{Point, Rect};

/// A level or upright stretch: x0, y0, x1, y1, from left to right or from top
/// to bottom.
pub type Run = [f32; 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

impl Dir {
    pub fn vector(self) -> Point {
        match self {
            Self::Left => (-1.0, 0.0),
            Self::Right => (1.0, 0.0),
            Self::Up => (0.0, -1.0),
            Self::Down => (0.0, 1.0),
        }
    }

    fn mirrored(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            upright => upright,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Door {
    pub hinge: Point,
    /// Along the wall, from the hinge to the other side of the opening.
    pub along: Dir,
    /// The side the leaf opens to.
    pub into: Dir,
    pub width: f32,
}

pub const fn door(x: f32, y: f32, along: Dir, into: Dir, width: f32) -> Door {
    Door { hinge: (x, y), along, into, width }
}

/// A piece of furniture or a fitting.
#[derive(Debug, Clone, Copy)]
pub enum Item {
    Bed {
        at: Rect,
        head: Dir,
    },
    Sofa {
        at: Rect,
        back: Dir,
    },
    /// With chairs along its longer sides, or none.
    Table {
        at: Rect,
        chairs: bool,
    },
    Desk {
        at: Rect,
        chair: Dir,
    },
    /// `wall` is the middle of the side that stands against the wall.
    Toilet {
        wall: Point,
        tank: Dir,
    },
    Basin {
        at: Point,
    },
    /// A counter with a sink and two burners.
    Kitchen {
        at: Rect,
    },
}

#[derive(Debug, Clone, Default)]
pub struct Layout {
    /// The upright grid axes, from left to right.
    pub xs: Vec<f32>,
    /// The level grid axes, from top to bottom.
    pub ys: Vec<f32>,
    /// Outside walls.
    pub walls: Vec<Run>,
    pub partitions: Vec<Run>,
    pub doors: Vec<Door>,
    /// The middles of the windows, each on an outside wall.
    pub windows: Vec<Point>,
    pub stairs: Vec<Rect>,
    pub shafts: Vec<Rect>,
    pub tiled: Vec<Rect>,
    pub hatched: Vec<Rect>,
    /// Beams seen from above, each with half its width.
    pub beams: Vec<(Run, f32)>,
    pub railings: Vec<Run>,
    pub footings: Vec<Rect>,
    pub furniture: Vec<Item>,
    pub labels: Vec<(Point, &'static str)>,
}

impl Layout {
    /// The same building seen in a mirror. Numbers and letters stay readable.
    pub fn mirrored(mut self) -> Self {
        let sum = self.xs.first().copied().unwrap_or(0.0) + self.xs.last().copied().unwrap_or(0.0);
        let point = |(x, y): Point| (sum - x, y);
        let span = |[x0, y0, x1, y1]: [f32; 4]| [sum - x1, y0, sum - x0, y1];

        self.xs = self.xs.iter().rev().map(|x| sum - x).collect();
        let rects = [&mut self.stairs, &mut self.shafts, &mut self.tiled, &mut self.hatched];
        let runs = [&mut self.walls, &mut self.partitions, &mut self.railings, &mut self.footings];
        for spans in rects.into_iter().chain(runs) {
            spans.iter_mut().for_each(|s| *s = span(*s));
        }
        self.beams.iter_mut().for_each(|(run, _)| *run = span(*run));
        self.windows.iter_mut().for_each(|p| *p = point(*p));
        self.labels.iter_mut().for_each(|(p, _)| *p = point(*p));
        for door in &mut self.doors {
            *door = Door {
                hinge: point(door.hinge),
                along: door.along.mirrored(),
                into: door.into.mirrored(),
                width: door.width,
            };
        }
        for item in &mut self.furniture {
            *item = match *item {
                Item::Bed { at, head } => Item::Bed { at: span(at), head: head.mirrored() },
                Item::Sofa { at, back } => Item::Sofa { at: span(at), back: back.mirrored() },
                Item::Table { at, chairs } => Item::Table { at: span(at), chairs },
                Item::Desk { at, chair } => Item::Desk { at: span(at), chair: chair.mirrored() },
                Item::Toilet { wall, tank } => Item::Toilet { wall: point(wall), tank: tank.mirrored() },
                Item::Basin { at } => Item::Basin { at: point(at) },
                Item::Kitchen { at } => Item::Kitchen { at: span(at) },
            };
        }
        self
    }
}
