//! The machine and what is known about how it feels right now.

use tete_core::{Drive, Machine, Vitals};

/// Values of the CPU load that are kept: one for every column of a very wide
/// window and a few more.
const HISTORY: usize = 512;

#[derive(Debug, Clone, Default)]
pub struct Pc {
    pub machine: Option<Machine>,
    pub vitals: Option<Vitals>,
    /// CPU load in percent, newest last.
    pub cpu: Vec<f32>,
    /// When the newest value arrived.
    pub sampled: f64,
}

impl Pc {
    pub fn sample(&mut self, vitals: Vitals, now: f64) {
        // The ridge spans the whole window from the first value on.
        if self.cpu.is_empty() {
            self.cpu = vec![vitals.cpu; HISTORY];
        } else {
            self.cpu.remove(0);
            self.cpu.push(vitals.cpu);
        }
        self.sampled = now;
        self.vitals = Some(vitals);
    }

    pub fn drives(&self) -> &[Drive] {
        self.vitals.as_ref().map_or(&[], |v| &v.drives)
    }

    pub fn system_drive(&self) -> Option<&Drive> {
        self.drives().iter().find(|d| d.system)
    }

    /// Memory in use, 0 to 1.
    pub fn memory(&self) -> Option<f32> {
        let vitals = self.vitals.as_ref().filter(|v| v.memory_total > 0)?;
        Some((vitals.memory_used as f64 / vitals.memory_total as f64) as f32)
    }
}

/// Below this share of free space a drive counts as nearly full.
pub const LOW: f64 = 0.15;

pub fn is_low(drive: &Drive) -> bool {
    drive.total > 0 && (drive.free as f64) < drive.total as f64 * LOW
}
