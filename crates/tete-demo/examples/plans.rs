//! Saves the preview of every drawing of the invented PC as a picture, coloured
//! the way the program shows it.
//!
//! `cargo run -p tete-demo --example plans -- <folder>`

use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use tete_app::{Cmd, Msg};
use tete_core::{Drawing, Sketch};
use tete_demo::Demo;

const SIZES: [(u32, u32); 2] = [(420, 280), (900, 580)];
const PATIENCE: Duration = Duration::from_secs(60);

const PAPER: [u8; 3] = [0x0c, 0x1b, 0x26];
const GLOW: [u8; 3] = [0x5b, 0x9b, 0xab];
const MOON: [u8; 3] = [0xec, 0xe8, 0xd4];

fn main() -> Result<(), Box<dyn Error>> {
    let folder =
        std::env::args_os().nth(1).map_or_else(|| std::env::temp_dir().join("tete-plans"), PathBuf::from);
    std::fs::create_dir_all(&folder)?;

    let (out, inbox) = mpsc::channel();
    let mut demo = Demo::new(out);
    for drawing in drawings(&mut demo, &inbox)? {
        for (width, height) in SIZES {
            let path = drawing.path.clone();
            demo.run(Cmd::Preview { path, kind: drawing.kind, width, height });
            let sketch = preview(&inbox)?;
            let name = drawing.name.rsplit_once('.').map_or(drawing.name.as_str(), |(name, _)| name);
            save(&folder.join(format!("{name} {width}.png")), &sketch)?;
        }
    }
    Ok(())
}

fn drawings(demo: &mut Demo, inbox: &Receiver<Msg>) -> Result<Vec<Drawing>, Box<dyn Error>> {
    demo.run(Cmd::FindDrawings);
    let mut drawings = Vec::new();
    loop {
        match inbox.recv_timeout(PATIENCE)? {
            Msg::Drawings(batch) => drawings.extend(batch),
            Msg::DrawingsFinished => return Ok(drawings),
            _ => {}
        }
    }
}

fn preview(inbox: &Receiver<Msg>) -> Result<std::sync::Arc<Sketch>, Box<dyn Error>> {
    loop {
        if let Msg::Preview { sketch, .. } = inbox.recv_timeout(PATIENCE)? {
            return sketch.ok_or_else(|| "a drawing without a preview".into());
        }
    }
}

fn save(path: &Path, sketch: &Sketch) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), sketch.width, sketch.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let pixels: Vec<u8> = sketch.ink.iter().flat_map(|&ink| colour(ink)).collect();
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    Ok(())
}

/// From the paper over the glow of fine lines to the light of the walls.
fn colour(ink: u8) -> [u8; 3] {
    let strength = f32::from(ink) / 255.0;
    let mix = |from: [u8; 3], to: [u8; 3], share: f32| {
        let channel =
            |n: usize| (f32::from(from[n]) + (f32::from(to[n]) - f32::from(from[n])) * share).round() as u8;
        [channel(0), channel(1), channel(2)]
    };
    if strength < 0.5 {
        mix(PAPER, GLOW, strength * 1.8)
    } else {
        mix(mix(PAPER, GLOW, 0.9), MOON, (strength - 0.5) * 1.8)
    }
}
