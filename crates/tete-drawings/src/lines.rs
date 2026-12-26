//! Turning a preview into line work: how much ink there is at each point,
//! whatever colour the paper and the lines had.

use tete_core::{Image, Sketch};

use crate::background::{self, Colour};

/// Lightness differences are stretched a little.
const CONTRAST: f32 = 1.05;
/// Coloured lines count even when they are as light as the paper.
const SATURATION: f32 = 0.35;
/// Differences too small to see are paper.
const FAINTEST: f32 = 0.02;
/// Below this a point is still margin when cropping.
const MARGIN: f32 = 0.12;
/// Lifts faint lines.
const GAMMA: f32 = 0.85;

/// Crops the empty margin and turns the picture into line work.
///
/// A picture whose buffer does not match its size gives an empty sketch.
pub fn sketch(image: &Image) -> Sketch {
    let (width, height) = (image.width as usize, image.height as usize);
    let expected = width.checked_mul(height).and_then(|n| n.checked_mul(4));
    if width == 0 || height == 0 || expected != Some(image.rgba.len()) {
        return Sketch { width: 0, height: 0, ink: Vec::new() };
    }
    let (pixels, _) = image.rgba.as_chunks::<4>();
    let colours: Vec<Colour> = pixels.iter().map(on_white).collect();
    let blank = background::of(&colours, width);
    let mut ink: Vec<f32> = colours.iter().map(|&c| strength(c, blank.paper)).collect();
    for (ink, &on_desk) in ink.iter_mut().zip(&blank.desk) {
        if on_desk {
            *ink = 0.0;
        }
    }
    crop(&ink, width)
}

fn on_white(&[r, g, b, alpha]: &[u8; 4]) -> Colour {
    let alpha = u32::from(alpha);
    [r, g, b].map(|c| ((u32::from(c) * alpha + 255 * (255 - alpha) + 127) / 255) as u8)
}

fn strength(colour: Colour, paper: Colour) -> f32 {
    let contrast = (lightness(colour) - lightness(paper)).abs();
    // Only colour that the paper does not have itself: cream paper is blank.
    let tint = (saturation(colour) - saturation(paper)).max(0.0);
    let ink = (contrast * CONTRAST + tint * SATURATION).min(1.0);
    if ink < FAINTEST { 0.0 } else { ink }
}

fn lightness(colour: Colour) -> f32 {
    let [r, g, b] = colour.map(f32::from);
    (0.3 * r + 0.59 * g + 0.11 * b) / 255.0
}

fn saturation([r, g, b]: Colour) -> f32 {
    f32::from(r.max(g).max(b) - r.min(g).min(b)) / 255.0
}

