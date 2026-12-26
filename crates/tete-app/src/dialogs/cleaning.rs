//! Clearing, from the question to the result. The pangolin rolls over what
//! has gone.

use tete_scene::ball;
use tete_ui::canvas::Pen;
use tete_ui::{Rect, color, text};

use super::Sheet;
use crate::state::State;
use crate::state::cleaning::{Block, Cleaning, Item, LANE, Stage};
use crate::state::overlay::Overlay;
use crate::widgets::Ui;
use crate::widgets::button::buttons;
use crate::words::dialogs as words;

const WIDTH: i32 = 70;
/// Rows that the pangolin needs above the lane. Low windows do without it.
const BALL: i32 = 5;

pub fn draw(ui: &mut Ui, state: &State, overlay: &Overlay, cleaning: &Cleaning) {
    /// The longest list. The rest is counted.
    const MOST: i32 = 8;
    let l = ui.lang;
    let tall = state.layout().tall();
    let room = state.size.1 - if tall { 22 } else { 15 };
    let rows = (cleaning.items.len() as i32).min(room).clamp(1, MOST);
    let height = rows + if tall { 12 + BALL } else { 12 };
    let (to, ms, ease) = cleaning.heading();
    let at = ui.motion.tween_with(&format!("ball {}", overlay.opened), to, ms, ease);
    let sheet = Sheet::open(ui, overlay, (WIDTH, height));
    let area = sheet.area;
    // The pangolin may leave the dialog, but not be seen outside of it.
    let beside = ui.canvas.copy(Rect::new(area.right(), area.y, BALL * 2, area.h));
    sheet.show(ui, overlay, |ui, area| {
        let x = area.x + 4;
        title(ui, cleaning, x, area.y + 2);
        list(ui, cleaning, x, area.y + 4, rows, at);
        let floor = area.y + 5 + rows + if tall { BALL } else { 0 };
        if tall && at < (LANE + 2 * BALL) as f32 {
            ball(ui.canvas, (x as f32 + at) * 2.0, (floor - BALL) * 4, at / 5.0);
        }
        lane(ui, cleaning, x, floor, at);
        let drive = state.pc.system_drive().map(|d| (d.name.as_str(), d.free));
        ui.paragraph(x, floor + 2, &words::remark(l, cleaning, drive), LANE, color::MUTED);
        buttons(ui, x - 1, area.bottom() - 2, &overlay.choices(), overlay.choice);
    });
    ui.canvas.paste(&beside);
}

fn title(ui: &mut Ui, cleaning: &Cleaning, x: i32, y: i32) {
    let grave = matches!(cleaning.stage, Stage::Sure { .. });
    let ink = if grave { color::CRITICAL } else { color::INK };
    ui.put(x, y, &words::title(ui.lang, cleaning), Pen::new(ink).bold());
    let bytes = match &cleaning.stage {
        Stage::Ask(findings) => findings.iter().map(|f| f.bytes).sum(),
        Stage::Running { moved, .. } => *moved,
        Stage::Sure { doomed, .. } | Stage::Purging { doomed, .. } => doomed.bytes,
        Stage::Moved(_) | Stage::Undoing(_) | Stage::Purged { .. } => return,
    };
    ui.right(x + LANE, y, &ui.lang.size(bytes), color::MOON);
}

fn list(ui: &mut Ui, cleaning: &Cleaning, x: i32, y: i32, rows: i32, at: f32) {
    let rows = rows as usize;
    let mut items: Vec<(&Item, &Block)> = cleaning.in_blocks().collect();
    let shown = if items.len() > rows { rows - 1 } else { rows };
    // What stayed has to be seen, even if the list is too long for the rest.
    if items.iter().skip(shown).any(|(item, _)| cleaning.kept(item).is_some()) {
        items.sort_by_key(|(item, _)| cleaning.kept(item).is_none());
    }
    for ((item, block), y) in items.iter().take(shown).zip(y..) {
        item_row(ui, cleaning, item, at >= block.to as f32, x, y);
    }
    if items.len() > shown {
        let rest = &items[shown..];
        let y = y + shown as i32;
        ui.put(x + 2, y, &words::and_more(ui.lang, rest.len()), color::DIM);
        let bytes = rest.iter().map(|(item, _)| item.bytes).sum();
        ui.right(x + LANE, y, &ui.lang.size(bytes), color::DIM);
    }
}

fn item_row(ui: &mut Ui, cleaning: &Cleaning, item: &Item, past: bool, x: i32, y: i32) {
    /// However long the reason is, this much of the name stays.
    const NAME: i32 = 18;
    let l = ui.lang;
    let kept = cleaning.kept(item).filter(|_| past);
    let mark = match &cleaning.stage {
        _ if !past => None,
        _ if kept.is_some() => Some(("!", color::WARN)),
        // While it runs, nobody knows yet whether a file will stay.
        Stage::Ask(_) | Stage::Running { .. } => None,
        Stage::Moved(_) | Stage::Undoing(_) | Stage::Sure { .. } => Some(("○", color::MOON)),
        Stage::Purging { .. } | Stage::Purged { failed: 1.., .. } => None,
        Stage::Purged { failed: 0, .. } => Some(("✓", color::GOOD)),
    };
    if let Some((mark, ink)) = mark {
        ui.canvas.put(x, y, mark, ink);
    }
    let ink = if past { color::DIM } else { color::MUTED };
    let aside = match kept {
        Some(why) => text::cut(why.get(l), LANE - NAME - 4).into_owned(),
        None => l.size(item.bytes),
    };
    ui.right(x + LANE, y, &aside, if kept.is_some() { color::WARN } else { ink });
    let name = text::cut(item.name.get(l), LANE - 4 - text::width(&aside)).into_owned();
    ui.put(x + 2, y, &name, ink);
}

/// The findings as blocks, flat where the pangolin has been.
fn lane(ui: &mut Ui, cleaning: &Cleaning, x: i32, y: i32, at: f32) {
    let stays = |block: &Block| {
        let mut items = cleaning.in_blocks().filter(|(_, b)| *b == block).peekable();
        items.peek().is_some() && items.all(|(item, _)| cleaning.kept(item).is_some())
    };
    for block in &cleaning.blocks {
        let stays = stays(block);
        for column in block.from..block.to {
            let ahead = at - column as f32 - 0.5;
            let height = match ahead {
                _ if stays => "█",
                a if a < 0.0 => "█",
                a if a < 1.2 => "▄",
                a if a < 2.4 => "▂",
                _ => "─",
            };
            let ink = match height {
                "─" => color::LINE,
                _ if stays && ahead > 0.0 => color::WARN,
                _ => color::GLOW,
            };
            ui.canvas.put(x + column, y, height, ink);
        }
    }
}
