//! The far mountains. They never move, so they are worked out once per size.

use tete_ui::Rgb;

use crate::layout::{Layout, round};
use crate::noise::noise;
use crate::palette::FAR;
use crate::stage::Stage;

struct Peak {
    /// Centre and half width as a share of the width, height as a share of the sky.
    x: f64,
    height: f64,
    half: f64,
}

const fn peak(x: f64, height: f64, half: f64) -> Peak {
    Peak { x, height, half }
}

const PEAKS: [Peak; 10] = [
    peak(-0.02, 0.36, 0.10),
    peak(0.09, 0.27, 0.07),
    peak(0.19, 0.44, 0.12),
    peak(0.32, 0.33, 0.08),
    peak(0.415, 0.52, 0.095),
    peak(0.5, 0.33, 0.07),
    peak(0.7, 0.33, 0.07),
    peak(0.79, 0.46, 0.1),
    peak(0.89, 0.34, 0.08),
    peak(1.0, 0.46, 0.11),
];

/// A hand-made zigzag for the edges between light, shade and snow.
fn zigzag(at: i32, peak: i32) -> i32 {
    const STEPS: [i32; 16] = [0, 1, 1, 2, 1, 0, -1, 0, 1, 2, 2, 1, 0, 0, -1, -1];
    STEPS[((at + peak * 5) & 15) as usize]
}

#[derive(Debug)]
pub struct Mountains {
    width: i32,
    height: i32,
    /// Row by row; `None` is open sky.
    dots: Vec<Option<Rgb>>,
    /// The highest dot of each column.
    pub top: Vec<i32>,
}

impl Mountains {
    pub fn new(layout: &Layout) -> Self {
        let (width, height) = (layout.width, layout.shore);
        let mut range = Self {
            width,
            height,
            dots: vec![None; (width * height) as usize],
            top: vec![height; width as usize],
        };
        let mut order: Vec<_> = (0..).zip(&PEAKS).collect();
        order.sort_by(|(_, a), (_, b)| b.height.total_cmp(&a.height));
        for (index, peak) in order {
            range.raise(index, peak);
        }
        range
    }

    fn raise(&mut self, index: i32, peak: &Peak) {
        /// Low scenes get flatter mountains, to leave the sky some room.
        const LOW: i32 = 26;
        let flatten = if self.height < LOW { 0.82 } else { 1.0 };
        let summit = round(peak.height * f64::from(self.height) * flatten);
        let (centre, half) = (round(peak.x * f64::from(self.width)), peak.half * f64::from(self.width));
        let reach = half * 1.6;
        let from = (f64::from(centre) - reach).floor().max(0.0) as i32;
        let to = (f64::from(centre) + reach).ceil().min(f64::from(self.width)) as i32;
        for x in from..to {
            let away = f64::from((x - centre).abs()) / half;
            let rough = (noise(x >> 1, index + 9) - 0.5) * 2.2 + (noise(x >> 2, index + 3) - 0.5) * 2.0;
            let rough = if away > 0.06 { rough * (away * 3.0).min(1.0) } else { 0.0 };
            let slope = f64::from(summit) * (1.0 - away * 0.92).max(0.0).powf(1.15);
            let top = round(f64::from(self.height) - slope - rough);
            for y in top.max(0)..self.height {
                let dot =
                    shade(index, x, x - centre, y - (self.height - summit), y - top, summit, self.height);
                self.dots[(y * self.width + x) as usize] = Some(dot);
            }
            let highest = &mut self.top[x as usize];
            *highest = (*highest).min(top.max(0));
        }
    }

    pub fn draw(&self, stage: &mut Stage) {
        let highest = self.top.iter().copied().min().unwrap_or(self.height);
        stage.dots(0, highest, self.width, self.height - highest, |x, j| {
            self.dots[((highest + j) * self.width + x) as usize]
        });
    }
}

/// `down` counts from the summit, `deep` from the surface of the slope.
fn shade(index: i32, x: i32, side: i32, down: i32, deep: i32, summit: i32, sky: i32) -> Rgb {
    let zig = zigzag(down, index);
    let lit = side > zig + round(f64::from(down) * 0.12);
    let snow = f64::from(round(f64::from(summit) * 0.26)) + f64::from(zigzag(x, index)) * 1.2;
    let above_snow_line = f64::from(down) < snow;
    let either = |bright: usize, dark: usize| FAR[if lit { bright } else { dark }];
    if above_snow_line {
        // Only a high summit is cold enough to stay white.
        let snowy = f64::from(summit) > f64::from(sky) * 0.24;
        if snowy {
            return either(0, 1);
        }
    } else if deep == 0 {
        return either(0, 2);
    }
    let groove = (if lit { x } else { -x } - down * 2 + zig * 2 + index * 7).rem_euclid(11) < 2;
    if groove && deep > 2 { either(2, 4) } else { either(1, 3) }
}
