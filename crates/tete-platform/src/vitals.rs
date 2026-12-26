//! The machine and its vital signs.

pub(crate) mod names;
mod programs;
pub(crate) mod version;

#[cfg(not(windows))]
mod portable;
#[cfg(windows)]
mod win32;

#[cfg(not(windows))]
use portable as system;
#[cfg(windows)]
use win32 as system;

use std::thread;
use std::time::{Duration, Instant};

use sysinfo::{
    CpuRefreshKind, MINIMUM_CPU_UPDATE_INTERVAL, MemoryRefreshKind, RefreshKind, System,
};
use tete_core::{Battery, Drive, Host, Machine, ProcessMemory, Vitals};

use crate::host::SystemHost;

/// The entry that stands for all processes of Windows itself in
/// [`Vitals::top`]. The interface translates this one name.
pub const WINDOWS_SERVICES: &str = "Windows";

const PROGRAMS_EVERY: Duration = Duration::from_secs(2);
const DRIVES_EVERY: Duration = Duration::from_secs(5);
const BATTERY_EVERY: Duration = Duration::from_secs(5);

pub fn machine() -> Machine {
    Machine {
        name: System::host_name().unwrap_or_default(),
        cpu: processor()
            .map(|brand| names::cpu(&brand))
            .unwrap_or_default(),
        gpu: system::card_name(),
    }
}

fn processor() -> Option<String> {
    let brands = RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing());
    let system = System::new_with_specifics(brands).ok()?;
    system.cpus().first().map(|cpu| cpu.brand().to_owned())
}

/// Reads the vital signs. Meant to be called about twice a second, away from
/// the thread that draws.
pub struct Meter {
    load: Load,
    processes: system::Processes,
    programs: programs::Programs,
    top: Paced<Vec<ProcessMemory>>,
    drives: Paced<Vec<Drive>>,
    battery: Paced<Option<Battery>>,
    gpu: system::GpuMeter,
}

impl Meter {
    pub fn new() -> Self {
        Self {
            load: Load::new(),
            processes: system::Processes::default(),
            programs: programs::Programs::default(),
            top: Paced::new(PROGRAMS_EVERY),
            drives: Paced::new(DRIVES_EVERY),
            battery: Paced::new(BATTERY_EVERY),
            gpu: system::GpuMeter::new(),
        }
    }

    /// Processor load and memory are fresh on every call. The rest is asked
    /// for less often and repeated in between.
    pub fn read(&mut self) -> Vitals {
        let cpu = self.load.processor();
        let (memory_used, memory_total) = self.load.memory();
        let Self {
            processes,
            programs,
            ..
        } = self;
        Vitals {
            cpu,
            memory_used,
            memory_total,
            gpu: self.gpu.read(),
            battery: self.battery.get(|| Some(system::battery())),
            drives: self.drives.get(|| Some(SystemHost.drives())),
            top: self.top.get(|| {
                processes
                    .sample()
                    .map(|samples| programs.largest(&samples))
            }),
        }
    }
}

impl Default for Meter {
    fn default() -> Self {
        Self::new()
    }
}

/// Processor and memory. Where `sysinfo` cannot start, both read zero, and a
/// total of zero memory tells the reader so.
struct Load {
    system: Option<System>,
    sampled: Instant,
    last: Option<f32>,
}

impl Load {
    fn new() -> Self {
        let mut system = System::new().ok();
        // Load is the difference between two samples: take the first now.
        if let Some(system) = &mut system {
            system.refresh_cpu_usage();
        }
        Self {
            system,
            sampled: Instant::now(),
            last: None,
        }
    }

    fn processor(&mut self) -> f32 {
        let Some(system) = &mut self.system else {
            return 0.0;
        };
        let age = self.sampled.elapsed();
        if age < MINIMUM_CPU_UPDATE_INTERVAL {
            // Two samples this close measure nothing. Repeat the last answer,
            // or, before there is one, let the measuring window fill up.
            if let Some(last) = self.last {
                return last;
            }
            thread::sleep(MINIMUM_CPU_UPDATE_INTERVAL - age);
        }
        system.refresh_cpu_usage();
        self.sampled = Instant::now();
        let load = system.global_cpu_usage().clamp(0.0, 100.0);
        self.last = Some(load);
        load
    }

    /// Used and total physical memory.
    fn memory(&mut self) -> (u64, u64) {
        let Some(system) = &mut self.system else {
            return (0, 0);
        };
        system.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        (system.used_memory(), system.total_memory())
    }
}

/// A value that is asked for again only after a while.
struct Paced<T> {
    every: Duration,
    asked: Option<Instant>,
    value: T,
}

impl<T: Clone + Default> Paced<T> {
    fn new(every: Duration) -> Self {
        Self {
            every,
            asked: None,
            value: T::default(),
        }
    }

    /// An answer of `None` keeps the value from before.
    fn get(&mut self, ask: impl FnOnce() -> Option<T>) -> T {
        if self.asked.is_none_or(|at| at.elapsed() >= self.every) {
            self.asked = Some(Instant::now());
            if let Some(value) = ask() {
                self.value = value;
            }
        }
        self.value.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paced_value_repeats_until_it_is_due() {
        let mut slow = Paced::new(Duration::from_secs(60));
        assert_eq!(slow.get(|| Some(1)), 1);
        assert_eq!(slow.get(|| Some(2)), 1);
        let mut eager = Paced::new(Duration::ZERO);
        assert_eq!(eager.get(|| Some(1)), 1);
        assert_eq!(eager.get(|| None), 1);
        assert_eq!(eager.get(|| Some(2)), 2);
    }

    #[test]
    fn readings_are_within_their_bounds() {
        let mut meter = Meter::new();
        let first = meter.read();
        assert!((0.0..=100.0).contains(&first.cpu));
        assert!(first.memory_used > 0 && first.memory_used < first.memory_total);
        assert!(!first.drives.is_empty());
        assert!(!first.top.is_empty() && first.top.len() <= 10);
        assert_eq!(meter.read().top, first.top);
    }

    #[test]
    fn the_machine_has_a_name_and_a_processor() {
        let machine = machine();
        assert!(!machine.name.is_empty());
        assert!(!machine.cpu.is_empty());
    }
}
