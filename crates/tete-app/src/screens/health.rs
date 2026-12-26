//! The scene, what is worth a look, the drives and the hungriest programs.

use tete_core::Drive;
use tete_scene::{Scene, View, digits};
use tete_ui::canvas::Pen;
use tete_ui::{Rect, Rgb, color, text};

use super::{ISSUES, heading};
use crate::acts::Spot;
use crate::layout::HealthParts;
use crate::state::health::{Issue, Mood};
use crate::state::pc::is_low;
use crate::state::scan::{AREAS, Scan};
use crate::state::{Screen, State};
use crate::widgets::bar::{Bar, scrollbar};
use crate::widgets::{Ui, row};
use crate::words::health as words;

/// Quiet text that stands on the scenery.
const ON_SCENE: Rgb = Rgb::hex(0xbccfd3);

pub fn draw(ui: &mut Ui, scene: &mut Scene, state: &State) {
    let layout = state.layout();
    let parts = layout.health();
    let left = layout.frame.x;
    scenery(ui, scene, state, parts.scene);
    let first = parts.scene.y + if layout.tall() { 2 } else { 1 };
    match state.score().map(|score| scene.shown_score().unwrap_or(score)) {
        Some(score) => verdict(ui, state, (left + 4, first), score),
        None => progress(ui, state, left + 4, first),
    }
    gauges(ui, state, parts.scene, first);
    issues(ui, state, parts);
    let below = drives(ui, state, parts.facts, parts.lead);
    programs(ui, state, below, parts.lead);
}

fn scenery(ui: &mut Ui, scene: &mut Scene, state: &State, area: Rect) {
    let view = View {
        top: area.y,
        rows: area.h,
        score: state.score(),
        checked: state.scan.done() as f32 / AREAS as f32,
        cpu: &state.pc.cpu,
        sample_age: (ui.motion.now() - state.pc.sampled).max(0.0),
        memory: state.pc.memory().unwrap_or(0.0),
        lively: state.lively(),
        visible: state.screen == Screen::Health && state.overlay.is_none(),
    };
    scene.draw(ui.canvas, ui.motion, &view);
}

/// The large digits are three rows high, with the words next to the lower two.
fn verdict(ui: &mut Ui, state: &State, (x, y): (i32, i32), score: u8) {
    let x = digits(ui.canvas, x, y - 1, &score.to_string()) + 3;
    ui.put(x, y, words::verdict(score).get(ui.lang), Pen::new(color::INK).bold());
    let left_to_do = state.issues().iter().filter(|i| i.points() > 0).count();
    let lines = words::left_to_do(ui.lang, left_to_do);
    let line = first_fitting(&lines, sky_end(state) - x);
    ui.put(x, y + 1, line, color::MUTED);
}

/// Stands where the score will be.
fn progress(ui: &mut Ui, state: &State, x: i32, y: i32) {
    let l = ui.lang;
    let (title, line) = match state.scan {
        Scan::Running { stopping: true, .. } => (words::STOPPING, words::progress(l, state.scan)),
        Scan::Running { .. } => (words::CHECKING, words::progress(l, state.scan)),
        Scan::Finished { .. } => (words::CHECKING, words::MEASURING.get(l).to_owned()),
        Scan::Stopped { .. } => (words::HALTED, words::NO_SCORE.get(l).to_owned()),
    };
    ui.put(x, y, title.get(l), Pen::new(color::INK).bold());
    ui.put(x, y + 1, &line, color::MUTED);
}

/// CPU, GPU and memory in figures, and what the picture means.
fn gauges(ui: &mut Ui, state: &State, scene: Rect, first: i32) {
    let l = ui.lang;
    let frame = state.layout().frame;
    let machine = state.pc.machine.as_ref();
    let vitals = state.pc.vitals.as_ref();
    let last = scene.bottom() - 1;
    let percent = |value: Option<f32>| value.map(|v| format!("{v:.0}%"));

    let cpu = machine.map(|m| m.cpu.clone()).unwrap_or_default();
    gauge(ui, state, first, "CPU", percent(vitals.map(|v| v.cpu)), &cpu);
    let gpu = vitals.and_then(|v| v.gpu);
    let name = machine.and_then(|m| m.gpu.clone());
    if gpu.is_some() || name.is_some() {
        let heat = gpu.and_then(|g| g.celsius).map(|c| words::celsius(l, c));
        let missing = gpu.is_none().then(|| words::NOT_MEASURED.get(l).to_owned());
        let about: Vec<String> = [name, heat, missing].into_iter().flatten().collect();
        gauge(ui, state, first + 1, "GPU", percent(gpu.map(|g| g.load)), &about.join(", "));
    }
    let used = vitals.filter(|v| v.memory_total > 0);
    let amount = used.map(|v| words::memory(l, v.memory_used, v.memory_total)).unwrap_or_default();
    gauge(ui, state, last, "RAM", percent(state.pc.memory().map(|m| m * 100.0)), &amount);

    let legends = [words::LEGEND, words::SHORT_LEGEND].map(|p| p.get(l).to_owned());
    let x = frame.x + 3;
    ui.put(x, last, first_fitting(&legends, sky_end(state) - x), ON_SCENE);
}

