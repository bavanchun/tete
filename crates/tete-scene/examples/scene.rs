//! Looks at the scene without a terminal.
//!
//! `--bench` measures the time and the changed cells per frame.
//! `--png <dir>` writes pictures of many situations into a folder.

use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tete_scene::{Scene, View, ball, digits};
use tete_ui::canvas::{DOTS_X, DOTS_Y};
use tete_ui::{Canvas, Glyph, Motion, Rgb, color};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--bench"] => bench(),
        ["--png", folder] => pictures(Path::new(folder))?,
        _ => println!("scene --bench | --png <dir>"),
    }
    Ok(())
}

/// Seconds between two values of the CPU load.
const PERIOD: f64 = 0.5;

#[derive(Clone, Copy)]
enum Load {
    Low,
    /// Mostly idle, with peaks.
    Spiky,
    High,
}

/// Invented values that are the same every time.
fn load(kind: Load, count: i32) -> Vec<f32> {
    let mut last = 14.0;
    (0..count)
        .map(|i| {
            let t = f64::from(i);
            let chance = ((t * 12.9898).sin() * 43_758.545_3 % 1.0).abs();
            let base = 13.0 + 5.0 * (t * 0.07).sin() + 4.0 * (t * 0.19 + 2.0).sin();
            let peak = if chance > 0.9 { 55.0 } else { 9.0 };
            last = (last * 0.55 + 0.45 * (base + chance * peak)).clamp(4.0, 88.0);
            let value = match kind {
                Load::Low => last * 0.25,
                Load::Spiky => last,
                Load::High => 70.0 + last * 0.5,
            };
            value as f32
        })
        .collect()
}

/// A PC that the scene shows.
struct Pc {
    score: Option<u8>,
    checked: f32,
    cpu: Vec<f32>,
    memory: f32,
}

impl Pc {
    fn new(score: impl Into<Option<u8>>, kind: Load, memory: f32) -> Self {
        Self { score: score.into(), checked: 0.5, cpu: load(kind, 2000), memory }
    }
}

/// The scene with a clock of its own.
struct Player {
    canvas: Canvas,
    motion: Motion,
    scene: Scene,
    now: f64,
    rows: i32,
}

impl Player {
    fn new(columns: i32, rows: i32) -> Self {
        Self {
            canvas: Canvas::new(columns, rows),
            motion: Motion::new(false),
            scene: Scene::default(),
            now: 0.0,
            rows,
        }
    }

    fn draw(&mut self, pc: &Pc) {
        /// Values that the app keeps.
        const KEPT: usize = 240;
        let arrived = (self.now / PERIOD + 1e-6).floor();
        let newest = (KEPT + arrived as usize).min(pc.cpu.len());
        self.motion.begin(self.now);
        self.canvas.clear(color::BG);
        let view = View {
            top: 0,
            rows: self.rows,
            score: pc.score,
            checked: pc.checked,
            cpu: &pc.cpu[newest - KEPT.min(newest)..newest],
            sample_age: (self.now - arrived * PERIOD).max(0.0),
            memory: pc.memory,
            lively: true,
            visible: true,
        };
        self.scene.draw(&mut self.canvas, &mut self.motion, &view);
    }

    /// Draws every booked frame up to the time `until`.
    fn play(&mut self, pc: &Pc, until: f64) {
        while self.now < until {
            self.now = self.next(until);
            self.draw(pc);
        }
    }

    /// The next frame that the app would draw.
    fn next(&self, until: f64) -> f64 {
        let value = ((self.now / PERIOD + 1e-6).floor() + 1.0) * PERIOD;
        self.motion.wake().unwrap_or(until).min(value).min(until)
    }

    fn picture(&self) -> Picture {
        Picture::of(&self.canvas)
    }
}

fn changed(a: &Canvas, b: &Canvas) -> usize {
    let cells = (0..a.height()).flat_map(|y| (0..a.width()).map(move |x| (x, y)));
    let dots = |canvas: &Canvas, x, y| {
        canvas.tile(x, y).copied().filter(|_| canvas.cell(x, y).is_some_and(|cell| cell.glyph == Glyph::Dots))
    };
    cells.filter(|&(x, y)| a.cell(x, y) != b.cell(x, y) || dots(a, x, y) != dots(b, x, y)).count()
}

