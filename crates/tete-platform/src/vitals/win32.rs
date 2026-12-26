//! Vital signs as Windows gives them.

mod gpu;
mod processes;

use tete_core::Battery;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

pub use gpu::GpuMeter;
pub use processes::Processes;

use super::names;

/// The separate graphics card, if the PC has one.
pub fn card_name() -> Option<String> {
    gpu::adapters()
        .into_iter()
        .find(|adapter| names::discrete(adapter.vendor, &adapter.model))
        .map(|adapter| names::gpu(&adapter.model))
}

pub fn battery() -> Option<Battery> {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: the out pointer is valid for the call.
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    battery_from(status.BatteryFlag, status.BatteryLifePercent)
}

/// Reads the two bytes of `SYSTEM_POWER_STATUS` that describe the battery.
fn battery_from(flag: u8, percent: u8) -> Option<Battery> {
    const CHARGING: u8 = 8;
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    if flag == UNKNOWN || flag & NO_BATTERY != 0 || percent > 100 {
        return None;
    }
    Some(Battery {
        percent,
        charging: flag & CHARGING != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_battery_is_reported_only_when_there_is_one() {
        let full = Some(Battery {
            percent: 100,
            charging: false,
        });
        assert_eq!(battery_from(1, 100), full);
        let filling = Some(Battery {
            percent: 40,
            charging: true,
        });
        assert_eq!(battery_from(8, 40), filling);
        assert_eq!(battery_from(128, 255), None);
        assert_eq!(battery_from(255, 255), None);
        assert_eq!(battery_from(0, 255), None);
    }
}
