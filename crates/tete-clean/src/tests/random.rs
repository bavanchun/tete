//! Whatever the tree and whatever the rules ask for: what moves lies inside
//! the root and holds nothing protected, and everything else stays.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tete_core::{Finding, Target};

use super::world::{World, everything, finding, junction};
use crate::Protected;
use crate::plain::literal;

/// Small and repeatable. The numbers only have to be varied.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.roll(from.len())]
    }
}

const FOLDERS: [&str; 8] = ["cache", "x", "Bản vẽ", "data", "tmp", ".git", "Local Storage", "User Data"];
const FILES: [&str; 9] =
    ["a.tmp", "b.log", "Đồ án.dat", "~x", "c.bin", "d.tmp", "Cookies", "disk.vhdx", "dot."];
const LINK: &str = "link";

/// Grows a tree below `top`, sometimes with links that lead out of it.
fn grow(world: &World, dice: &mut Dice, top: &Path, outside: &Path) {
    let mut folders = vec![top.to_path_buf()];
    for _ in 0..10 + dice.roll(15) {
        let parent = dice.pick(&folders).clone();
        match dice.roll(12) {
            0..5 => {
                // Unusual names at the end of the list are the rarer ones.
                let common = if dice.roll(4) == 0 { FOLDERS.len() } else { 5 };
                let folder = parent.join(FOLDERS[dice.roll(common)]);
                fs::create_dir_all(&folder).unwrap();
                folders.push(folder);
            }
            5 if !parent.join(LINK).exists() => junction(&parent.join(LINK), outside),
            _ => {
                let common = if dice.roll(4) == 0 { FILES.len() } else { 6 };
                let file = parent.join(FILES[dice.roll(common)]);
                fs::write(literal(&file), "0123456789").unwrap();
            }
        }
    }
    world.settle_down();
}

/// Mostly reasonable targets, some absurd ones.
fn invent(world: &World, dice: &mut Dice, places: &[PathBuf]) -> Finding {
    let targets: Vec<Target> = (0..1 + dice.roll(2))
        .map(|_| {
            let mut target = world.target(dice.pick(places));
            match dice.roll(10) {
                0 => target.root = target.path.clone(),
                1 => target.root = world.root.join("x"),
                2 => target.path = target.path.join("..").join("cache"),
                3 => target.path = target.root.clone(),
                _ => {}
            }
            target
        })
        .collect();
    let mut made = finding(targets);
    made.guard.min_age_days = 0;
    made
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(literal(path)).unwrap().is_symlink()
}

#[test]
fn only_harmless_things_inside_the_root_ever_move() {
    let mut moved_in_total = 0;
    for seed in 1..=40u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let world = World::new("random");
        let home = world.host.folders_home();
        let precious = home.join(r"Documents\precious");
        fs::create_dir_all(&precious).unwrap();
        fs::write(precious.join("plan.txt"), "keep").unwrap();
        grow(&world, &mut dice, &world.root, &precious);

        let mut places = everything(&world.root);
        places.extend([precious.clone(), home.clone(), precious.join("plan.txt")]);
        let findings: Vec<_> = (0..6).map(|_| invent(&world, &mut dice, &places)).collect();

        let before: BTreeSet<_> = everything(&home).into_iter().collect();
        let links: Vec<_> = before.iter().filter(|p| is_link(p)).cloned().collect();
        let report = world.run(&findings);
        let after: BTreeSet<_> = everything(&home).into_iter().collect();

        let protected = Protected::new(&world.host.set().folders).unwrap();
        let moved = world.trash.moved();
        assert_eq!(report.items() as usize, moved.len(), "seed {seed}");
        moved_in_total += moved.len();
        for path in &moved {
            assert!(path.starts_with(&world.root), "seed {seed}: {path:?}");
            assert_ne!(path, &world.root, "seed {seed}");
        }
        for path in before.difference(&after) {
            // Went along with something that was moved, and was harmless.
            assert!(moved.iter().any(|top| path.starts_with(top)), "{path:?}");
            assert!(!protected.forbids(path), "seed {seed}: {path:?}");
            assert!(!links.contains(path), "seed {seed}: {path:?}");
        }
        assert!(after.is_subset(&before), "seed {seed}");
        assert!(precious.join("plan.txt").exists());

        // And all of it comes back.
        if let Some(record) = report.record {
            let undone = world.cleaner().undo(record).unwrap();
            assert_eq!(undone.kept, [], "seed {seed}");
            let back: BTreeSet<_> = everything(&home).into_iter().collect();
            assert_eq!(back, before, "seed {seed}");
        }
    }
    // A cleaner that never cleans would pass everything above.
    assert!(moved_in_total > 40, "{moved_in_total}");
}
