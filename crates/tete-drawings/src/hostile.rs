//! Thousands of damaged copies of good files, none of which may cause a panic.

use std::io::Cursor;

use crate::{dwg, fit, fixtures, rvt, sketch};

const COPIES: u32 = 4000;

/// A small repeatable random number generator (xorshift).
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.roll() % limit as u64) as usize
    }
}

fn damaged(original: &[u8], used: &[usize], dice: &mut Dice) -> Vec<u8> {
    let mut bytes = original.to_vec();
    for _ in 0..=dice.below(6) {
        // Half of the hits land on bytes that mean something, not on padding.
        let at = if dice.below(2) == 0 { used[dice.below(used.len())] } else { dice.below(bytes.len()) };
        let value = match dice.below(5) {
            0 => u32::MAX,
            1 => u32::MAX - dice.below(8) as u32,
            2 => dice.below(64) as u32,
            3 => u32::from(bytes[at]) ^ (1 << dice.below(8)),
            _ => dice.roll() as u32,
        };
        let width = if dice.below(2) == 0 { 1 } else { 4 };
        for (target, byte) in bytes[at..].iter_mut().take(width).zip(value.to_le_bytes()) {
            *target = byte;
        }
    }
    if dice.below(8) == 0 {
        bytes.truncate(dice.below(bytes.len()));
    }
    bytes
}

/// Every way into a file.
fn read_all(bytes: &[u8]) {
    let pictures = [dwg::preview(&mut Cursor::new(bytes)), rvt::preview(Cursor::new(bytes))];
    for image in pictures.into_iter().filter_map(Result::ok).flatten() {
        fit(&sketch(&image), 48, 48);
    }
    let _ = dwg::release(&mut Cursor::new(bytes));
    let _ = rvt::release(Cursor::new(bytes));
}

#[test]
fn damaged_copies_never_cause_a_panic() {
    let mut stored = vec![0x62, 0x19, 0x22, 0x05, 0, 0, 0, 0];
    stored.extend(fixtures::png(16, 12));
    // A stream of four kilobytes or more is kept apart from the small ones.
    let mut large = stored.clone();
    large.resize(9000, 7);
    let info = fixtures::file_info("Format: 2027\r\n");
    let originals = [
        fixtures::dwg("AC1032", &[(dwg::PNG, fixtures::png(16, 12))]),
        fixtures::dwg("AC1021", &[(1, vec![3; 80]), (dwg::BMP, fixtures::dib(9, 7))]),
        fixtures::rvt(&info, Some(&stored)),
        fixtures::rvt(&info, Some(&large)),
    ];
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    for original in &originals {
        read_all(original);
        let used: Vec<usize> = (0..original.len()).filter(|&i| original[i] != 0).collect();
        for _ in 0..COPIES {
            read_all(&damaged(original, &used, &mut dice));
        }
    }
}
