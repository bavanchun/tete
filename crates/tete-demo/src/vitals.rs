//! Vital signs that move the way a busy laptop's do, following the generator of
//! the prototype: a gentle swell, small noise and now and then a burst of load.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use tete_app::Msg;
use tete_core::{Battery, Drive, Gpu, ProcessMemory, Vitals};

use crate::data::{machine, mib};
use crate::world::Shared;

/// Readings between two percent of charge.
const CHARGE_EVERY: u32 = 240;

/// Reports until the returned channel is dropped or nobody listens.
pub fn start(out: Sender<Msg>, world: Shared, every: Duration) -> Sender<()> {
    let (alive, dropped) = mpsc::channel();
    thread::spawn(move || {
        let mut pulse = Pulse::new();
        loop {
            let drives = world.lock().drives.clone();
            if out.send(Msg::Vitals(pulse.read(drives))).is_err() {
                break;
            }
            if dropped.recv_timeout(every) != Err(RecvTimeoutError::Timeout) {
                break;
            }
        }
    });
    alive
}

struct Pulse {
    reading: u32,
    cpu: f64,
}

impl Pulse {
    fn new() -> Self {
        Self { reading: 0, cpu: 14.0 }
    }

    fn read(&mut self, drives: Vec<Drive>) -> Vitals {
        let i = f64::from(self.reading);
        let swell = 13.0 + 5.0 * (i * 0.07).sin() + 4.0 * (i * 0.19 + 2.0).sin();
        // A repeatable stand-in for chance, between 0 and 1.
        let chance = ((i * 12.9898).sin() * 43_758.545_3).fract().abs();
        let burst = if chance > 0.9 { 55.0 * chance } else { 9.0 * chance };
        self.cpu = (0.55 * self.cpu + 0.45 * (swell + burst)).clamp(4.0, 88.0);

        let gpu = 2.2 * (i * 0.09).sin() + 1.5 * (i * 0.23).sin();
        let memory = machine::MEMORY_PERCENT + 1.6 * (i * 0.045).sin() + 0.8 * (i * 0.13 + 1.0).sin();
        let total = machine::gib(machine::MEMORY_GIB);
        let battery = machine::BATTERY_PERCENT + self.reading / CHARGE_EVERY;
        self.reading += 1;
        Vitals {
            cpu: self.cpu as f32,
            memory_used: (total as f64 * memory / 100.0) as u64,
            memory_total: total,
            gpu: Some(Gpu { load: gpu.max(0.0).round() as f32, celsius: Some(machine::GPU_CELSIUS) }),
            battery: Some(Battery { percent: battery.min(100) as u8, charging: true }),
            drives,
            top: programs(i),
        }
    }
}

/// Each program breathes a little, too little to change their order.
fn programs(i: f64) -> Vec<ProcessMemory> {
    let program = |(n, (name, size)): (u32, (&str, u64))| {
        let wobble = 1.0 + 0.01 * (i * 0.05 + f64::from(n)).sin();
        ProcessMemory { name: name.to_owned(), bytes: (mib(size) as f64 * wobble) as u64 }
    };
    (0..).zip(machine::PROGRAMS).map(program).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn readings(count: u32) -> Vec<Vitals> {
        let mut pulse = Pulse::new();
        (0..count).map(|_| pulse.read(Vec::new())).collect()
    }

    #[test]
    fn the_load_is_calm_with_bursts_that_fade() {
        let loads: Vec<f32> = readings(600).iter().map(|vitals| vitals.cpu).collect();
        assert!(loads.iter().all(|load| (4.0..=88.0).contains(load)));
        let mean = loads.iter().sum::<f32>() / loads.len() as f32;
        assert!((10.0..30.0).contains(&mean), "{mean}");
        // Some bursts in every minute, but never a wall of them.
        for minute in loads.chunks(120) {
            let high = minute.iter().filter(|&&load| load > 30.0).count();
            assert!((3..40).contains(&high), "{high}");
        }
        assert!(loads.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 35.0));
    }

    #[test]
    fn memory_drifts_slowly_and_the_programs_keep_their_order() {
        let readings = readings(600);
        for pair in readings.windows(2) {
            assert!(pair[0].memory_used.abs_diff(pair[1].memory_used) < mib(40));
        }
        for vitals in &readings {
            assert!(vitals.memory_used < vitals.memory_total);
            assert!(vitals.top.windows(2).all(|pair| pair[0].bytes > pair[1].bytes));
            assert!(vitals.gpu.is_some_and(|gpu| gpu.load <= 5.0));
        }
    }
}
