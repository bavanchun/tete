//! Vital signs on macOS and Linux: what `sysinfo` can tell. The graphics card
//! and the battery are not supported yet, and say so.

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tete_core::{Battery, Gpu};

use super::programs::Sample;

#[derive(Default)]
pub struct Processes {
    system: Option<System>,
}

impl Processes {
    pub fn sample(&mut self) -> Option<Vec<Sample>> {
        if self.system.is_none() {
            self.system = System::new().ok();
        }
        let system = self.system.as_mut()?;
        let wanted = ProcessRefreshKind::nothing()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .without_tasks();
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, wanted);
        Some(
            system
                .processes()
                .values()
                .map(|process| Sample {
                    exe: process.name().to_string_lossy().into_owned(),
                    image: process.exe().map(|path| path.to_string_lossy().into_owned()),
                    bytes: process.memory(),
                })
                .collect(),
        )
    }
}

pub struct GpuMeter;

impl GpuMeter {
    pub fn new() -> Self {
        Self
    }

    pub fn read(&mut self) -> Option<Gpu> {
        None
    }
}

pub fn card_name() -> Option<String> {
    None
}

pub fn battery() -> Option<Battery> {
    None
}