fn bench() {
    println!(
        "{:<34}{:>10}{:>10}{:>14}{:>10}{:>12}",
        "", "mean ms", "p95 ms", "cells/frame", "frames/s", "cells/s"
    );
    for (columns, rows) in [(120, 16), (80, 10), (200, 24)] {
        for (name, from, to) in
            [("quiet", 68, 68), ("moon changing, then quiet", 20, 90), ("full moon, pangolin", 100, 100)]
        {
            let start = Pc::new(from, Load::Spiky, 0.72);
            let pc = Pc::new(to, Load::Spiky, 0.72);
            for (pace, booked) in [("60 fps", false), ("as booked", true)] {
                let mut player = Player::new(columns, rows);
                let begin = if from == 100 { 1.0 } else { 2.0 };
                player.play(&start, begin);
                let label = format!("{columns} x {rows} {name}, {pace}");
                measure(&label, &mut player, &pc, booked);
            }
        }
    }
    let mut canvas = Canvas::new(40, 5);
    let started = Instant::now();
    const TURNS: i32 = 16_000;
    for i in 0..TURNS {
        ball(&mut canvas, 40.0, 0, i as f32 / 16.0);
    }
    println!("ball: {:.4} ms", started.elapsed().as_secs_f64() * 1000.0 / f64::from(TURNS));
}

fn measure(label: &str, player: &mut Player, pc: &Pc, booked: bool) {
    const SECONDS: f64 = 20.0;
    let until = player.now + SECONDS;
    let (mut times, mut cells) = (Vec::new(), 0);
    while player.now < until - 1e-6 {
        let before = player.canvas.clone();
        player.now = if booked { player.next(until) } else { player.now + 1.0 / 60.0 };
        let started = Instant::now();
        player.draw(pc);
        times.push(started.elapsed().as_secs_f64() * 1000.0);
        cells += changed(&before, &player.canvas);
    }
    times.sort_by(f64::total_cmp);
    let frames = times.len() as f64;
    println!(
        "{label:<44}{:>7.3}{:>9.3}{:>9.0}{:>9.1}{:>9.0}",
        times.iter().sum::<f64>() / frames,
        times[times.len() * 95 / 100],
        cells as f64 / frames,
        frames / SECONDS,
        cells as f64 / SECONDS,
    );
}

/// Dots, to be saved as a file.
struct Picture {
    width: i32,
    height: i32,
    dots: Vec<Rgb>,
}

impl Picture {
    fn new(width: i32, height: i32) -> Self {
        Self { width, height, dots: vec![color::PANEL; (width * height) as usize] }
    }

    fn of(canvas: &Canvas) -> Self {
        let mut picture = Self::new(canvas.width() * DOTS_X, canvas.height() * DOTS_Y);
        for y in 0..picture.height {
            for x in 0..picture.width {
                let at = (x / DOTS_X, y / DOTS_Y);
                let (Some(cell), Some(tile)) = (canvas.cell(at.0, at.1), canvas.tile(at.0, at.1)) else {
                    continue;
                };
                let dot = (y % DOTS_Y * DOTS_X + x % DOTS_X) as usize;
                let color = if cell.glyph == Glyph::Dots { tile[dot] } else { cell.bg };
                picture.dots[(y * picture.width + x) as usize] = color;
            }
        }
        picture
    }

    fn crop(&self, x: i32, y: i32, width: i32, height: i32) -> Self {
        let mut part = Self::new(width, height);
        part.paste(self, -x, -y);
        part
    }

    fn paste(&mut self, other: &Self, x: i32, y: i32) {
        for (j, i) in (0..other.height).flat_map(|j| (0..other.width).map(move |i| (j, i))) {
            if (0..self.width).contains(&(x + i)) && (0..self.height).contains(&(y + j)) {
                self.dots[((y + j) * self.width + x + i) as usize] =
                    other.dots[(j * other.width + i) as usize];
            }
        }
    }

    /// Several pictures of the same size in a grid.
    fn sheet(pictures: &[Self], columns: i32) -> Self {
        const GAP: i32 = 2;
        let (width, height) = pictures.first().map_or((0, 0), |p| (p.width + GAP, p.height + GAP));
        let rows = (pictures.len() as i32 + columns - 1) / columns;
        let mut sheet = Self::new(columns * width, rows * height);
        for (i, picture) in (0..).zip(pictures) {
            sheet.paste(picture, i % columns * width, i / columns * height);
        }
        sheet
    }

    fn save(&self, path: PathBuf) -> Result<(), Box<dyn Error>> {
        /// Pixels per dot.
        const ZOOM: i32 = 5;
        let (width, height) = (self.width * ZOOM, self.height * ZOOM);
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let pixels: Vec<u8> = (0..width * height)
            .map(|i| self.dots[(i / width / ZOOM * self.width + i % width / ZOOM) as usize])
            .flat_map(|Rgb(r, g, b)| [r, g, b])
            .collect();
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&pixels)?;
        writer.finish()?;
        Ok(())
    }
}

