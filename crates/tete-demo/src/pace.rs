//! How fast the invented PC works. All timing lives here.

use std::time::Duration;

use tete_core::Area;

#[derive(Debug, Clone, Copy)]
pub struct Pace {
    /// Between two readings of the vital signs.
    pub vitals: Duration,
    /// A scan of all areas.
    pub scan: Duration,
    /// A clean, however much it moves.
    pub clean: Duration,
    /// Between two reports of progress while cleaning.
    pub clean_step: Duration,
    /// Before each batch of drawings.
    pub drawings: [Duration; 3],
    /// Before a preview arrives.
    pub preview: Duration,
}

impl Pace {
    pub const REAL: Self = Self {
        vitals: Duration::from_millis(500),
        scan: Duration::from_secs(6),
        clean: Duration::from_millis(2400),
        clean_step: Duration::from_millis(50),
        drawings: [Duration::from_millis(250), Duration::from_millis(400), Duration::from_millis(300)],
        preview: Duration::from_millis(30),
    };

    /// No waiting at all, and vital signs only once.
    #[cfg(test)]
    pub const INSTANT: Self = Self {
        vitals: Duration::from_secs(3600),
        scan: Duration::ZERO,
        clean: Duration::ZERO,
        clean_step: Duration::ZERO,
        drawings: [Duration::ZERO; 3],
        preview: Duration::ZERO,
    };

    /// The part of a scan that one area takes.
    pub fn area(self, area: Area) -> Duration {
        let all: u32 = Area::ALL.into_iter().map(weight).sum();
        self.scan * weight(area) / all
    }
}

/// Some places take longer to look through than others.
fn weight(area: Area) -> u32 {
    match area {
        Area::Temp | Area::Autodesk | Area::Duplicates => 3,
        Area::Browsers
        | Area::Steam
        | Area::WindowsUpdate
        | Area::Downloads
        | Area::Leftovers
        | Area::LastUse => 2,
        Area::RecycleBin | Area::Graphics | Area::Nvidia | Area::CrashReports | Area::Thumbnails => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_scan_takes_about_six_seconds() {
        let total: Duration = Area::ALL.into_iter().map(|area| Pace::REAL.area(area)).sum();
        assert!(total.abs_diff(Duration::from_secs(6)) < Duration::from_millis(1));
    }
}
