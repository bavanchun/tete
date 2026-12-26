//! The pangolin rolled into a ball.
//!
//! Four drawings, 22.5° apart. Each one turned by 90° three more times makes
//! the 16 frames. The light stays where it is while the ball turns, so the
//! drawings only hold lines, and every scale gets its colour from where it is.

use tete_ui::{Canvas, Rgb};

const SIZE: usize = 20;
const DOTS: usize = SIZE * SIZE;
const FRAMES: i32 = 16;

const OUTLINE: Rgb = Rgb::hex(0x0b1a22);
const TAIL: Rgb = Rgb::hex(0xc9a67a);
const TAIL_GAP: Rgb = Rgb::hex(0x8f7350);
/// Scales from the shaded side to the lit one.
const SCALES: [Rgb; 4] = [Rgb::hex(0x3b5560), Rgb::hex(0x6f8f97), Rgb::hex(0xa9c0c0), Rgb::hex(0xece8d4)];
const GAP: Rgb = SCALES[0];
const GLINT: Rgb = SCALES[3];

/// `k` outline, `#` gap between scales, `o` scale, `t` tail, `n` gap on the tail.
const DRAWINGS: [[&[u8; SIZE]; SIZE]; 4] = [
    [
        b".......kkkkkk.......",
        b".....kkoooo#okk.....",
        b"...kkoooooo#oookk...",
        b"..kooooooo##oooook..",
        b"..ko####o#oo#oo##k..",
        b".knkoooo#oooo##oook.",
        b".knnkooo#ooooo#oook.",
        b"knnnkooo#oooo#oooook",
        b"ktttkoo#o##o#o#ooook",
        b"ktttko#oooo#ooo#oook",
        b"ktttko#oooookooo##ok",
        b"ktttnkoooooktkoo#o#k",
        b"knnnttkoookttko#oook",
        b".kntttkkkktnnk##ook.",
        b".kttttnttnttnkoo#ok.",
        b"..kttnnttnttkooook..",
        b"..kknnnttnnkoooook..",
        b"...kkkkktnkooookk...",
        b".....kkkkkoookk.....",
        b".......kkkkkk.......",
    ],
    [
        b".......kkkkkk.......",
        b".....kko#ooookk.....",
        b"...kkooo#ooooookk...",
        b"..knnko##ooooo#ook..",
        b"..knnnkoo#o###oook..",
        b".ktnnkoooo#ooo#oook.",
        b".ktttkooo#ooooo#ook.",
        b"kttttkoo##ooooo###ok",
        b"ktttkoo#oo#ooo#ooook",
        b"knnnnk#oooo###oooook",
        b"kntttkooooo#oo#ooook",
        b"kttttkoooookooo#oook",
        b"kttttnkkkkktkooo#ook",
        b".ktnnttnttttkoo#o#k.",
        b".knntttnttnnko#oook.",
        b"..kktttnttnko#oook..",
        b"..kkkknnkkkoo#oook..",
        b"...kkkkkooooo#okk...",
        b".....kkooooookk.....",
        b".......kkkkkk.......",
    ],
    [
        b".......kkkkkk.......",
        b".....kknkooo#kk.....",
        b"...kknnnkoo#oookk...",
        b"..ktttnnk##ooooook..",
        b"..kttttkooo#oooook..",
        b".kntttkooooo###o#ok.",
        b".knntkooooo#ooo#ook.",
        b"kttttk#####oooo#oook",
        b"kttttkoooo#ooooo#ook",
        b"kttttkooooo#ooo##ook",
        b"knnnnkooooo####oo#ok",
        b"knnnttkoookooo#ooo#k",
        b"kkntttnkkktkoo#ooook",
        b".kkttnttnttkoo#oook.",
        b".kkknnttnnkoo#ooook.",
        b"..kokkktnko##o#ook..",
        b"..kooookkoo#ooo#ok..",
        b"...kkoooooo#oookk...",
        b".....kkooo#ookk.....",
        b".......kkkkkk.......",
    ],
    [
        b".......kkkkkk.......",
        b".....kktnnnnkkk.....",
        b"...kkttttnnkoookk...",
        b"..knnttttnkooo#ook..",
        b"..ktnnttkkooo#oook..",
        b".kttttnk#oooo#ooook.",
        b".kttttkoo#ooo#ooook.",
        b"kkntttkooo#o#o##oo#k",
        b"kknnnkooooo#oooo##ok",
        b"kkttttkoooo#oooo#ook",
        b"kkttttkoooo#oooo#ook",
        b"kkttnntkkk#o#oo#oook",
        b"kkknnttnttkoo##o#ook",
        b".koktttnttkoo#ooo#k.",
        b".kookknnkkooo#ooook.",
        b"..koookk##oo#ooook..",
        b"..kooooo#o###ooook..",
        b"...kkooo#oooo#okk...",
        b".....kk#oooookk.....",
        b".......kkkkkk.......",
    ],
];

pub fn draw(canvas: &mut Canvas, x: f32, y: i32, turn: f32) {
    let size = SIZE as i32;
    let left = (x - size as f32 / 2.0 + 0.5).floor() as i32;
    let frame = ((turn.fract() * FRAMES as f32).round() as i32).rem_euclid(FRAMES);
    let dots = paint(&turned(frame as usize));
    canvas.dots(left, y, size, size, |i, j, _| dots[(j * size + i) as usize]);
}