fn pictures(folder: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(folder)?;
    let save = |picture: &Picture, name: &str| picture.save(folder.join(format!("{name}.png")));

    for (columns, rows) in [(120, 16), (80, 10), (200, 24)] {
        let shot = |pc: &Pc| {
            let mut player = Player::new(columns, rows);
            player.play(pc, if pc.score == Some(100) { 14.0 } else { 8.0 });
            if let Some(score) = player.scene.shown_score() {
                digits(&mut player.canvas, 4, 1, &score.to_string());
            }
            player.picture()
        };
        let size = format!("{columns}x{rows}");
        for score in [Some(100), Some(86), Some(62), Some(35), None] {
            let name = score.map_or("checking".to_owned(), |score| format!("score-{score}"));
            save(&shot(&Pc::new(score, Load::Spiky, 0.72)), &format!("{size}-{name}"))?;
        }
        let loads = [Load::Low, Load::Spiky, Load::High].map(|kind| shot(&Pc::new(72, kind, 0.55)));
        save(&Picture::sheet(&loads, 1), &format!("{size}-loads"))?;
        let levels = [0.3, 0.7, 0.95].map(|memory| shot(&Pc::new(72, Load::Spiky, memory)));
        save(&Picture::sheet(&levels, 1), &format!("{size}-memory"))?;
    }

    save(&walk(), "walk")?;
    save(&coming(), "coming")?;
    save(&rest(), "rest")?;
    save(&moon_strip(), "moon")?;
    save(&water_strip(), "water")?;
    save(&start_strip(), "start")?;

    let turns: Vec<_> = (0..16)
        .map(|frame| {
            let mut canvas = Canvas::new(12, 6);
            canvas.clear(color::PANEL);
            ball(&mut canvas, 12.0, 2, frame as f32 / 16.0);
            Picture::of(&canvas)
        })
        .collect();
    save(&Picture::sheet(&turns, 8), "ball")?;

    let mut canvas = Canvas::new(72, 4);
    digits(&mut canvas, 1, 0, "0123456789");
    save(&Picture::of(&canvas), "digits")
}

fn healthy() -> Pc {
    Pc::new(100, Load::Spiky, 0.72)
}

/// When the moon is full and the pangolin sets out.
const SET_OUT: f64 = 1.4;
const SECONDS_PER_DOT: f64 = 5.2 / 64.0;

/// Two strides of the walk, dot by dot.
fn walk() -> Picture {
    let (mut player, pc) = (Player::new(120, 16), healthy());
    let steps: Vec<_> = (0..16)
        .map(|i| {
            player.play(&pc, SET_OUT + (f64::from(40 + i) + 0.5) * SECONDS_PER_DOT);
            player.picture().crop(80, 26, 58, 22)
        })
        .collect();
    Picture::sheet(&steps, 4)
}

/// Out from behind the house.
fn coming() -> Picture {
    let (mut player, pc) = (Player::new(120, 16), healthy());
    let frames: Vec<_> = (0..12)
        .map(|i| {
            player.play(&pc, SET_OUT + (f64::from(i * 4) + 0.5) * SECONDS_PER_DOT);
            player.picture().crop(44, 22, 70, 28)
        })
        .collect();
    Picture::sheet(&frames, 4)
}

fn rest() -> Picture {
    let (mut player, pc) = (Player::new(120, 16), healthy());
    let arrived = SET_OUT + 88.0 * SECONDS_PER_DOT;
    let poses = [0.5, 2.5, 4.5, 6.4, 6.6, 7.0].map(|later| {
        player.play(&pc, arrived + later);
        player.picture().crop(115, 0, 58, 50)
    });
    Picture::sheet(&poses, 3)
}
fn moon_strip() -> Picture {
    let mut player = Player::new(120, 16);
    player.play(&Pc::new(20, Load::Low, 0.72), 2.0);
    let full = Pc::new(99, Load::Low, 0.72);
    let phases: Vec<_> = (0..12)
        .map(|i| {
            player.play(&full, 2.1 + f64::from(i) * 0.1);
            player.picture().crop(120, 0, 48, 64)
        })
        .collect();
    Picture::sheet(&phases, 6)
}

fn water_strip() -> Picture {
    let (mut player, pc) = (Player::new(120, 16), Pc::new(86, Load::Spiky, 0.72));
    let beats: Vec<_> = (0..6)
        .map(|i| {
            player.play(&pc, 5.0 + f64::from(i) / 3.0);
            player.picture().crop(40, 38, 150, 26)
        })
        .collect();
    Picture::sheet(&beats, 1)
}

/// From an empty history to a finished check.
fn start_strip() -> Picture {
    let mut player = Player::new(120, 16);
    let mut frames = Vec::new();
    for i in 0..6 {
        let checked = i as f32 / 5.0;
        let pc = Pc { checked, cpu: load(Load::Spiky, i * 8), ..Pc::new(None, Load::Low, 0.72) };
        player.play(&pc, f64::from(i) + 1.0);
        frames.push(player.picture());
    }
    Picture::sheet(&frames, 2)
}
