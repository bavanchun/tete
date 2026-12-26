//! The dialog that clears things: from the question to the result.
//!
//! The lane at its foot shows the findings as blocks. The pangolin rolls over
//! what has been moved.

use tete_core::{Finding, Phrase, Record, RecordKind};
use tete_ui::motion::{Ease, ease_in_out, ease_out};

use super::cleanup::{Cleanup, Entry};
use super::journal::bytes_of;

/// Width of the lane in cells.
pub const LANE: i32 = 62;
/// Where the pangolin waits, where it stops, and where nobody sees it.
const START: f32 = 5.0;
const END: f32 = (LANE - 5) as f32;
const AWAY: f32 = (LANE + 14) as f32;
/// More blocks than this would be too thin, so the smallest share one.
const BLOCKS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The finding, if it is known in this session.
    pub id: Option<String>,
    pub name: Phrase,
    pub bytes: u64,
}

/// A stretch of the lane, in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub from: i32,
    pub to: i32,
    bytes: u64,
}

/// How the cleaning ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub moved: Vec<String>,
    /// What stayed where it was, and why.
    pub kept: Vec<(String, Phrase)>,
    pub bytes: u64,
    pub record: Option<u64>,
}

/// What would be deleted for good: only records of Tê Tê's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doomed {
    pub records: Vec<u64>,
    pub count: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    Ask(Vec<Finding>),
    Running {
        moved: u64,
        stopping: bool,
    },
    Moved(Outcome),
    Undoing(Outcome),
    /// The last question before something is deleted for good.
    Sure {
        doomed: Doomed,
        back: Option<Outcome>,
    },
    Purging {
        doomed: Doomed,
        /// Records that have not been answered yet.
        waiting: Vec<u64>,
        bytes: u64,
        failed: u32,
    },
    Purged {
        bytes: u64,
        failed: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleaning {
    pub items: Vec<Item>,
    pub blocks: Vec<Block>,
    pub stage: Stage,
}

impl Cleaning {
    pub fn ask(chosen: &[&Entry]) -> Self {
        let findings: Vec<Finding> = chosen.iter().map(|e| e.finding.clone()).collect();
        let items = findings
            .iter()
            .map(|f| Item { id: Some(f.id.clone()), name: f.name.clone(), bytes: f.bytes })
            .collect();
        Self::new(items, Stage::Ask(findings))
    }

    /// Asks whether everything that waits in the bin may go for good.
    pub fn purge<'a>(waiting: impl Iterator<Item = &'a Record>, cleanup: &Cleanup) -> Option<Self> {
        let records: Vec<&Record> = waiting.collect();
        if records.is_empty() {
            return None;
        }
        let doomed = Doomed {
            records: records.iter().map(|r| r.id).collect(),
            count: records.iter().map(|r| count_of(r)).sum(),
            bytes: records.iter().map(|r| bytes_of(r)).sum(),
        };
        let mut items: Vec<Item> = records.iter().flat_map(|r| items_of(r, cleanup)).collect();
        items.sort_by_key(|i| std::cmp::Reverse(i.bytes));
        Some(Self::new(items, Stage::Sure { doomed, back: None }))
    }

    fn new(items: Vec<Item>, stage: Stage) -> Self {
        Self { blocks: blocks(&items), items, stage }
    }

    pub fn kept(&self, item: &Item) -> Option<&Phrase> {
        let (Stage::Moved(outcome) | Stage::Undoing(outcome) | Stage::Sure { back: Some(outcome), .. }) =
            &self.stage
        else {
            return None;
        };
        outcome.kept.iter().find(|(id, _)| item.id.as_ref() == Some(id)).map(|(_, why)| why)
    }

    /// The items with the block each of them belongs to.
    pub fn in_blocks(&self) -> impl Iterator<Item = (&Item, &Block)> {
        let last = self.blocks.len().saturating_sub(1);
        self.items.iter().enumerate().filter_map(move |(i, item)| Some((item, self.blocks.get(i.min(last))?)))
    }

    /// Where the pangolin is heading, how long it takes, and how it moves.
    pub fn heading(&self) -> (f32, f32, Ease) {
        match &self.stage {
            Stage::Ask(_) => (START, 0.0, ease_out),
            Stage::Running { moved, .. } => (self.reached(*moved), 220.0, ease_out),
            Stage::Moved(_) | Stage::Sure { .. } => (END, 450.0, ease_in_out),
            Stage::Undoing(_) => (START, 400.0, ease_out),
            Stage::Purging { .. } | Stage::Purged { .. } => (AWAY, 300.0, |t| t * t),
        }
    }

    /// The place on the lane that stands for this many moved bytes.
    fn reached(&self, moved: u64) -> f32 {
        let mut left = moved;
        for block in &self.blocks {
            if left < block.bytes {
                let part = left as f32 / block.bytes as f32;
                return if moved == 0 {
                    START
                } else {
                    block.from as f32 + (block.to - block.from) as f32 * part
                };
            }
            left -= block.bytes;
        }
        END
    }
}