type Lines = [u8; DOTS];

/// The lines of one of the 16 frames.
fn turned(frame: usize) -> Lines {
    let drawing = &DRAWINGS[frame % DRAWINGS.len()];
    std::array::from_fn(|at| {
        let quarters = frame / DRAWINGS.len();
        let (row, column) =
            (0..quarters).fold((at / SIZE, at % SIZE), |(row, column), _| (SIZE - 1 - column, row));
        drawing[row][column]
    })
}

/// The light comes from the top left.
fn light(at: usize) -> f64 {
    let middle = (SIZE as f64 - 1.0) / 2.0;
    0.62 * (middle - (at % SIZE) as f64) + 0.78 * (middle - (at / SIZE) as f64)
}

const BESIDE: [isize; 4] = [-1, 1, -(SIZE as isize), SIZE as isize];
const AROUND: [isize; 8] = {
    let row = SIZE as isize;
    [-1, 1, -row, row, -row - 1, 1 - row, row - 1, row + 1]
};

/// The positions next to `at`. The corners of the drawing are empty, so a step
/// over the edge of a row never finds anything.
fn near(at: usize, steps: &[isize]) -> impl Iterator<Item = usize> {
    steps.iter().filter_map(move |&step| at.checked_add_signed(step).filter(|&next| next < DOTS))
}

fn paint(lines: &Lines) -> [Option<Rgb>; DOTS] {
    let scales = shade_scales(lines);
    let first: [Option<Rgb>; DOTS] = std::array::from_fn(|at| match lines[at] {
        b'k' => Some(OUTLINE),
        b'o' => scales[at],
        // A gap next to the darkest scales would vanish.
        b'#' => Some(if near(at, &BESIDE).any(|n| scales[n] == Some(SCALES[0])) { OUTLINE } else { GAP }),
        b'n' => Some(TAIL_GAP),
        b't' => Some(shade_tail(lines, at)),
        _ => None,
    });
    without_lone_dots(lines, &first)
}

/// Every scale gets one flat colour, by the light on its middle.
fn shade_scales(lines: &Lines) -> [Option<Rgb>; DOTS] {
    let mut colors = [None; DOTS];
    let mut scale = [0; DOTS];
    for start in 0..DOTS {
        if lines[start] != b'o' || colors[start].is_some() {
            continue;
        }
        let (mut found, mut next) = (1, 0);
        scale[0] = start;
        while next < found {
            for n in near(scale[next], &BESIDE) {
                if lines[n] == b'o' && !scale[..found].contains(&n) {
                    scale[found] = n;
                    found += 1;
                }
            }
            next += 1;
        }
        let scale = &scale[..found];
        let light = scale.iter().map(|&at| light(at)).sum::<f64>() / found as f64;
        let tone = [-5.6, -0.6, 4.4].iter().filter(|&&step| light > step).count();
        for &at in scale {
            colors[at] = Some(SCALES[tone]);
        }
    }
    colors
}

fn shade_tail(lines: &Lines, at: usize) -> Rgb {
    let on_edge = near(at, &[-1, -(SIZE as isize)]).any(|n| lines[n] == b'k');
    match light(at) {
        light if light > 1.5 && on_edge => GLINT,
        light if light < -6.5 => TAIL_GAP,
        _ => TAIL,
    }
}

/// Dots without a neighbour of their colour look like dirt.
fn without_lone_dots(lines: &Lines, dots: &[Option<Rgb>; DOTS]) -> [Option<Rgb>; DOTS] {
    let glint = |at: usize| lines[at] == b't' && dots[at] == Some(GLINT);
    let joined: [Option<Rgb>; DOTS] = std::array::from_fn(|at| {
        let alone = glint(at) && !near(at, &BESIDE).any(glint);
        if alone { Some(TAIL) } else { dots[at] }
    });
    std::array::from_fn(|at| {
        let color = joined[at];
        let alone = !near(at, &AROUND).any(|n| joined[n] == color);
        match lines[at] {
            b'#' if alone && color == Some(GAP) => Some(OUTLINE),
            b't' if alone && color == Some(TAIL) => Some(GLINT),
            _ => color,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(turn: f32) -> Canvas {
        let mut canvas = Canvas::new(10, 5);
        draw(&mut canvas, 10.0, 0, turn);
        canvas
    }

    fn same(a: &Canvas, b: &Canvas) -> bool {
        (0..50).all(|i| {
            a.cell(i % 10, i / 10) == b.cell(i % 10, i / 10)
                && a.tile(i % 10, i / 10) == b.tile(i % 10, i / 10)
        })
    }

    #[test]
    fn sixteen_frames_make_a_revolution() {
        let frames: Vec<_> = (0..16).map(|i| picture(i as f32 / 16.0)).collect();
        for i in 1..16 {
            assert!(!same(&frames[i], &frames[i - 1]), "{i}");
        }
        assert!(same(&picture(3.0), &frames[0]));
        assert!(same(&picture(-0.25), &frames[12]));
    }

    #[test]
    fn every_drawing_is_round() {
        for frame in 0..16 {
            let lines = turned(frame);
            for (at, &line) in lines.iter().enumerate() {
                assert_eq!(
                    line == b'.',
                    DRAWINGS[0][at / SIZE][at % SIZE] == b'.',
                    "frame {frame}, dot {at}"
                );
            }
        }
    }
}
