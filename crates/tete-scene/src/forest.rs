//! Two rows of pines on the shore: dense at the sides, sparse under the moon.

use tete_ui::Rgb;

use crate::layout::Layout;
use crate::noise::{noise, pick};
use crate::palette::{FAR_PINE, NEAR_PINE, TREE_REFLECTION};
use crate::stage::Stage;

/// `#` trunk and shade, `o` the side of the moon, `+` the brightest needles.
#[rustfmt::skip]
const PINES: [&[&str]; 5] = [
    &[
        "....#....",
        "....#....",
        "...##+...",
        "...##o...",
        "..##oo+..",
        "...##o...",
        "..###oo..",
        ".####ooo+",
        "...##oo..",
        "..####oo.",
        ".#####ooo",
        "####.#.oo",
        "....#....",
        "....#....",
    ],
    &[
        "...#...",
        "...#+..",
        "..##o..",
        ".###oo.",
        "..##o..",
        ".###oo+",
        "####ooo",
        "..##oo.",
        ".####oo",
        "##.#.oo",
        "...#...",
        "...#...",
    ],
    &[
        "...#...",
        "..#o...",
        "..##+..",
        ".###o..",
        "..##oo.",
        ".###oo+",
        "###.#oo",
        "...#...",
    ],
    &[
        "..#..",
        "..#+.",
        ".##o.",
        ".##o+",
        "###oo",
        "..#..",
    ],
    &[
        ".#.",
        ".#+",
        "##o",
        "##o",
        ".#.",
    ],
];
/// The first kinds are tall enough to be seen in the water.
const TALL: usize = 2;

#[derive(Debug)]
struct Pine {
    x: i32,
    kind: usize,
}

#[derive(Debug)]
pub struct Forest {
    far: Vec<Pine>,
    near: Vec<Pine>,
}

impl Forest {
    pub fn new(width: i32) -> Self {
        Self { far: far_row(width), near: near_row(width) }
    }

    pub fn draw(&self, stage: &mut Stage, layout: &Layout) {
        let far = |c| match c {
            b'#' | b'o' => Some(FAR_PINE[0]),
            b'+' => Some(FAR_PINE[1]),
            _ => None,
        };
        let near = |c| match c {
            b'#' => Some(NEAR_PINE[0]),
            b'o' => Some(NEAR_PINE[1]),
            b'+' => Some(NEAR_PINE[2]),
            _ => None,
        };
        row(stage, layout, &self.far, 1, far);
        row(stage, layout, &self.near, 2, near);
    }

    /// Dark dashes in the water below the tall pines.
    pub fn draw_reflections(&self, stage: &mut Stage, layout: &Layout, water: i32) {
        for pine in self.near.iter().filter(|pine| pine.kind < TALL) {
            let kind = pine.kind as i32;
            let (left, length) = (pine.x + if kind == 0 { 2 } else { 1 }, 9 - kind * 2);
            for deep in [2, 3, 5, 7].into_iter().filter(|&deep| deep < length) {
                if water + deep < layout.height - 1 {
                    let (sway, width) = (i32::from(deep & 2 != 0), if deep < 5 { 5 } else { 3 });
                    stage.dash(left + sway, water + deep, width, TREE_REFLECTION);
                }
            }
        }
    }
}

/// `sunk` is how deep the roots reach into the bank.
fn row(stage: &mut Stage, layout: &Layout, pines: &[Pine], sunk: i32, ink: impl Fn(u8) -> Option<Rgb>) {
    for pine in pines {
        let shape = PINES[pine.kind];
        let y = layout.shore - shape.len() as i32 + sunk;
        stage.sprite(pine.x, y, shape, &ink, pine.x > layout.moon_x);
    }
}

fn far_row(width: i32) -> Vec<Pine> {
    let mut x = -2;
    (0..)
        .map_while(|i| {
            let pine = (x < width).then(|| Pine { x, kind: 2 + pick(i, 21, 3) as usize });
            x += 3 + pick(i, 22, 4);
            pine
        })
        .collect()
}

fn near_row(width: i32) -> Vec<Pine> {
    let mut pines = Vec::new();
    let mut x = -3;
    for i in 0.. {
        if x >= width {
            break;
        }
        let u = f64::from(x) / f64::from(width);
        // The house stands here.
        if u > 0.215 && u < 0.345 {
            x += 2;
            continue;
        }
        let from_moon = (u - 0.6).abs();
        let dense = if from_moon < 0.09 { 0.15 } else { 0.45 + 0.5 * (u * 19.0 + 0.6).sin().max(0.0) };
        if noise(i, 33) >= dense {
            x += 3 + pick(i, 36, 6);
            continue;
        }
        let tall = from_moon > 0.14 && noise(i, 31) < dense * 0.55;
        let kind = if tall {
            pick(i, 34, TALL as i32) as usize
        } else if from_moon < 0.12 {
            PINES.len() - 1
        } else {
            TALL + pick(i, 35, 2) as usize
        };
        pines.push(Pine { x, kind });
        x += if tall { 6 } else { 4 };
    }
    pines
}