/// Keeps the smallest rectangle that holds everything drawn, or the whole
/// picture if nothing is.
fn crop(ink: &[f32], width: usize) -> Sketch {
    let height = ink.len() / width;
    let drawn = |x: usize, y: usize| ink[y * width + x] > MARGIN;
    let columns = || (0..width).filter(|&x| (0..height).any(|y| drawn(x, y)));
    let rows = || (0..height).filter(|&y| (0..width).any(|x| drawn(x, y)));
    let left = columns().next().unwrap_or(0);
    let right = columns().next_back().unwrap_or(width - 1);
    let top = rows().next().unwrap_or(0);
    let bottom = rows().next_back().unwrap_or(height - 1);
    let cropped = (top..=bottom)
        .flat_map(|y| &ink[y * width + left..=y * width + right])
        .map(|&t| (t.powf(GAMMA) * 255.0).round() as u8)
        .collect();
    Sketch { width: (right - left + 1) as u32, height: (bottom - top + 1) as u32, ink: cropped }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [u8; 4] = [255; 4];
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const GREY: [u8; 4] = [170, 170, 170, 255];
    const CREAM: [u8; 4] = [255, 252, 240, 255];
    const CLEAR: [u8; 4] = [0; 4];

    /// A picture of one colour with a few points of another.
    fn picture(paper: [u8; 4], line: [u8; 4], points: &[(u32, u32)]) -> Image {
        let (width, height) = (20, 16);
        let mut image = Image { width, height, rgba: paper.repeat((width * height) as usize) };
        for &point in points {
            put(&mut image, point, line);
        }
        image
    }

    fn put(image: &mut Image, (x, y): (u32, u32), colour: [u8; 4]) {
        let at = ((y * image.width + x) * 4) as usize;
        image.rgba[at..at + 4].copy_from_slice(&colour);
    }

    /// The outline of the rectangle that lies `inset` points inside the edge.
    fn outline(inset: u32) -> Vec<(u32, u32)> {
        let (right, bottom) = (19 - inset, 15 - inset);
        let across = (inset..=right).flat_map(|x| [(x, inset), (x, bottom)]);
        let down = (inset..=bottom).flat_map(|y| [(inset, y), (right, y)]);
        across.chain(down).collect()
    }

    #[test]
    fn crops_to_what_is_drawn() {
        let drawn = sketch(&picture(WHITE, BLACK, &[(4, 3), (7, 6)]));
        assert_eq!((drawn.width, drawn.height), (4, 4));
        assert_eq!(drawn.ink[0], 255);
        assert_eq!(drawn.ink[1], 0);
        assert_eq!(drawn.ink[15], 255);
    }

    #[test]
    fn paper_colour_does_not_matter() {
        let on_dark = sketch(&picture(BLACK, WHITE, &[(4, 3), (7, 6)]));
        let on_light = sketch(&picture(WHITE, BLACK, &[(4, 3), (7, 6)]));
        assert_eq!(on_dark, on_light);
    }

    #[test]
    fn a_border_near_the_corner_is_not_taken_for_paper() {
        for inset in [0, 2] {
            let drawn = sketch(&picture(WHITE, BLACK, &outline(inset)));
            assert_eq!(drawn.width, 20 - 2 * inset, "inset {inset}");
            assert_eq!(drawn.ink[0], 255);
            assert_eq!(drawn.ink[drawn.width as usize + 1], 0);
        }
    }

    #[test]
    fn the_desk_around_a_sheet_is_blank() {
        let mut image = picture(WHITE, BLACK, &[(8, 7), (11, 9)]);
        for inset in 0..4 {
            for point in outline(inset) {
                put(&mut image, point, GREY);
            }
        }
        let drawn = sketch(&image);
        assert_eq!((drawn.width, drawn.height), (4, 3));
        assert_eq!(drawn.ink.iter().filter(|&&ink| ink > 0).count(), 2);
    }

    #[test]
    fn a_desk_may_show_only_at_the_sides() {
        let mut image = picture(WHITE, BLACK, &[(8, 7), (11, 9)]);
        for x in [0, 1, 2, 3, 16, 17, 18, 19] {
            for y in 0..16 {
                put(&mut image, (x, y), GREY);
            }
        }
        let drawn = sketch(&image);
        assert_eq!((drawn.width, drawn.height), (4, 3));
    }

    #[test]
    fn a_plain_grey_picture_is_not_taken_for_a_desk() {
        let drawn = sketch(&picture(GREY, BLACK, &[(4, 3), (7, 6)]));
        assert_eq!((drawn.width, drawn.height), (4, 4));
        assert_eq!(drawn.ink.iter().filter(|&&ink| ink > 0).count(), 2);
    }

    #[test]
    fn tinted_paper_leaves_no_veil() {
        let drawn = sketch(&picture(CREAM, BLACK, &[(4, 3), (7, 6)]));
        assert_eq!(drawn.ink.iter().filter(|&&ink| ink > 0).count(), 2);
    }

    #[test]
    fn transparency_is_white_paper() {
        let drawn = sketch(&picture(CLEAR, BLACK, &[(4, 3)]));
        assert_eq!((drawn.width, drawn.height, drawn.ink[0]), (1, 1, 255));
    }

    #[test]
    fn an_empty_page_keeps_its_size() {
        let empty = sketch(&picture(WHITE, WHITE, &[]));
        assert_eq!((empty.width, empty.height), (20, 16));
        assert!(empty.ink.iter().all(|&ink| ink == 0));
    }

    #[test]
    fn tiny_and_inconsistent_pictures_are_safe() {
        let dot = Image { width: 1, height: 1, rgba: BLACK.to_vec() };
        assert_eq!(sketch(&dot).ink, [0]);
        for (width, height) in [(0, 0), (3, 3), (u32::MAX, u32::MAX)] {
            let wrong = Image { width, height, rgba: vec![0; 4] };
            assert!(sketch(&wrong).ink.is_empty());
        }
    }
}
