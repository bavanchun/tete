//! Floor plans drawn as line work, for the previews of the invented drawings.

mod annotations;
mod building;
mod furniture;
mod layout;
pub mod layouts;
mod lettering;
mod raster;

use tete_core::Sketch;

pub use layout::Layout;
use raster::{Paint, Raster};

/// The room a layout is drawn in, grid marks and dimensions included.
const SHEET: (f32, f32) = (610.0, 390.0);

/// Cut walls, columns and lettering.
const SOLID: Paint = Paint::Ink(1.0);
/// Everything that is seen rather than cut: windows, stairs, furniture.
const FINE: Paint = Paint::Ink(0.56);
/// The grid axes.
const AXIS: Paint = Paint::Ink(0.32);
/// Hatching and floor tiles.
const FAINT: Paint = Paint::Ink(0.22);

/// Draws a layout as large as it fits into a picture of exactly this size.
pub fn render(layout: &Layout, width: u32, height: u32) -> Sketch {
    let mut pen = Raster::new(width, height, SHEET);
    annotations::axes(&mut pen, layout);
    annotations::dimensions(&mut pen, layout);
    building::floors(&mut pen, layout);
    for &item in &layout.furniture {
        furniture::draw(&mut pen, item);
    }
    building::structure(&mut pen, layout);
    annotations::labels(&mut pen, layout);
    pen.into_sketch()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> [Layout; 7] {
        [
            layouts::townhouse(),
            layouts::framing(),
            layouts::footings(),
            layouts::apartments(),
            layouts::villa(),
            layouts::offices(),
            layouts::school(),
        ]
    }

    #[test]
    fn a_sketch_has_the_requested_size_and_is_never_blank() {
        for layout in all() {
            for (width, height) in [(1, 1), (24, 16), (420, 280), (300, 600), (900, 200)] {
                let sketch = render(&layout, width, height);
                assert_eq!((sketch.width, sketch.height), (width, height));
                assert_eq!(sketch.ink.len(), (width * height) as usize);
                assert!(sketch.ink.iter().any(|&ink| ink > 0), "blank at {width}x{height}");
            }
        }
    }

    #[test]
    fn an_empty_box_gives_an_empty_sketch() {
        let sketch = render(&layouts::townhouse(), 0, 200);
        assert_eq!((sketch.width, sketch.height, sketch.ink.len()), (0, 200, 0));
    }

    #[test]
    fn a_plan_is_line_work_on_mostly_empty_paper() {
        for layout in all() {
            let sketch = render(&layout, 420, 280);
            let share = |least| {
                sketch.ink.iter().filter(|&&ink| ink >= least).count() as f32 / sketch.ink.len() as f32
            };
            assert!(share(1) < 0.4, "{}", share(1));
            assert!(share(200) > 0.01, "{}", share(200));
        }
    }

    #[test]
    fn every_layout_looks_different_also_in_a_mirror() {
        let mut layouts: Vec<Layout> = all().into();
        layouts.extend(all().map(Layout::mirrored));
        let sketches: Vec<Sketch> = layouts.iter().map(|layout| render(layout, 210, 140)).collect();
        for (n, sketch) in sketches.iter().enumerate() {
            assert!(!sketches[n + 1..].contains(sketch), "layout {n} repeats");
        }
    }

    #[test]
    fn nothing_is_drawn_off_the_sheet() {
        for layout in all().into_iter().flat_map(|layout| [layout.clone(), layout.mirrored()]) {
            let sketch = render(&layout, 610, 390);
            let edge = |x: u32, y: u32| sketch.ink[(y * sketch.width + x) as usize];
            assert!((0..610).all(|x| edge(x, 0) == 0 && edge(x, 389) == 0));
            assert!((0..390).all(|y| edge(0, y) == 0 && edge(609, y) == 0));
        }
    }
}
