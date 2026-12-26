//! Which parts of a preview are blank: the paper, and the grey desk that AutoCAD
//! shows around a sheet.

pub(crate) type Colour = [u8; 3];

/// Channels this close are the same colour.
const ALIKE: u8 = 12;
/// The size of the grey square that each corner of a desk has. A drawn border is
/// only a line or two thick.
const CORNER: usize = 3;
/// The greys of a desk. Paper and model backgrounds are nearly white or nearly
/// black.
const DESK_GREYS: std::ops::RangeInclusive<u8> = 80..=200;
/// A sheet lying on a desk is white, or nearly.
const SHEET_WHITE: u8 = 230;
/// Colours are counted in sixteen levels per channel, so that a soft gradient
/// still adds up to one colour.
const LEVELS: usize = 16;

pub(crate) struct Background {
    pub(crate) paper: Colour,
    /// Marks the points of the desk. Empty when there is none.
    pub(crate) desk: Vec<bool>,
}

/// Reads the background of a picture whose rows are `width` points long.
pub(crate) fn of(colours: &[Colour], width: usize) -> Background {
    sheet_on_desk(colours, width)
        .unwrap_or_else(|| Background { paper: commonest(colours.iter().copied()), desk: Vec::new() })
}

/// How AutoCAD shows a layout: a sheet on a desk that reaches all four corners
/// and may well be larger than the sheet.
fn sheet_on_desk(colours: &[Colour], width: usize) -> Option<Background> {
    let height = colours.len() / width;
    if width.min(height) < CORNER {
        return None;
    }
    let grey = colours[0];
    let [r, g, b] = grey;
    let neutral = r.max(g).max(b) - r.min(g).min(b) <= ALIKE;
    let columns = (0..CORNER).chain(width - CORNER..width);
    let corners_are_grey = columns
        .flat_map(|x| (0..CORNER).chain(height - CORNER..height).map(move |y| y * width + x))
        .all(|at| alike(colours[at], grey));
    if !neutral || !DESK_GREYS.contains(&g) || !corners_are_grey {
        return None;
    }

    let desk = reached_from_edge(colours, width, grey);
    let sheet = colours.iter().zip(&desk).filter(|&(_, &on_desk)| !on_desk);
    let paper = commonest(sheet.map(|(&colour, _)| colour));
    paper.iter().all(|&channel| channel >= SHEET_WHITE).then_some(Background { paper, desk })
}

/// The points of one colour that are connected to the edge of the picture.
fn reached_from_edge(colours: &[Colour], width: usize, colour: Colour) -> Vec<bool> {
    let height = colours.len() / width;
    let mut reached = vec![false; colours.len()];
    let across = (0..width).flat_map(|x| [x, (height - 1) * width + x]);
    let down = (0..height).flat_map(|y| [y * width, y * width + width - 1]);
    let mut waiting: Vec<usize> = across.chain(down).collect();
    while let Some(at) = waiting.pop() {
        if reached[at] || !alike(colours[at], colour) {
            continue;
        }
        reached[at] = true;
        let (x, y) = (at % width, at / width);
        let neighbours = [
            (x > 0).then(|| at - 1),
            (x + 1 < width).then(|| at + 1),
            (y > 0).then(|| at - width),
            (y + 1 < height).then(|| at + width),
        ];
        waiting.extend(neighbours.into_iter().flatten());
    }
    reached
}

fn alike(one: Colour, other: Colour) -> bool {
    one.iter().zip(other).all(|(&a, b)| a.abs_diff(b) <= ALIKE)
}

/// The average of the most crowded group of colours, black if there is none.
fn commonest(colours: impl Iterator<Item = Colour> + Clone) -> Colour {
    let group = |colour: Colour| {
        colour.iter().fold(0, |group, &channel| group * LEVELS + usize::from(channel) * LEVELS / 256)
    };
    let mut counts = vec![0u64; LEVELS.pow(3)];
    for colour in colours.clone() {
        counts[group(colour)] += 1;
    }
    let (fullest, count) = counts.into_iter().enumerate().max_by_key(|&(_, count)| count).unwrap_or_default();
    let mut sum = [0u64; 3];
    for colour in colours.filter(|&colour| group(colour) == fullest) {
        for (total, channel) in sum.iter_mut().zip(colour) {
            *total += u64::from(channel);
        }
    }
    sum.map(|total| (total / count.max(1)) as u8)
}
