//! Pictures of drawings: asked for once the cursor rests, kept for a while.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tete_core::Sketch;
use tete_ui::{Raster, Rect};

use crate::layout::preview_pixels;

/// The cursor has to rest this long, in seconds, so that holding an arrow key
/// does not read every file on the way.
const REST: f64 = 0.08;
/// Pictures that are kept.
const KEEP: usize = 24;

/// What the paper shows.
#[derive(Debug, Clone)]
pub enum Preview {
    /// Nothing is known yet, since this moment.
    Waiting(f64),
    /// The file carries no picture.
    Missing,
    /// The picture, and when it began to appear.
    Ready(Arc<Raster>, f64),
}

#[derive(Debug, Default)]
pub struct Previews {
    /// Oldest first.
    kept: VecDeque<(PathBuf, Option<Arc<Sketch>>)>,
    current: Option<PathBuf>,
    /// When the cursor came to the current file.
    since: f64,
    asked: bool,
    paper: Rect,
    shown: Option<Preview>,
}

impl Previews {
    fn sketch(&self, path: &Path) -> Option<&Option<Arc<Sketch>>> {
        self.kept.iter().find(|(p, _)| p == path).map(|(_, sketch)| sketch)
    }

    /// Follows the cursor. Returns the size to ask for when it is time.
    pub fn follow(&mut self, path: Option<&Path>, paper: Rect, now: f64) -> Option<(u32, u32)> {
        if (paper.w, paper.h) != (self.paper.w, self.paper.h) {
            // Pictures are made to measure.
            self.kept.clear();
            self.current = None;
        }
        self.paper = paper;
        if self.current.as_deref() != path {
            self.current = path.map(Path::to_owned);
            (self.since, self.asked) = (now, false);
            self.show(now);
        }
        let due = self.due().is_some_and(|due| now >= due);
        self.asked |= due;
        due.then(|| preview_pixels(paper))
    }

    /// When a picture has to be asked for.
    pub fn due(&self) -> Option<f64> {
        let waiting = matches!(self.shown, Some(Preview::Waiting(_)));
        (waiting && !self.asked).then_some(self.since + REST)
    }

    pub fn hear(&mut self, path: PathBuf, sketch: Option<Arc<Sketch>>, now: f64) {
        let current = self.current.as_deref() == Some(path.as_path());
        self.kept.retain(|(p, _)| *p != path);
        self.kept.push_back((path, sketch));
        if self.kept.len() > KEEP {
            self.kept.pop_front();
        }
        if current {
            self.show(now);
        }
    }

    fn show(&mut self, now: f64) {
        let Some(path) = &self.current else {
            self.shown = None;
            return;
        };
        self.shown = Some(match self.sketch(path) {
            None => Preview::Waiting(now),
            Some(None) => Preview::Missing,
            Some(Some(sketch)) => {
                let sheet = Raster::sheet(self.paper.w, self.paper.h, Some(sketch));
                Preview::Ready(Arc::new(sheet), now)
            }
        });
    }

    pub const fn shown(&self) -> Option<&Preview> {
        self.shown.as_ref()
    }

    /// Forgets the pictures, because the files may have changed.
    pub fn clear(&mut self) {
        self.kept.clear();
        self.current = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAPER: Rect = Rect::new(0, 0, 40, 10);

    #[test]
    fn a_picture_is_asked_for_once_and_only_after_a_rest() {
        let mut previews = Previews::default();
        let (a, b) = (Path::new("a"), Path::new("b"));
        assert_eq!(previews.follow(Some(a), PAPER, 0.0), None);
        assert_eq!(previews.follow(Some(b), PAPER, 0.05), None);
        assert_eq!(previews.follow(Some(b), PAPER, 0.10), None);
        assert_eq!(previews.due(), Some(0.05 + REST));
        assert_eq!(previews.follow(Some(b), PAPER, 0.14), Some((368, 180)));
        assert_eq!(previews.follow(Some(b), PAPER, 0.20), None);
        previews.hear(b.to_owned(), None, 0.3);
        assert!(matches!(previews.shown(), Some(Preview::Missing)));
        previews.follow(Some(a), PAPER, 0.4);
        previews.follow(Some(b), PAPER, 0.5);
        assert!(previews.due().is_none());
    }

    #[test]
    fn only_so_many_pictures_are_kept() {
        let mut previews = Previews::default();
        for i in 0..40 {
            previews.hear(PathBuf::from(i.to_string()), None, 0.0);
        }
        assert_eq!(previews.kept.len(), KEEP);
        assert!(previews.sketch(Path::new("0")).is_none());
        assert!(previews.sketch(Path::new("39")).is_some());
    }
}
