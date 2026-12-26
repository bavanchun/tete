//! Turns a canvas into a picture, the way a terminal would show it.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

use ab_glyph::{Font, FontVec, ScaleFont, point};
use tete_ui::canvas::{DOTS_X, DOTS_Y};
use tete_ui::{Canvas, Glyph, Rgb};

use super::Failure;

/// Pixels of one cell.
const W: i32 = 10;
const H: i32 = 20;
/// Where letters stand, from the top of a cell.
const BASE: f32 = 15.0;

/// Regular and bold, the most wanted first. Nothing is copied from them.
const FONTS: [[&str; 2]; 3] = [
    ["CascadiaMono.ttf", "CascadiaMono.ttf"],
    ["JetBrainsMonoNLNerdFontMono-Regular.ttf", "JetBrainsMonoNLNerdFontMono-Bold.ttf"],
    ["consola.ttf", "consolab.ttf"],
];

pub struct Painter {
    regular: FontVec,
    bold: FontVec,
    size: f32,
}

struct Pixels {
    width: i32,
    height: i32,
    rgb: Vec<u8>,
}

impl Pixels {
    fn set(&mut self, x: i32, y: i32, color: Rgb) {
        if (0..self.width).contains(&x) && (0..self.height).contains(&y) {
            let at = ((y * self.width + x) * 3) as usize;
            self.rgb[at..at + 3].copy_from_slice(&[color.0, color.1, color.2]);
        }
    }

    fn get(&self, x: i32, y: i32) -> Rgb {
        let at = ((y * self.width + x) * 3) as usize;
        Rgb(self.rgb[at], self.rgb[at + 1], self.rgb[at + 2])
    }

    fn fill(&mut self, (x, y): (i32, i32), (w, h): (i32, i32), color: Rgb) {
        for j in y..y + h {
            for i in x..x + w {
                self.set(i, j, color);
            }
        }
    }
}

impl Painter {
    pub fn new() -> Result<Self, Failure> {
        let load = |name: &str| -> Option<FontVec> {
            let bytes = fs::read(Path::new(r"C:\Windows\Fonts").join(name)).ok()?;
            FontVec::try_from_vec(bytes).ok()
        };
        let found = FONTS.iter().find_map(|[regular, bold]| Some((load(regular)?, load(bold)?)));
        let (regular, bold) = found.ok_or("None of the known fonts is installed")?;
        // As large as the cells allow.
        let advance = regular.as_scaled(100.0).h_advance(regular.glyph_id('0'));
        let size = 100.0 * W as f32 / advance;
        Ok(Self { regular, bold, size })
    }

    pub fn save(&self, canvas: &Canvas, file: &Path) -> Result<(), Failure> {
        let (width, height) = (canvas.width() * W, canvas.height() * H);
        let mut pixels = Pixels { width, height, rgb: vec![0; (width * height * 3) as usize] };
        for y in 0..canvas.height() {
            for x in 0..canvas.width() {
                self.background(canvas, &mut pixels, x, y);
            }
        }
        for y in 0..canvas.height() {
            for x in 0..canvas.width() {
                if let Some(cell) = canvas.cell(x, y)
                    && let Glyph::Char(c) = cell.glyph
                {
                    self.char(&mut pixels, (x * W, y * H), c, cell.fg, cell.bold);
                }
            }
        }
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(file)?), width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.write_header()?.write_image_data(&pixels.rgb)?;
        Ok(())
    }

    fn background(&self, canvas: &Canvas, pixels: &mut Pixels, x: i32, y: i32) {
        let (Some(cell), Some(tile)) = (canvas.cell(x, y), canvas.tile(x, y)) else { return };
        let (left, top) = (x * W, y * H);
        match cell.glyph {
            Glyph::Dots => {
                let (w, h) = (W / DOTS_X, H / DOTS_Y);
                for (i, &dot) in (0..).zip(tile) {
                    pixels.fill((left + i % DOTS_X * w, top + i / DOTS_X * h), (w, h), dot);
                }
            }
            Glyph::Picture => {
                let Some(placed) = canvas.picture() else { return };
                for j in 0..H {
                    for i in 0..W {
                        let from = (left + i - placed.area.x * W, top + j - placed.area.y * H);
                        pixels.set(left + i, top + j, placed.raster.color(from.0 as u32, from.1 as u32));
                    }
                }
            }
            Glyph::Char(_) | Glyph::Tail => pixels.fill((left, top), (W, H), cell.bg),
        }
    }

    fn char(&self, pixels: &mut Pixels, (x, y): (i32, i32), c: char, ink: Rgb, bold: bool) {
        if c == ' ' || block(pixels, (x, y), c, ink) {
            return;
        }
        let font = if bold { &self.bold } else { &self.regular };
        let glyph = font.glyph_id(c).with_scale_and_position(self.size, point(x as f32, y as f32 + BASE));
        let Some(outline) = font.outline_glyph(glyph) else { return };
        let bounds = outline.px_bounds();
        outline.draw(|i, j, cover| {
            let (i, j) = (bounds.min.x as i32 + i as i32, bounds.min.y as i32 + j as i32);
            if (0..pixels.width).contains(&i) && (0..pixels.height).contains(&j) {
                let under = pixels.get(i, j);
                pixels.set(i, j, under.mix(ink, cover.min(1.0)));
            }
        });
    }
}

/// Terminals draw these themselves, so that they join without gaps.
fn block(pixels: &mut Pixels, (x, y): (i32, i32), c: char, ink: Rgb) -> bool {
    let middle = y + H / 2;
    match c {
        '▂' => pixels.fill((x, y + H * 3 / 4), (W, H / 4), ink),
        '▄' => pixels.fill((x, middle), (W, H / 2), ink),
        '█' => pixels.fill((x, y), (W, H), ink),
        '▌' => pixels.fill((x, y), (W / 2, H), ink),
        '▏' => pixels.fill((x, y), (1, H), ink),
        '─' => pixels.fill((x, middle), (W, 1), ink),
        '━' => pixels.fill((x, middle - 1), (W, 3), ink),
        '╸' => pixels.fill((x, middle - 1), (W / 2, 3), ink),
        '│' => pixels.fill((x + W / 2, y), (1, H), ink),
        _ => return false,
    }
    true
}