/// The column where text on the scenery has to end, so that it touches neither
/// the moon nor its reflection.
fn sky_end(state: &State) -> i32 {
    let moon = if state.layout().wide() { 60 } else { 67 };
    state.size.0 * moon / 100 - 8
}

/// The first line that fits, or else the last one, which is the shortest.
fn first_fitting(lines: &[String; 2], room: i32) -> &str {
    lines.iter().find(|line| text::width(line) <= room).unwrap_or(&lines[1])
}

fn gauge(ui: &mut Ui, state: &State, y: i32, label: &str, value: Option<String>, about: &str) {
    let frame = state.layout().frame;
    let roomy = state.layout().wide();
    let x = frame.right() - if roomy { 31 } else { 14 };
    ui.put(x, y, label, Pen::new(color::INK).bold());
    if let Some(value) = value {
        ui.right(x + 9, y, &value, Pen::new(color::MOON).bold());
    }
    if roomy {
        let about = text::cut(about, frame.right() - 1 - (x + 11));
        ui.put(x + 11, y, &about, ON_SCENE);
    }
}

const fn ink(mood: Mood) -> Rgb {
    match mood {
        Mood::Good => color::GOOD,
        Mood::Tip => color::MUTED,
        Mood::Warning => color::WARN,
        Mood::Critical => color::CRITICAL,
    }
}

fn issues(ui: &mut Ui, state: &State, parts: HealthParts) {
    let area = parts.issues;
    let l = ui.lang;
    let border = parts.facts.x - 4;
    for y in area.y..area.bottom() {
        ui.canvas.put(border, y, "│", color::LINE);
    }
    let top = area.y + parts.lead;
    if state.scan.running() {
        heading(ui, area, words::WORTH_A_LOOK.get(l), "");
        ui.put(area.x + 1, top, words::LATER.get(l), color::DIM);
        return;
    }
    heading(ui, area, words::WORTH_A_LOOK.get(l), words::POINTS.get(l));
    let issues = state.issues();
    let room = ((area.h - parts.lead) / 2).max(0) as usize;
    for (i, issue) in issues.iter().enumerate().skip(state.issue_top).take(room) {
        let y = top + 2 * (i - state.issue_top) as i32;
        issue_row(ui, issue, i, Rect::new(area.x - 1, y, area.w + 2, 2));
    }
    scrollbar(ui, border, top, 2 * room as i32, 2 * state.issue_top, 2 * issues.len());
}

fn issue_row(ui: &mut Ui, issue: &Issue, i: usize, area: Rect) {
    let l = ui.lang;
    let on = row::highlight(ui, ISSUES, &i.to_string(), area);
    let mood = issue.mood();
    let mark = match mood {
        Mood::Good => "✓",
        Mood::Tip => "○",
        Mood::Warning | Mood::Critical => "●",
    };
    ui.canvas.put(area.x + 2, area.y, mark, ink(mood));
    let points = issue.points();
    let quiet = if on { color::MUTED } else { color::DIM };
    let (worth, worth_ink) = match mood {
        _ if points > 0 => (format!("−{points}"), ink(mood)),
        Mood::Good => (words::GOOD.get(l).to_owned(), quiet),
        Mood::Tip => (words::TIP.get(l).to_owned(), quiet),
        Mood::Warning | Mood::Critical => (words::NOTE.get(l).to_owned(), quiet),
    };
    ui.right(area.right() - 1, area.y, &worth, worth_ink);
    let (title, detail) = words::issue(l, issue);
    let title_ink =
        if on || matches!(mood, Mood::Warning | Mood::Critical) { color::INK } else { color::MUTED };
    let title = text::cut_middle(&title, area.w - 7 - text::width(&worth));
    ui.put(area.x + 4, area.y, &title, Pen::new(title_ink).bold_if(on));
    ui.put(area.x + 4, area.y + 1, &text::cut(&detail, area.w - 5), quiet);
    ui.spot(area, Spot::Issue(i));
}