/// Findings of a record. One finding can have moved many files.
pub fn count_of(record: &Record) -> u64 {
    let RecordKind::Recycled { items, moved, .. } = &record.kind else { return 0 };
    let mut ids: Vec<&str> = moved.iter().map(|m| m.finding.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() { u64::from(*items) } else { ids.len() as u64 }
}

fn items_of(record: &Record, cleanup: &Cleanup) -> Vec<Item> {
    let RecordKind::Recycled { bytes, moved, .. } = &record.kind else { return Vec::new() };
    let mut items: Vec<Item> = Vec::new();
    for part in moved {
        if let Some(item) = items.iter_mut().find(|i| i.id.as_ref() == Some(&part.finding)) {
            item.bytes += part.bytes;
            continue;
        }
        let known = cleanup.entry(&part.finding).map(|e| e.finding.name.clone());
        let file = || Phrase::same(part.original.file_name().unwrap_or_default().to_string_lossy());
        let name = known.unwrap_or_else(file);
        items.push(Item { id: Some(part.finding.clone()), name, bytes: part.bytes });
    }
    if items.is_empty() {
        let name = crate::words::dialogs::cleaned_on(record.at);
        items.push(Item { id: None, name, bytes: *bytes });
    }
    items
}

/// Shares the lane out by size. Every block is at least one cell wide.
fn blocks(items: &[Item]) -> Vec<Block> {
    const FIRST: i32 = 11;
    /// Kept free for the pangolin at both ends.
    const MARGINS: i32 = 22;
    if items.is_empty() {
        return Vec::new();
    }
    let mut sizes: Vec<u64> = items.iter().map(|i| i.bytes).collect();
    if sizes.len() > BLOCKS {
        let rest = sizes.split_off(BLOCKS - 1).iter().sum();
        sizes.push(rest);
    }
    let count = sizes.len() as i32;
    let room = LANE - MARGINS - (count - 1);
    let all = sizes.iter().sum::<u64>().max(1) as f64;
    let mut widths: Vec<i32> =
        sizes.iter().map(|&b| ((b as f64 / all * f64::from(room)).round() as i32).max(1)).collect();
    let mut extra = widths.iter().sum::<i32>() - room;
    while extra != 0 {
        let Some(widest) = widths.iter_mut().max() else { break };
        *widest -= extra.signum();
        extra -= extra.signum();
    }
    let mut from = FIRST;
    let place = |(width, bytes): (i32, u64)| {
        let block = Block { from, to: from + width, bytes };
        from = block.to + 1;
        block
    };
    widths.into_iter().zip(sizes).map(place).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(sizes: &[u64]) -> Vec<Item> {
        sizes.iter().map(|&bytes| Item { id: None, name: Phrase::same("x"), bytes }).collect()
    }

    #[test]
    fn blocks_fill_the_lane_whatever_the_sizes() {
        for sizes in [vec![5], vec![0, 0], vec![1; 300], vec![1 << 40, 1, 1, 1], (1..40).collect()] {
            let blocks = blocks(&items(&sizes));
            assert!(blocks.iter().all(|b| b.to > b.from));
            assert_eq!(blocks.last().map(|b| b.to), Some(LANE - 11), "{sizes:?}");
        }
        assert!(blocks(&[]).is_empty());
    }

    #[test]
    fn the_pangolin_follows_the_bytes() {
        let cleaning = Cleaning::new(items(&[100, 100]), Stage::Running { moved: 0, stopping: false });
        assert_eq!(cleaning.reached(0), START);
        assert_eq!(cleaning.reached(100), cleaning.blocks[1].from as f32);
        assert_eq!(cleaning.reached(200), END);
        assert_eq!(cleaning.reached(9999), END);
    }
}
