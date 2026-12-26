//! The bank of the lake, the house on stilts and the boat.

use tete_ui::Rgb;

use crate::layout::Layout;
use crate::noise::noise;
use crate::palette::{EARTH, GRASS, LAMP, STONE};
use crate::stage::Stage;

/// Grass on top, a few stones below. Worked out once per size, down to where
/// the lake is lowest.
#[derive(Debug)]
pub struct Bank {
    dots: Vec<Rgb>,
}

impl Bank {
    pub fn new(layout: &Layout) -> Self {
        let lowest = layout.water(0.0);
        let dots = (layout.shore..lowest)
            .flat_map(|y| (0..layout.width).map(move |x| (x, y)))
            .map(|(x, y)| soil(noise(x * 3 + y * 71, 61), y - layout.shore))
            .collect();
        Self { dots }
    }

    pub fn draw(&self, stage: &mut Stage, layout: &Layout, water: i32) {
        let rows = water - layout.shore;
        stage.dots(0, layout.shore, layout.width, rows, |x, j| {
            // Wet stones mark the edge of the water.
            Some(if j == rows - 1 { STONE } else { self.dots[(j * layout.width + x) as usize] })
        });
    }
}

fn soil(chance: f64, deep: i32) -> Rgb {
    match deep {
        0 if chance < 0.55 => GRASS,
        0 => EARTH,
        1 if chance < 0.18 => GRASS,
        _ if chance > 0.965 => STONE,
        _ => EARTH,
    }
}

/// `t` roof ends, `r R` thatch, `s` eaves, `w W` wall, `L l` lit window,
/// `d` door, `f` floor, `p` stilts, `h` ladder.
#[rustfmt::skip]
const HOUSE: [&str; 15] = [
    "....t............t...",
    ".....trrrrrrrrrRt....",
    "....rrRrrrRrrrRrRR...",
    "...rrrrRrrrrRrrrRrRR.",
    "..rrRrrrrRrrrrRrrRrRR",
    ".ssssssssssssssssssss",
    "...wwwwwwwwwwwwwwW...",
    "...wwLLwwwdwwLLLwW...",
    "...wwLlwwwdwwLlLwW...",
    "...wwwwwwwdwwwwwwW...",
    "..fffffffffffffffff..",
    "...p...p..h.p...p....",
    "...p...p.hh.p...p....",
    "...p...p..hhp...p....",
    "...p...p.hh.p...p....",
];
/// The column of its ladder. From here on the roof is as high as the pangolin.
pub const LADDER: i32 = 10;
/// Where the lamplight of the two windows falls on the water.
const WINDOWS: [i32; 2] = [5, 14];

pub fn draw_house(stage: &mut Stage, layout: &Layout) {
    let ink = |c| {
        Some(match c {
            b't' | b'f' => Rgb::hex(0xa08463),
            b'r' | b'W' => Rgb::hex(0x5f4a3c),
            b'R' => Rgb::hex(0x94795c),
            b's' => Rgb::hex(0x2a1f18),
            b'w' => Rgb::hex(0x3a2d23),
            b'L' => LAMP[0],
            b'l' => LAMP[1],
            b'd' => Rgb::hex(0x17120e),
            b'p' => Rgb::hex(0x33271e),
            b'h' => Rgb::hex(0x6b5546),
            _ => return None,
        })
    };
    stage.sprite(layout.house_x(), layout.shore - 12, &HOUSE, ink, false);
}

/// The left ends of the two streaks of lamplight on one row of water.
pub fn lamplight(layout: &Layout, row: i32) -> [i32; 2] {
    WINDOWS.map(|window| {
        let sway = (noise(row + window, 73) * 3.0).floor() as i32 - 1;
        layout.house_x() + window + sway
    })
}

/// `m M` straw roof, `b B` hull.
#[rustfmt::skip]
const BOAT: [&str; 6] = [
    ".....mmmm.....",
    "....mMmMmm....",
    "b..mmMmMmmm..b",
    "bb.mmmmmmmm.bb",
    ".bBBBBBBBBBBb.",
    "..bbbbbbbbbb..",
];

/// `bob` lowers it by a dot, with the waves.
pub fn draw_boat(stage: &mut Stage, layout: &Layout, water: i32, bob: i32) {
    let ink = |c| {
        Some(match c {
            b'm' => Rgb::hex(0x7c6a4f),
            b'M' => Rgb::hex(0xb39a72),
            b'b' => Rgb::hex(0x3d2c22),
            b'B' => Rgb::hex(0xa9825a),
            _ => return None,
        })
    };
    stage.sprite(layout.boat_x(), water - 4 + bob, &BOAT, ink, false);
}