/// Returns the area below the drives.
fn drives(ui: &mut Ui, state: &State, area: Rect, lead: i32) -> Rect {
    // Rows that the programs need at least: a gap, the heading, two of them.
    let programs = 3 + lead;
    let l = ui.lang;
    heading(ui, area, words::DRIVES.get(l), words::FREE.get(l));
    let mut drives: Vec<&Drive> = state.pc.drives().iter().collect();
    let top = area.y + lead;
    let mut y = top;
    if drives.is_empty() {
        ui.put(area.x, y, words::MEASURING.get(l), color::DIM);
        y += 1;
    }
    let room = (area.bottom() - top - programs).max(2) as usize;
    let hidden = if drives.len() > room { drives.len() + 1 - room } else { 0 };
    if hidden > 0 {
        // The system drive and the fullest ones matter most.
        let free = |d: &Drive| (d.free as f64 / d.total.max(1) as f64 * 1000.0) as u64;
        drives.sort_by_key(|d| (!d.system, free(d)));
        drives.truncate(room - 1);
    }
    let name_width = drives.iter().map(|d| text::width(&d.name)).max().unwrap_or(1).min(area.w / 3);
    let label = |d: &Drive| words::of_total(l, d.free, d.total);
    let label_width = drives.iter().map(|d| text::width(&label(d))).max().unwrap_or(0);
    for drive in drives {
        drive_row(ui, drive, Rect::new(area.x, y, area.w, 1), (name_width, label_width));
        y += 1;
    }
    if hidden > 0 {
        ui.put(area.x, y, &words::more_drives(l, hidden), color::DIM);
        y += 1;
    }
    Rect::new(area.x, y + 1, area.w, area.bottom() - y - 1)
}

fn drive_row(ui: &mut Ui, drive: &Drive, area: Rect, (name_width, label_width): (i32, i32)) {
    ui.put(area.x, area.y, &text::cut_middle(&drive.name, name_width), color::INK);
    let label = words::of_total(ui.lang, drive.free, drive.total);
    let x = area.x + name_width + 2;
    let used = 1.0 - drive.free as f32 / drive.total.max(1) as f32;
    let used = ui.motion.tween(&format!("drive {}", drive.name), used, 500.0);
    let ink = if is_low(drive) { color::CRITICAL } else { color::GLOW };
    let width = area.right() - x - label_width - 2;
    Bar { x, y: area.y, width, ink, back: color::LINE }.draw(ui, used);
    ui.right(area.right(), area.y, &label, color::INK);
}

fn programs(ui: &mut Ui, state: &State, area: Rect, lead: i32) {
    const MB: u64 = 1 << 20;
    let l = ui.lang;
    heading(ui, area, words::MOST_RAM.get(l), "MB");
    let programs = state.pc.vitals.as_ref().map_or(&[][..], |v| &v.top);
    if programs.is_empty() {
        ui.put(area.x, area.y + lead, words::MEASURING.get(l), color::DIM);
        return;
    }
    let most = programs.iter().map(|p| p.bytes).max().unwrap_or(1).max(1);
    let with_bars = area.w > 36;
    let amounts: Vec<String> = programs.iter().map(|p| l.count(p.bytes / MB)).collect();
    let amount_width = amounts.iter().map(|a| text::width(a)).max().unwrap_or(0).max(6);
    let name_width = if with_bars { 17 } else { area.w - amount_width - 2 };
    let rows = (area.h - lead).max(0) as usize;
    for ((program, amount), y) in programs.iter().zip(&amounts).zip(area.y + lead..).take(rows) {
        ui.put(area.x, y, &text::cut(&program.name, name_width), color::MUTED);
        if with_bars {
            let width = area.w - name_width - 1 - amount_width - 2;
            let part = program.bytes as f32 / most as f32;
            Bar { x: area.x + name_width + 1, y, width, ink: color::GLOW, back: color::BG }.draw(ui, part);
        }
        ui.right(area.right(), y, amount, color::INK);
    }
}
