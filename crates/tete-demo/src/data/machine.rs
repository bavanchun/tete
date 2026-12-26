//! The PC itself: what it is made of and what runs on it.

use std::path::PathBuf;

use tete_core::{Area, Drive, Machine};

pub const MEMORY_GIB: f64 = 15.8;
/// Around which the memory in use drifts, in percent.
pub const MEMORY_PERCENT: f64 = 71.0;
pub const GPU_CELSIUS: f32 = 47.0;
pub const BATTERY_PERCENT: u32 = 87;

/// The programs that hold the most memory, largest first, in MiB.
pub const PROGRAMS: [(&str, u64); 5] = [
    ("Revit 2027", 4820),
    ("Brave", 1930),
    ("Windows", 1412),
    ("Zalo", 604),
    ("NVIDIA Overlay", 451),
];

/// One folder in each of these cannot be read.
pub const UNREADABLE: [Area; 2] = [Area::Temp, Area::WindowsUpdate];

pub fn machine() -> Machine {
    Machine { name: "Laptop".to_owned(), cpu: "Ryzen 7".to_owned(), gpu: Some("RTX 4060".to_owned()) }
}

pub fn drives() -> Vec<Drive> {
    vec![drive("C", 475.7, 46.2, true), drive("D", 931.5, 318.4, false)]
}

fn drive(name: &str, total_gib: f64, free_gib: f64, system: bool) -> Drive {
    Drive {
        name: name.to_owned(),
        root: PathBuf::from(format!("{name}:\\")),
        total: gib(total_gib),
        free: gib(free_gib),
        system,
    }
}

pub fn gib(n: f64) -> u64 {
    (n * f64::from(1 << 30)) as u64
}
