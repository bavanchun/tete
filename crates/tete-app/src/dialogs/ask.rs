//! A question with two answers.

use tete_ui::canvas::Pen;
use tete_ui::{color, text};

use super::Sheet;
use crate::state::overlay::{Overlay, Question};
use crate::widgets::Ui;
use crate::widgets::button::buttons;
use crate::words::dialogs as words;

pub fn draw(ui: &mut Ui, overlay: &Overlay, question: &Question) {
    const WIDTH: i32 = 64;
    let (title, line) = words::question(ui.lang, question);
    let room = WIDTH - 8;
    let height = text::wrap(&line, room).len() as i32 + 7;
    Sheet::open(ui, overlay, (WIDTH, height)).show(ui, overlay, |ui, area| {
        let title = text::cut_middle(&title, room);
        ui.put(area.x + 4, area.y + 2, &title, Pen::new(color::INK).bold());
        ui.paragraph(area.x + 4, area.y + 4, &line, room, color::MUTED);
        buttons(ui, area.x + 3, area.bottom() - 2, &overlay.choices(), overlay.choice);
    });
}
