//! The column that explains the current row.
//!
//! Everything is written from top to bottom. What does not fit is shortened
//! with an ellipsis or counted, never dropped in silence.

use tete_core::Phrase;
use tete_ui::canvas::Pen;
use tete_ui::{Rect, Rgb, color, text};

use super::Ui;

pub struct Panel {
    x: i32,
    y: i32,
    width: i32,
    /// First row that has to stay empty.
    end: i32,
}

impl Panel {
    pub fn new(ui: &mut Ui, area: Rect) -> Self {
        ui.canvas.fill(area, color::PANEL);
        Self { x: area.x + 3, y: area.y + 1, width: area.w - 6, end: area.bottom() - 1 }
    }

    pub const fn go_to(&mut self, y: i32) {
        self.y = y;
    }

    pub const fn skip(&mut self) {
        self.y += 1;
    }

    /// Rows that are still free.
    pub const fn left(&self) -> i32 {
        self.end - self.y
    }

    /// Rows that this text takes when nothing is cut.
    pub fn rows(&self, line: &str) -> i32 {
        text::wrap(line, self.width).len() as i32
    }

    pub fn title(&mut self, ui: &mut Ui, line: &str) {
        self.lines(ui, 0, line, Pen::new(color::INK).bold());
    }

    pub fn say(&mut self, ui: &mut Ui, line: &str, ink: Rgb) {
        self.lines(ui, 0, line, ink.into());
    }

    /// Wrapped text. The last line that fits says when there is more.
    fn lines(&mut self, ui: &mut Ui, indent: i32, line: &str, pen: Pen) {
        let width = self.width - indent;
        let lines = text::wrap(line, width);
        let room = self.left().max(0) as usize;
        for (i, line) in lines.iter().take(room).enumerate() {
            let cut = i + 1 == room && lines.len() > room;
            let shown =
                if cut { text::cut(&format!("{line} …"), width).into_owned() } else { line.clone() };
            ui.put(self.x + indent, self.y, &shown, pen);
            self.y += 1;
        }
    }

    /// A strong fact followed by a quiet one.
    pub fn facts(&mut self, ui: &mut Ui, strong: &str, quiet: &str) {
        if self.left() < 1 {
            return;
        }
        let x = ui.put(self.x, self.y, strong, color::MOON);
        ui.put(x + 2, self.y, quiet, color::MUTED);
        self.y += 1;
    }

    fn label(&mut self, ui: &mut Ui, label: &str) {
        ui.put(self.x, self.y, label, color::DIM);
        self.y += 1;
    }

    /// A label with text below it, and an empty row after it.
    pub fn section(&mut self, ui: &mut Ui, label: &Phrase, line: &str, ink: Rgb) {
        if self.block(ui, label, line, ink) {
            self.skip();
        }
    }

    /// A label with text below it. Says whether there was anything to write
    /// and room for it.
    fn block(&mut self, ui: &mut Ui, label: &Phrase, line: &str, ink: Rgb) -> bool {
        if line.is_empty() || self.left() < 2 {
            return false;
        }
        let label = label.get(ui.lang).to_owned();
        self.label(ui, &label);
        self.lines(ui, 0, line, ink.into());
        true
    }

    /// Several sections. The empty rows between them give way before any text
    /// does.
    pub fn sections(&mut self, ui: &mut Ui, sections: &[(Phrase, &str, Rgb)]) {
        let rows: i32 = sections.iter().map(|(_, line, _)| 1 + self.rows(line)).sum();
        let gaps = sections.len() as i32 - 1;
        let roomy = rows + gaps <= self.left();
        for (label, line, ink) in sections {
            if self.block(ui, label, line, *ink) && roomy {
                self.skip();
            }
        }
    }

    /// Reasons with a mark for each. `more` words the count of the rest, and
    /// `below` is what has to stay free for the text that follows.
    pub fn reasons(
        &mut self,
        ui: &mut Ui,
        label: &Phrase,
        reasons: &[(bool, &str)],
        below: i32,
        more: impl Fn(usize) -> String,
    ) {
        if reasons.is_empty() || self.left() < 2 {
            return;
        }
        let label = label.get(ui.lang).to_owned();
        self.label(ui, &label);
        for (i, (good, reason)) in reasons.iter().enumerate() {
            let height = text::wrap(reason, self.width - 2).len() as i32;
            let last = i + 1 == reasons.len();
            // One row stays free for the count, unless nothing follows.
            if height > self.left() - below - i32::from(!last) {
                self.say(ui, &more(reasons.len() - i), color::DIM);
                break;
            }
            let (mark, ink) = if *good { ("✓", color::GOOD) } else { ("!", color::WARN) };
            ui.canvas.put(self.x, self.y, mark, ink);
            self.lines(ui, 2, reason, color::INK.into());
        }
        self.skip();
    }

    /// Names with sizes on the right, as many as fit.
    pub fn table(&mut self, ui: &mut Ui, label: &Phrase, rows: &[(&str, String)]) {
        if rows.is_empty() || self.left() < 2 {
            return;
        }
        let label = label.get(ui.lang).to_owned();
        self.label(ui, &label);
        for (name, value) in rows.iter().take(self.left().max(0) as usize) {
            let name = text::cut_middle(name, self.width - text::width(value) - 2);
            ui.put(self.x, self.y, &name, color::MUTED);
            ui.right(self.x + self.width, self.y, value, color::MUTED);
            self.y += 1;
        }
        self.skip();
    }

    /// A label and a value on the same row.
    pub fn pair(&mut self, ui: &mut Ui, label: &Phrase, value: &str, ink: Rgb) {
        /// Where the values start.
        const COLUMN: i32 = 12;
        if self.left() < 1 {
            return;
        }
        ui.put(self.x, self.y, label.get(ui.lang), color::DIM);
        let value = text::cut_middle(value, self.width - COLUMN);
        ui.put(self.x + COLUMN, self.y, &value, ink);
        self.y += 1;
    }
}
