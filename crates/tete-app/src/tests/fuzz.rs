//! Random input. It must never panic, and never clear or delete anything
//! without the question for it on the screen.

use std::sync::Arc;

use tete_core::{Area, Phrase, RecordState};
use tete_ui::Key;

use super::{BOTH, Session, data};
use crate::state::cleaning::Stage;
use crate::state::overlay::Kind;
use crate::{Cmd, Input, Msg};

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }

    fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len())]
    }
}

const KEYS: [Key; 16] = [
    Key::Up,
    Key::Down,
    Key::Down,
    Key::Left,
    Key::Right,
    Key::PageUp,
    Key::PageDown,
    Key::Home,
    Key::End,
    Key::Tab,
    Key::BackTab,
    Key::Enter,
    Key::Enter,
    Key::Esc,
    Key::Backspace,
    Key::Refresh,
];

fn input(dice: &mut Dice, s: &Session) -> Input {
    let (w, h) = (s.canvas.width() as usize, s.canvas.height() as usize);
    let (x, y) = (dice.roll(w + 2) as i32 - 1, dice.roll(h + 2) as i32 - 1);
    match dice.roll(12) {
        0..=3 => Input::Key(dice.pick(&KEYS)),
        4..=7 => Input::Key(Key::Char(dice.pick(&"1234  aalmnoprruxx/?ưdz日".chars().collect::<Vec<_>>()))),
        8 | 9 => Input::Click { x, y, double: dice.roll(4) == 0 },
        10 if dice.roll(6) == 0 => Input::Focus(dice.roll(2) == 0),
        10 => Input::Hover(Some((x, y))),
        _ => Input::Wheel(dice.roll(7) as i32 - 3),
    }
}

fn message(dice: &mut Dice) -> Msg {
    let findings = data::findings();
    let some = &findings[dice.roll(findings.len())];
    let id = dice.roll(4) as u64;
    match dice.roll(13) {
        0 => Msg::Vitals(data::vitals(dice.roll(500))),
        1 => Msg::ScanEntered(dice.pick(&Area::ALL)),
        2..=4 => Msg::Found(Box::new(some.clone())),
        5 => {
            let areas_done = dice.roll(15);
            Msg::ScanFinished { at: data::at(3, 4, 5), areas_done, skipped: 1, stopped: areas_done < 14 }
        }
        6 => {
            let state = dice.pick(&[RecordState::Open, RecordState::Undone, RecordState::Final]);
            Msg::Journal(vec![data::recycled(id, &[some], state), data::journal()[0].clone()])
        }
        7 => Msg::CleanProgress(dice.roll(1 << 40) as u64),
        8 => {
            let (moved, record) = (vec![some.id.clone()], Some(id));
            let kept = vec![(findings[0].id.clone(), Phrase::same("x"))];
            Msg::CleanFinished { moved, kept, bytes: some.bytes, record }
        }
        9 => Msg::Undone { record: id, restored: 1, lost: dice.roll(2) as u32 },
        10 => Msg::Purged { record: id, bytes: some.bytes, failed: dice.roll(2) as u32 },
        11 => Msg::Drawings(data::drawings()),
        _ => Msg::Startup(data::startup()),
    }
}

/// What may be asked for now, judged by what is on the screen.
fn allowed(s: &Session) -> (bool, bool) {
    let stage = match s.app.state.overlay.as_ref().map(|o| &o.kind) {
        Some(Kind::Cleaning(cleaning)) => Some(&cleaning.stage),
        _ => None,
    };
    (matches!(stage, Some(Stage::Ask(_))), matches!(stage, Some(Stage::Sure { .. })))
}

#[test]
fn random_sessions_neither_panic_nor_delete_by_accident() {
    let (mut cleaned, mut purged) = (0, 0);
    for seed in 1..=8 {
        let mut dice = Dice(seed * 0x9e37_79b9);
        let mut s = Session::new(BOTH[seed as usize % 2]);
        for _ in 0..1500 {
            let (may_clean, may_purge) = allowed(&s);
            match dice.roll(20) {
                0 => {
                    let (w, h) = (dice.roll(245) as i32 + 1, dice.roll(64) as i32 + 1);
                    s.resize(w, h);
                }
                1..=5 => s.hear(message(&mut dice)),
                6 => s.wait(dice.roll(30) as f64 / 10.0),
                _ => {
                    let input = input(&mut dice, &s);
                    s.app.input(input, s.now);
                    s.frame();
                }
            }
            for cmd in s.asked() {
                match cmd {
                    Cmd::Clean(findings) => {
                        assert!(may_clean, "cleared without a question");
                        assert!(!findings.is_empty() && findings.iter().all(|f| f.selectable()));
                        cleaned += 1;
                    }
                    Cmd::Purge(_) => {
                        assert!(may_purge, "deleted without a question");
                        purged += 1;
                    }
                    Cmd::Preview { path, width, height, .. } => {
                        let sketch = (dice.roll(3) > 0).then(|| Arc::new(data::sketch(width, height)));
                        s.hear(Msg::Preview { path, sketch });
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(cleaned > 0 && purged > 0, "the dice never got that far: {cleaned}, {purged}");
}
