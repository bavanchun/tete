//! Resizing line work without losing its lines.

use std::ops::Range;

use tete_core::Sketch;

/// Beyond this a thumbnail only gets blurrier.
const MAX_ENLARGE: f32 = 4.0;
/// How far a shrunk point leans from the average towards the darkest line under
/// it: more the harder the picture is shrunk, never more than half way.
const LEAN_PER_SHRINK: f32 = 0.7;
const MAX_LEAN: f32 = 0.5;

/// The source samples that make one new sample along one axis, with weights.
type Taps = Vec<(usize, f32)>;

/// Scales a sketch to fit a box, keeping its shape. Small pictures grow at most
/// four times.
pub fn fit(sketch: &Sketch, max_width: u32, max_height: u32) -> Sketch {
    let (width, height) = (sketch.width as usize, sketch.height as usize);
    let complete = width.checked_mul(height) == Some(sketch.ink.len());
    if !complete || sketch.ink.is_empty() || max_width == 0 || max_height == 0 {
        return Sketch { width: 0, height: 0, ink: Vec::new() };
    }
    let scale = (max_width as f32 / width as f32).min(max_height as f32 / height as f32).min(MAX_ENLARGE);
    let new_width = sized(width, scale, max_width);
    let new_height = sized(height, scale, max_height);
    if (new_width, new_height) == (width, height) {
        return sketch.clone();
    }
    let values: Vec<f32> = sketch.ink.iter().map(|&ink| f32::from(ink)).collect();
    let scaled = if scale < 1.0 {
        shrink(&values, width, (new_width, new_height), scale)
    } else {
        let across = cubic_taps(width, new_width);
        let down = cubic_taps(height, new_height);
        blend(&values, width, &across, &down)
    };
    Sketch {
        width: new_width as u32,
        height: new_height as u32,
        ink: scaled.iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect(),
    }
}

fn sized(length: usize, scale: f32, max: u32) -> usize {
    ((length as f32 * scale).round() as usize).clamp(1, max as usize)
}

/// Area averaging, pulled towards the strongest point so that a line one pixel
/// wide does not fade away.
fn shrink(values: &[f32], width: usize, (new_width, new_height): (usize, usize), scale: f32) -> Vec<f32> {
    let height = values.len() / width;
    let mean = blend(values, width, &area_taps(width, new_width), &area_taps(height, new_height));
    let peak = peaks(values, width, &centres(width, new_width), &centres(height, new_height));
    let lean = ((1.0 - scale) * LEAN_PER_SHRINK).min(MAX_LEAN);
    mean.iter().zip(peak).map(|(&mean, peak)| mean + (peak - mean).max(0.0) * lean).collect()
}

/// Weighted sums, along the rows first and then down the columns.
fn blend(values: &[f32], width: usize, across: &[Taps], down: &[Taps]) -> Vec<f32> {
    let rows: Vec<f32> = values
        .chunks_exact(width)
        .flat_map(|row| across.iter().map(|taps| taps.iter().map(|&(x, weight)| row[x] * weight).sum()))
        .collect();
    down.iter()
        .flat_map(|taps| {
            let rows = &rows;
            (0..across.len())
                .map(move |x| taps.iter().map(|&(y, weight)| rows[y * across.len() + x] * weight).sum())
        })
        .collect()
}

/// The strongest value in each block of source samples.
fn peaks(values: &[f32], width: usize, across: &[Range<usize>], down: &[Range<usize>]) -> Vec<f32> {
    down.iter()
        .flat_map(|ys| {
            across.iter().map(move |xs| {
                ys.clone()
                    .flat_map(|y| &values[y * width + xs.start..y * width + xs.end])
                    .fold(0.0, |top: f32, &v| top.max(v))
            })
        })
        .collect()
}

/// Each new sample covers a stretch of the old ones, weighted by the overlap.
fn area_taps(from: usize, to: usize) -> Vec<Taps> {
    let step = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            let (low, high) = (i as f32 * step, (i + 1) as f32 * step);
            (low as usize..(high.ceil() as usize).min(from))
                .map(|k| {
                    let overlap = high.min((k + 1) as f32) - low.max(k as f32);
                    (k, overlap.max(0.0) / step)
                })
                .collect()
        })
        .collect()
}

/// The old samples whose centre falls inside each new one, so that every old
/// sample belongs to exactly one.
fn centres(from: usize, to: usize) -> Vec<Range<usize>> {
    let step = from as f32 / to as f32;
    let first = |i: usize| ((i as f32 * step - 0.5).ceil().max(0.0) as usize).min(from);
    (0..to).map(|i| first(i)..first(i + 1)).collect()
}

/// Catmull-Rom interpolation: smooth, and keeps lines crisp.
fn cubic_taps(from: usize, to: usize) -> Vec<Taps> {
    let step = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            let at = (i as f32 + 0.5) * step - 0.5;
            let base = at.floor();
            let t = at - base;
            let weights = [
                t * (-0.5 + t * (1.0 - 0.5 * t)),
                1.0 + t * t * (-2.5 + 1.5 * t),
                t * (0.5 + t * (2.0 - 1.5 * t)),
                t * t * (-0.5 + 0.5 * t),
            ];
            (-1..)
                .zip(weights)
                .map(|(offset, weight)| {
                    let k = (base as isize + offset).clamp(0, from as isize - 1);
                    (k as usize, weight)
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sketch(width: u32, height: u32, ink: impl Fn(u32, u32) -> u8) -> Sketch {
        let ink = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| ink(x, y)).collect();
        Sketch { width, height, ink }
    }

    #[test]
    fn keeps_the_shape_inside_the_box() {
        let wide = sketch(200, 100, |_, _| 0);
        let small = fit(&wide, 50, 50);
        assert_eq!((small.width, small.height, small.ink.len()), (50, 25, 1250));
        let tall = fit(&wide, 1000, 60);
        assert_eq!((tall.width, tall.height), (120, 60));
    }

    #[test]
    fn grows_at_most_four_times() {
        let tiny = sketch(10, 5, |_, _| 7);
        let big = fit(&tiny, 1000, 1000);
        assert_eq!((big.width, big.height), (40, 20));
        assert!(big.ink.iter().all(|&ink| ink == 7));
    }

    #[test]
    fn a_thin_line_stays_visible_when_shrunk() {
        for column in 40..48 {
            let line = sketch(96, 96, |x, _| if x == column { 255 } else { 0 });
            for size in [48, 33, 24, 12] {
                let small = fit(&line, size, size);
                let row = &small.ink[..size as usize];
                let strongest = row.iter().copied().max().unwrap();
                assert!(strongest >= 90, "column {column} at {size}: {row:?}");
                // It stays a line rather than spreading into a band.
                assert!(row.iter().filter(|&&ink| ink >= 90).count() <= 2);
            }
        }
    }

    #[test]
    fn solid_areas_and_blank_paper_are_unchanged() {
        let halves = sketch(64, 64, |x, _| if x < 32 { 200 } else { 0 });
        let small = fit(&halves, 16, 16);
        assert_eq!(small.ink[..16], [[200; 8], [0; 8]].concat());
    }

    #[test]
    fn empty_boxes_and_broken_sketches_give_nothing() {
        let fine = sketch(4, 4, |_, _| 1);
        assert!(fit(&fine, 0, 10).ink.is_empty());
        let broken = Sketch { width: 100, height: 100, ink: vec![0; 3] };
        assert!(fit(&broken, 10, 10).ink.is_empty());
        assert_eq!(fit(&fine, 4, 4), fine);
    }
}
