//! Lists the drawings in some folders and, if asked, saves one preview to look at.
//!
//! ```text
//! cargo run --release -p tete-drawings --example drawings -- [--out DIR] [--match WORDS] FOLDER...
//! ```
//!
//! `--out` writes the stored preview and the sketch made from it of the first
//! drawing that matches the words and has a preview.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use image::ExtendedColorType::{Rgb8, Rgba8};
use tete_core::{Drawing, Image, Sketch};
use tete_drawings::{Root, find, fit, matches, preview, sketch};

/// The colours of the prototype: paper, faint line, strong line.
const PAPER: [f32; 3] = [12.0, 27.0, 38.0];
const GLOW: [f32; 3] = [91.0, 155.0, 171.0];
const MOON: [f32; 3] = [236.0, 232.0, 212.0];

#[derive(Default)]
struct Options {
    folders: Vec<PathBuf>,
    out: Option<PathBuf>,
    words: String,
}

#[derive(Default)]
struct Tally {
    releases: u32,
    shown: u32,
    without: u32,
    failed: u32,
    total: Duration,
    slowest: Duration,
}

fn main() -> ExitCode {
    let Some(options) = options() else {
        eprintln!("usage: drawings [--out DIR] [--match WORDS] FOLDER...");
        return ExitCode::from(2);
    };
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn options() -> Option<Options> {
    let mut options = Options::default();
    let mut arguments = std::env::args_os().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--out") => options.out = Some(arguments.next()?.into()),
            Some("--match") => options.words = arguments.next()?.to_string_lossy().into_owned(),
            _ => options.folders.push(argument.into()),
        }
    }
    (!options.folders.is_empty()).then_some(options)
}

fn run(options: &Options) -> Result<(), Box<dyn Error>> {
    let roots: Vec<Root> =
        options.folders.iter().map(|path| Root { path: path.clone(), label: None, sample: false }).collect();
    let started = Instant::now();
    let mut drawings = Vec::new();
    find(&roots, &AtomicBool::new(false), &mut |batch| {
        drawings.extend(batch);
    });
    let search = started.elapsed();

    let mut tally = Tally::default();
    let mut out = options.out.as_deref();
    for drawing in &drawings {
        let image = read(drawing, &mut tally);
        if let (Some(folder), Some(image)) = (out, image)
            && matches(drawing, &options.words)
        {
            save(folder, drawing, &image)?;
            out = None;
        }
    }

    println!("{} drawings found in {search:.1?}", drawings.len());
    println!("release known: {}", tally.releases);
    println!("preview: {}, none stored: {}, could not be read: {}", tally.shown, tally.without, tally.failed);
    if let Ok(count @ 1..) = u32::try_from(drawings.len()) {
        println!("one preview: {:.1?} on average, {:.1?} at most", tally.total / count, tally.slowest);
    }
    Ok(())
}

/// Reads the preview of one drawing, and prints and counts what came of it.
fn read(drawing: &Drawing, tally: &mut Tally) -> Option<Image> {
    let started = Instant::now();
    let outcome = preview(&drawing.path, drawing.kind);
    let took = started.elapsed();
    tally.total += took;
    tally.slowest = tally.slowest.max(took);
    tally.releases += u32::from(drawing.release.is_some());
    let (image, note) = match outcome {
        Ok(Some(image)) => {
            tally.shown += 1;
            let size = format!("{}x{}", image.width, image.height);
            (Some(image), size)
        }
        Ok(None) => {
            tally.without += 1;
            (None, "no preview".to_owned())
        }
        Err(error) => {
            tally.failed += 1;
            (None, error.to_string())
        }
    };
    let release = drawing.release.map_or_else(|| "?".to_owned(), |year| year.to_string());
    println!(
        "{release:>4}  {note:<10}  {:>9} KB  +{}  {}  {}",
        drawing.bytes / 1024,
        drawing.backups,
        drawing.folder,
        drawing.name
    );
    image
}

fn save(folder: &Path, drawing: &Drawing, image: &Image) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(folder)?;
    let stem = drawing.path.file_stem().unwrap_or_default();
    let mut name = stem.to_os_string();
    name.push(".preview.png");
    image::save_buffer(folder.join(&name), &image.rgba, image.width, image.height, Rgba8)?;

    let started = Instant::now();
    let drawn: Sketch = fit(&sketch(image), 640, 480);
    let took = started.elapsed();
    let pixels: Vec<u8> = drawn.ink.iter().flat_map(|&ink| colour(ink)).collect();
    let mut name = stem.to_os_string();
    name.push(".sketch.png");
    let path = folder.join(&name);
    image::save_buffer(&path, &pixels, drawn.width, drawn.height, Rgb8)?;
    println!("wrote {} (sketched in {took:.1?})", path.display());
    Ok(())
}

fn colour(ink: u8) -> [u8; 3] {
    let t = f32::from(ink) / 255.0;
    let mix = |from: [f32; 3], to: [f32; 3], t: f32| {
        [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * t.clamp(0.0, 1.0))
    };
    let colour =
        if t < 0.5 { mix(PAPER, GLOW, t * 1.8) } else { mix(mix(PAPER, GLOW, 0.9), MOON, (t - 0.5) * 1.8) };
    colour.map(|channel| channel.round() as u8)
}
