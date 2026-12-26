//! Looking for drawings and showing them.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;

use tete_app::Msg;
use tete_core::Drawing;

use crate::data::drawings::Sheet;
use crate::pace::Pace;
use crate::plan;

pub fn find(out: Sender<Msg>, batches: &[Vec<Sheet>; 3], pace: Pace) {
    let batches: Vec<Vec<Drawing>> =
        batches.iter().map(|batch| batch.iter().map(|sheet| sheet.drawing.clone()).collect()).collect();
    thread::spawn(move || {
        for (batch, wait) in batches.into_iter().zip(pace.drawings) {
            thread::sleep(wait);
            if out.send(Msg::Drawings(batch)).is_err() {
                return;
            }
        }
        let _ = out.send(Msg::DrawingsFinished);
    });
}

/// A file that is not one of the sheets has no preview.
pub fn preview(out: Sender<Msg>, batches: &[Vec<Sheet>; 3], path: PathBuf, size: (u32, u32), pace: Pace) {
    let sheet = batches.iter().flatten().find(|sheet| sheet.drawing.path == path);
    let plan = sheet.map(|sheet| sheet.plan);
    thread::spawn(move || {
        thread::sleep(pace.preview);
        let sketch = plan.map(|plan| Arc::new(plan::render(&plan(), size.0, size.1)));
        let _ = out.send(Msg::Preview { path, sketch });
    });
}
