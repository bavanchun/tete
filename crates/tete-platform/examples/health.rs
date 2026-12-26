//! Prints what Tê Tê reads about this PC, to compare with what the system
//! itself says, and what reading costs. Changes nothing.
//!
//! `cargo run -p tete-platform --example health`

use std::thread;
use std::time::{Duration, Instant};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use tete_core::{Lang, Vitals};
use tete_platform::vitals::{self, Meter};
use tete_platform::{dirs, startup};

/// How often the program reads, and for how many readings the cost is taken.
const PULSE: Duration = Duration::from_millis(500);
const READINGS: u32 = 60;

fn main() {
    println!("{:#?}", vitals::machine());
    println!("data folder: {:?}", dirs::data());

    let started = Instant::now();
    let mut meter = Meter::new();
    println!("\nready after {:?}", started.elapsed());
    for _ in 0..2 {
        let started = Instant::now();
        let reading = meter.read();
        println!("\nread in {:?}", started.elapsed());
        show(&reading);
        thread::sleep(PULSE);
    }
    measure(&mut meter);

    let started = Instant::now();
    let apps = startup::list();
    println!("\n{} startup entries in {:?}", apps.len(), started.elapsed());
    for app in apps {
        println!(
            "{} {} [{}] {:?} {:?}\n    {}\n    {}\n    {}",
            if app.enabled { "on " } else { "off" },
            app.name,
            app.publisher,
            app.scope,
            app.switch,
            app.id,
            app.command,
            app.about.as_ref().map_or("-", |about| about.get(Lang::En)),
        );
    }
}

fn show(reading: &Vitals) {
    let size = |bytes| Lang::En.size(bytes);
    println!("cpu {:.1} %", reading.cpu);
    println!(
        "memory {} of {} ({} of {} bytes)",
        size(reading.memory_used),
        size(reading.memory_total),
        reading.memory_used,
        reading.memory_total,
    );
    println!("gpu {:?}", reading.gpu);
    println!("battery {:?}", reading.battery);
    for drive in &reading.drives {
        println!(
            "drive {} total {} free {} system {}",
            drive.name, drive.total, drive.free, drive.system
        );
    }
    for program in &reading.top {
        println!("    {:>9}  {}", size(program.bytes), program.name);
    }
}

/// Reads as the program would and reports the processor time it took.
fn measure(meter: &mut Meter) {
    let Some(before) = own_cpu_time() else {
        return;
    };
    let mut longest = Duration::ZERO;
    let mut spent = Duration::ZERO;
    for _ in 0..READINGS {
        thread::sleep(PULSE);
        let started = Instant::now();
        meter.read();
        let took = started.elapsed();
        spent += took;
        longest = longest.max(took);
    }
    let Some(after) = own_cpu_time() else {
        return;
    };
    println!(
        "\n{READINGS} readings: processor time {:?} each, wall time {:?} each, longest {longest:?}",
        after.saturating_sub(before) / READINGS,
        spent / READINGS,
    );
}

fn own_cpu_time() -> Option<Duration> {
    let own = sysinfo::get_current_pid().ok()?;
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[own]),
        true,
        ProcessRefreshKind::nothing().with_cpu(),
    );
    let millis = system.process(own)?.accumulated_cpu_time();
    Some(Duration::from_millis(millis))
}
